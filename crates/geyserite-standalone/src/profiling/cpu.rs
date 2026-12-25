//! Samples what the threads run
//!
//! pprof can do this as well, but on macOS it showed the time of every function as the one of its
//! caller, see `stack`.
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use std::collections::{HashMap, HashSet};
use std::ffi::{c_int, c_void};
use std::fmt::Write;
use std::ops::Range;
use std::time::{Duration, Instant, SystemTime};

use findshlibs::{SharedLibrary, TargetSharedLibrary};
use parking_lot::{Mutex, MutexGuard};
use pprof::protos::Message;
use pprof::Report;

use super::{stack, symbols};

/// Samples per second. Not a round number, as those line up with timers.
const FREQUENCY: i32 = 199;
const MAXIMUM_DEPTH: usize = 128;
/// In numbers, that is 1 MiB
const BUFFER_SIZE: usize = 1 << 17;
/// How often the buffer is emptied. It lasts for a second of 5 processors at least.
const COLLECT: Duration = Duration::from_millis(100);

/// Only one recording can run at a time, the timer belongs to the whole process
static RECORDING: Mutex<()> = Mutex::new(());
/// The signal handler can interrupt whoever holds the lock, so nobody ever waits for it
static SAMPLES: Mutex<Samples> = Mutex::new(Samples { stacks: Vec::new(), no_callers: Vec::new() });

pub struct CpuProfile {
    /// An SVG
    pub flamegraph: Vec<u8>,
    /// For the pprof tool, not compressed
    pub pprof: Vec<u8>,
}

/// Blocks for this long
pub fn record(duration: Duration) -> anyhow::Result<CpuProfile> {
    let report = sample(duration)?;
    anyhow::ensure!(!report.data.is_empty(), "Nothing ran in this time");
    let mut flamegraph = Vec::new();
    report.flamegraph(&mut flamegraph)?;
    Ok(CpuProfile { flamegraph, pprof: report.pprof()?.encode_to_vec() })
}

/// A text about the functions that run the most, on their own and with all they call. Blocks.
pub fn functions(duration: Duration) -> anyhow::Result<String> {
    const SHOWN: usize = 60;
    const LONGEST_NAME: usize = 160;

    let report = sample(duration)?;
    let (mut own, mut with_calls) = (HashMap::<String, isize>::new(), HashMap::<String, isize>::new());
    for (stack, count) in &report.data {
        let names: Vec<_> = stack.frames.iter().flatten().map(pprof::Symbol::name).collect();
        *own.entry(names.first().cloned().unwrap_or_default()).or_default() += count;
        for name in names.into_iter().collect::<HashSet<_>>() {
            *with_calls.entry(name).or_default() += count;
        }
    }
    let samples: isize = report.data.values().sum();
    let mut text = format!("{samples} samples
");
    for (title, functions) in [("On their own", own), ("With all they call", with_calls)] {
        writeln!(text, "{title}:")?;
        let mut functions: Vec<_> = functions.into_iter().collect();
        functions.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        for (function, count) in functions.iter().take(SHOWN) {
            let name: String = function.chars().take(LONGEST_NAME).collect();
            writeln!(text, "{:>5.1} % {name}", *count as f64 * 100.0 / samples as f64)?;
        }
    }
    Ok(text)
}

fn sample(duration: Duration) -> anyhow::Result<Report> {
    let _recording = RECORDING.try_lock().ok_or_else(|| anyhow::anyhow!("Another one is still recorded"))?;
    let (start_time, start) = (SystemTime::now(), Instant::now());
    let mut buffer = Vec::with_capacity(BUFFER_SIZE);
    let new = Samples { stacks: Vec::with_capacity(BUFFER_SIZE), no_callers: no_callers() };
    *samples() = new;

    let mut stacks = HashMap::new();
    let timer = Timer::start()?;
    while let Some(left) = duration.checked_sub(start.elapsed()) {
        std::thread::sleep(left.min(COLLECT));
        collect(&mut buffer, &mut stacks);
    }
    drop(timer);
    *samples() = Samples { stacks: Vec::new(), no_callers: Vec::new() };

    let mut report = symbols::report("all threads", stacks.into_iter().map(without_link_register));
    report.timing.frequency = FREQUENCY;
    report.timing.start_time = start_time;
    report.timing.duration = duration;
    Ok(report)
}

fn samples() -> MutexGuard<'static, Samples> {
    loop {
        if let Some(samples) = SAMPLES.try_lock() {
            return samples;
        }
        std::thread::yield_now();
    }
}

