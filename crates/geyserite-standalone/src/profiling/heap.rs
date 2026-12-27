//! What is allocated right now, by the functions that allocated it, from the samples of jemalloc
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::ffi::CString;
use std::path::Path;

use pprof::protos::{Message, ValueType};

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

/// What is allocated, for the pprof tool
pub fn profile(folder: &Path) -> anyhow::Result<Vec<u8>> {
    let mut report = report(folder)?;
    report.timing.start_time = std::time::SystemTime::now();
    // Without a frequency it would divide by zero
    report.timing.frequency = 1;
    let mut profile = report.pprof()?;

    // It counts samples and the time they stand for, but these are bytes
    let kind = profile.string_table.len() as i64;
    profile.string_table.extend(["inuse_space".to_owned(), "bytes".to_owned()]);
    let bytes = ValueType { ty: kind, unit: kind + 1 };
    profile.sample_type = vec![bytes.clone()];
    profile.period_type = Some(bytes);
    for sample in &mut profile.sample {
        sample.value.truncate(1);
    }
    Ok(profile.encode_to_vec())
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
        let profile = pprof::protos::Profile::decode(profile(folder.path()).unwrap().as_slice()).unwrap();
        let text = |index: i64| profile.string_table[index as usize].as_str();
        assert_eq!(
            profile.sample_type.iter().map(|it| (text(it.ty), text(it.unit))).collect::<Vec<_>>(),
            [("inuse_space", "bytes")]
        );
        let function =
            profile.function.iter().find(|it| text(it.name).contains("allocate_for_the_heap_profile")).unwrap();
        let there = profile.sample.iter().filter(|it| it.location_id.contains(&function.id));
        let bytes: i64 = there.map(|it| it.value[0]).sum();
        assert!((8..32).contains(&(bytes / 1024 / 1024)), "{bytes} bytes");
        assert_eq!(folder.path().read_dir().unwrap().count(), 0, "the dump is gone");
        drop(kept);
    }
}
