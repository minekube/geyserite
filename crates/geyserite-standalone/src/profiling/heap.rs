//! What is allocated right now, by the functions that allocated it, from the samples of jemalloc
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::ffi::CString;
use std::path::Path;

use super::symbols;

pub fn allocated_bytes() -> Option<usize> {
    // The numbers are the ones of the last epoch
    tikv_jemalloc_ctl::epoch::advance().ok()?;
    tikv_jemalloc_ctl::stats::allocated::read().ok()
}

/// What is allocated, with the bytes as weights
fn report(folder: &Path) -> anyhow::Result<pprof::Report> {
    std::fs::create_dir_all(folder)?;
    let file = tempfile::Builder::new().prefix("heap").tempfile_in(folder)?;
    let path = CString::new(file.path().as_os_str().as_encoded_bytes())?;
    // SAFETY: `prof.dump` takes a pointer to a C string, which lives until the call is over
    unsafe { tikv_jemalloc_ctl::raw::write(b"prof.dump\0", path.as_ptr()) }
        .map_err(|error| anyhow::anyhow!("The heap could not be read: {error}"))?;
    let stacks = parse(&std::fs::read_to_string(file.path())?)?;

    Ok(symbols::report("heap", stacks.into_iter().map(|(stack, bytes)| (stack, bytes as isize))))
}

/// The functions that hold the most memory as text
pub fn functions(folder: &Path) -> anyhow::Result<String> {
    Ok(symbols::describe(&report(folder)?))
}

/// An SVG in which the width is the number of bytes
pub fn flamegraph(folder: &Path) -> anyhow::Result<Vec<u8>> {
    let mut options = pprof::flamegraph::Options::default();
    options.title = "Allocated memory".into();
    options.count_name = "bytes".into();
    let mut svg = Vec::new();
    report(folder)?.flamegraph_with_options(&mut svg, &mut options)?;
    Ok(svg)
}

/// The stacks of a dump of jemalloc, and an estimate of the bytes that each of them holds
fn parse(dump: &str) -> anyhow::Result<Vec<(Vec<usize>, f64)>> {
    let mut lines = dump.lines();
    let interval: f64 = lines
        .next()
        .and_then(|line| line.strip_prefix("heap_v2/"))
        .ok_or_else(|| anyhow::anyhow!("Not a heap profile"))?
        .parse()?;

    let mut stacks = Vec::new();
    let mut stack = Vec::new();
    for line in lines {
        if line.starts_with("MAPPED_LIBRARIES") {
            break;
        } else if let Some(addresses) = line.strip_prefix("@ ") {
            stack = addresses
                .split_whitespace()
                .map(|address| usize::from_str_radix(address.trim_start_matches("0x"), 16))
                .collect::<Result<_, _>>()?;
        } else if let Some(total) = line.trim_start().strip_prefix("t*: ").filter(|_| !stack.is_empty()) {
            // "<objects>: <bytes> [<objects so far>: <bytes so far>]"
            let mut numbers = total.split([':', ' ']).filter(|part| !part.is_empty());
            let mut next = || numbers.next().unwrap_or_default().parse::<f64>();
            let (objects, bytes) = (next()?, next()?);
            if objects > 0.0 {
                // A small allocation is less likely to be the one that is remembered
                let chance = 1.0 - (-(bytes / objects) / interval).exp();
                stacks.push((std::mem::take(&mut stack), bytes / chance));
            }
        }
    }
    Ok(stacks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_the_samples_to_what_they_stand_for() {
        let dump = "heap_v2/1000\n  t*: 3: 3000 [0: 0]\n  t0: 3: 3000 [0: 0]\n\
            @ 0x10 0x2f\n  t*: 2: 2000 [5: 9000]\n  t0: 2: 2000 [5: 9000]\n\
            @ 0x30\n  t*: 0: 0 [1: 10]\n\nMAPPED_LIBRARIES:\n@ 0x1\n  t*: 1: 1 [0: 0]\n";
        let stacks = parse(dump).unwrap();
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].0, [0x10, 0x2f]);
        // An allocation as large as the interval is found with a chance of 63 %
        assert_eq!(stacks[0].1.round(), 3164.0);
        assert!(parse("something else").is_err());
    }

    #[inline(never)]
    fn allocate_for_the_heap_profile() -> Vec<Vec<u8>> {
        // A function that ends with a call is no longer on the stack during that call
        std::hint::black_box((0..4096).map(|_| std::hint::black_box(vec![1; 4096])).collect())
    }

    #[test]
    fn shows_what_allocated_the_memory() {
        let kept = allocate_for_the_heap_profile();
        assert!(allocated_bytes().unwrap() >= 16 * 1024 * 1024);

        let folder = tempfile::tempdir().unwrap();
        let svg = String::from_utf8(flamegraph(folder.path()).unwrap()).unwrap();
        assert!(svg.contains("allocate_for_the_heap_profile"));
        assert_eq!(folder.path().read_dir().unwrap().count(), 0, "the dump is gone");
        drop(kept);
    }
}