fn collect(buffer: &mut Vec<usize>, stacks: &mut HashMap<Vec<usize>, isize>) {
    // No sample can be taken while this has the lock, so it only swaps
    std::mem::swap(&mut samples().stacks, buffer);
    let mut rest = buffer.as_slice();
    while let Some((length, after)) = rest.split_first() {
        let (stack, after) = after.split_at(*length);
        *stacks.entry(stack.to_vec()).or_default() += 1;
        rest = after;
    }
    buffer.clear();
}

/// The link register is only needed for functions without a stack frame. The others have their
/// caller there twice, or the last call in the function itself.
fn without_link_register((mut stack, count): (Vec<usize>, isize)) -> (Vec<usize>, isize) {
    if cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && stack.len() > 2
        && (stack[1] == stack[2] || symbols::function(stack[0]) == symbols::function(stack[1]))
    {
        stack.remove(1);
    }
    (stack, count)
}

/// Where the libraries are that hide their callers
fn no_callers() -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    TargetSharedLibrary::each(|library| {
        let name = library.name().to_string_lossy();
        if stack::NO_CALLERS.iter().any(|it| name.contains(it)) {
            let start = library.actual_load_addr().0;
            ranges.push(start..start + library.len());
        }
    });
    ranges
}

struct Samples {
    /// The length of every stack followed by its addresses, the innermost first
    stacks: Vec<usize>,
    no_callers: Vec<Range<usize>>,
}

impl Samples {
    /// Runs in a signal handler, so it may not allocate or wait
    ///
    /// # Safety
    /// The context has to be the one that the signal handler got
    unsafe fn add(&mut self, context: *const libc::ucontext_t) {
        let start = self.stacks.len();
        if self.stacks.capacity() - start < MAXIMUM_DEPTH + 1 {
            return;
        }
        let address = stack::interrupted(context);
        // All the others are return addresses, which are one instruction too far
        self.stacks.extend([0, address + 1]);
        if !self.no_callers.iter().any(|library| library.contains(&address)) {
            stack::callers(context, |address| {
                self.stacks.push(address);
                self.stacks.len() - start <= MAXIMUM_DEPTH
            });
        }
        self.stacks[start] = self.stacks.len() - start - 1;
    }
}

/// Sends a signal to a thread that runs, whenever the process has used some processor time
struct Timer;

