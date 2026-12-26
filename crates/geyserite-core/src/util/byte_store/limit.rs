//! How much memory the container may use
//!
//! No Java counterpart: there every player has a copy in memory.

use std::path::Path;

/// What the kernel means with this many bytes or more is that there is no limit
const NO_LIMIT: u64 = 1 << 60;

/// The limit of the control group, which is how containers and systemd limit the memory. `None` if
/// there is none, and on other systems.
pub(super) fn memory_limit() -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let groups = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    smallest_limit(Path::new("/sys/fs/cgroup"), &groups)
}

/// The limits of the groups around ours count as well. Inside of a container only the root may be
/// visible, which is the group of the container then.
fn smallest_limit(root: &Path, groups: &str) -> Option<u64> {
    let limits = groups.lines().filter_map(|line| {
        let mut parts = line.splitn(3, ':').skip(1);
        let (controllers, group) = (parts.next()?, parts.next()?);
        let (root, file) = if controllers.is_empty() {
            (root.to_owned(), "memory.max")
        } else if controllers.split(',').any(|controller| controller == "memory") {
            (root.join("memory"), "memory.limit_in_bytes")
        } else {
            return None;
        };
        let groups = Path::new(group.trim_start_matches('/')).ancestors();
        groups
            .filter_map(|group| std::fs::read_to_string(root.join(group).join(file)).ok()?.trim().parse().ok())
            .min()
    });
    limits.min().filter(|limit| *limit < NO_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(files: &[(&str, &str)], groups: &str) -> Option<u64> {
        let root = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        smallest_limit(root.path(), groups)
    }

    #[test]
    fn the_limit_of_a_container() {
        // Only its own group is visible, or the path is the one of the host
        for groups in ["0::/\n", "0::/system.slice/docker-1.scope\n"] {
            assert_eq!(limit(&[("memory.max", "67108864\n")], groups), Some(64 << 20));
            assert_eq!(limit(&[("memory.max", "max\n")], groups), None);
            assert_eq!(limit(&[], groups), None);
        }
    }

    #[test]
    fn the_smallest_limit_of_all_groups_counts() {
        let files = [("a/b/memory.max", "max\n"), ("a/memory.max", "200\n"), ("a/b/c/memory.max", "300\n")];
        assert_eq!(limit(&files, "0::/a/b/c\n"), Some(200));
        assert_eq!(limit(&files, "0::/other\n"), None);
    }

    #[test]
    fn the_first_version_of_control_groups() {
        let groups = "12:cpu,cpuacct:/docker/1\n5:memory:/docker/1\n0::/\n";
        assert_eq!(limit(&[("memory/memory.limit_in_bytes", "1000\n")], groups), Some(1000));
        assert_eq!(limit(&[("memory/memory.limit_in_bytes", "9223372036854771712\n")], groups), None);
        let files = [("memory/memory.limit_in_bytes", "9223372036854771712"), ("memory/docker/1/memory.limit_in_bytes", "5")];
        assert_eq!(limit(&files, groups), Some(5));
    }
}