impl Timer {
    fn start() -> std::io::Result<Self> {
        // SAFETY: the handler has the signature that belongs to SA_SIGINFO, and zeroes are a
        // valid sigaction
        let result = unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_signal as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART;
            libc::sigaction(libc::SIGPROF, &action, std::ptr::null_mut())
        };
        if result != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Self::set(1_000_000 / FREQUENCY)?;
        Ok(Self)
    }

    fn set(microseconds: i32) -> std::io::Result<()> {
        let interval = libc::timeval { tv_sec: 0, tv_usec: microseconds as _ };
        let timer = libc::itimerval { it_interval: interval, it_value: interval };
        // SAFETY: the timer lives until the call is over
        match unsafe { libc::setitimer(libc::ITIMER_PROF, &timer, std::ptr::null_mut()) } {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
}

impl Drop for Timer {
    /// The handler stays, as the last signal can still be on its way and would end the process
    fn drop(&mut self) {
        let _ = Self::set(0);
    }
}

extern "C" fn on_signal(_: c_int, _: *mut libc::siginfo_t, context: *mut c_void) {
    let errno = errno::errno();
    if let Some(mut samples) = SAMPLES.try_lock() {
        // SAFETY: the system passes the context of the interrupted thread
        unsafe { samples.add(context.cast()) };
    }
    errno::set_errno(errno);
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// Lets the threads end, also when the test fails, as their scope waits for them
    struct StopAtTheEnd<'a>(&'a AtomicBool);

    impl Drop for StopAtTheEnd<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }

    /// Records again until it is enough, as a busy machine runs the threads only now and then
    fn until_enough<T>(mut recording: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(result) = recording() {
                return result;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "the threads hardly ran");
        }
    }

    /// Doesn't need a stack frame, unlike the function below
    #[inline(never)]
    fn keep_the_processor_busy(stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            std::hint::spin_loop();
        }
    }

    #[inline(never)]
    fn calls_and_works(stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            short_call();
            for number in 0..5000 {
                black_box(number);
            }
        }
    }

    #[inline(never)]
    fn short_call() {
        black_box(());
    }

    // Something after the call keeps them on the stack
    #[inline(never)]
    fn first_thread(stop: &AtomicBool) {
        keep_the_processor_busy(stop);
        black_box(());
    }

    #[inline(never)]
    fn second_thread(stop: &AtomicBool) {
        calls_and_works(stop);
        black_box(());
    }

    /// How many samples the thread has, and how many of them are in the function
    fn count(report: &Report, thread: &str, function: &str) -> (isize, isize) {
        let (mut all, mut right) = (0, 0);
        for (stack, count) in &report.data {
            let has = |name: &str| {
                let named = |symbols: &&Vec<_>| symbols.iter().any(|it: &pprof::Symbol| it.name().contains(name));
                stack.frames.iter().filter(named).count()
            };
            if has(thread) > 0 {
                all += count;
                right += if has(function) == 1 { *count } else { 0 };
            }
        }
        (all, right)
    }

    #[test]
    fn shows_what_ran() {
        const ENOUGH: isize = 50;
        let _alone = ONE_AT_A_TIME.lock();
        let stop = AtomicBool::new(false);
        let threads =
            [("first_thread", "keep_the_processor_busy"), ("second_thread", "calls_and_works")];
        let mut counts = [(0, 0); 2];
        std::thread::scope(|scope| {
            let _stop = StopAtTheEnd(&stop);
            scope.spawn(|| first_thread(&stop));
            scope.spawn(|| second_thread(&stop));
            until_enough(|| {
                let report = sample(Duration::from_millis(500)).unwrap();
                for ((all, right), (thread, function)) in counts.iter_mut().zip(threads) {
                    let (more, more_right) = count(&report, thread, function);
                    *all += more;
                    *right += more_right;
                }
                counts.iter().all(|(all, _)| *all >= ENOUGH).then_some(())
            });
        });
        for ((all, right), (thread, function)) in counts.into_iter().zip(threads) {
            assert!(right * 10 >= all * 9, "only {right} of {all} samples of {thread} are in {function}");
        }
    }

    #[test]
    fn writes_both_formats() {
        let _alone = ONE_AT_A_TIME.lock();
        let stop = AtomicBool::new(false);
        let profile = std::thread::scope(|scope| {
            let _stop = StopAtTheEnd(&stop);
            scope.spawn(|| keep_the_processor_busy(&stop));
            until_enough(|| record(Duration::from_millis(100)).inspect_err(|error| eprintln!("{error}")).ok())
        });
        assert!(String::from_utf8(profile.flamegraph).unwrap().contains("<svg"));
        let pprof = pprof::protos::Profile::decode(profile.pprof.as_slice()).unwrap();
        assert!(!pprof.sample.is_empty());
        assert_eq!(pprof.period, 1_000_000_000 / FREQUENCY as i64);
    }
}
