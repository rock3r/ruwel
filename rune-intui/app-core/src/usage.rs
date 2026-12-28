//! How much memory and CPU this process uses. See `docs/usage.md`.
//!
//! This file needs only `std`, `libc` and `windows-sys`, so that it also compiles alone.
use std::{thread, time::Duration};

/// What the process uses, at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// The memory that only this process has, in bytes, also where the system compressed it or moved it to the disk.
    pub memory: u64,
    /// The time that all its threads ran since it started.
    pub cpu: Duration,
}

/// Reads it now. `None` where the system doesn't say, as in a browser. It starts no thread and no other program.
pub fn read() -> Option<Usage> { platform::read() }

/// How many threads can run at once, for the share of the computer that the process uses.
pub fn cores() -> usize { thread::available_parallelism().map_or(1, usize::from) }

/// Turns readings into a load.
#[derive(Clone, Copy, Debug, Default)]
pub struct Meter { last: Option<(f64, Duration)> }

impl Meter {
    /// How many cores were busy since the last reading, such as 0.6. `None` for the first one. `now` is in seconds, on any
    /// clock that doesn't go back.
    pub fn busy_cores(&mut self, now: f64, cpu: Duration) -> Option<f64> {
        let (then, before) = self.last.replace((now, cpu))?;
        (now > then).then(|| cpu.saturating_sub(before).as_secs_f64() / (now - then))
    }

    /// Forgets the last reading, so that a pause doesn't count.
    pub fn restart(&mut self) { self.last = None; }
}

#[cfg(unix)]
mod platform {
    use super::Usage;
    use std::{mem::MaybeUninit, time::Duration};

    pub fn read() -> Option<Usage> { Some(Usage { memory: memory()?, cpu: cpu()? }) }

    fn cpu() -> Option<Duration> {
        let mut usage = MaybeUninit::<libc::rusage>::uninit();
        // SAFETY: the pointer is to a `rusage`, which the call fills when it returns 0.
        let usage = unsafe {
            if libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) != 0 { return None }
            usage.assume_init()
        };
        let time = |t: libc::timeval| Duration::from_micros(t.tv_sec as u64 * 1_000_000 + t.tv_usec as u64);
        Some(time(usage.ru_utime) + time(usage.ru_stime))
    }

    /// The footprint, which Activity Monitor shows as "Memory".
    #[cfg(target_os = "macos")]
    fn memory() -> Option<u64> {
        let mut info = MaybeUninit::<libc::rusage_info_v4>::uninit();
        // SAFETY: the pointer is to a `rusage_info_v4`, as the flavour says, and the call fills it when it returns 0.
        unsafe {
            if libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, info.as_mut_ptr().cast()) != 0 { return None }
            Some(info.assume_init().ri_phys_footprint)
        }
    }

    /// The process's own pages, in memory and in the swap. Not the pages of files, which other processes can share.
    #[cfg(target_os = "linux")]
    fn memory() -> Option<u64> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let bytes = |name: &str| {
            let line = status.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
            Some(line.trim().strip_suffix(" kB")?.parse::<u64>().ok()? * 1024)
        };
        // A kernel without swap has no `VmSwap`.
        Some(bytes("RssAnon")? + bytes("VmSwap").unwrap_or(0))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn memory() -> Option<u64> { None }
}

#[cfg(windows)]
mod platform {
    use super::Usage;
    use std::{mem::{size_of, zeroed}, time::Duration};
    use windows_sys::Win32::{Foundation::FILETIME, System::{ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX}, Threading::{GetCurrentProcess, GetProcessTimes}}};

    /// The private bytes: what the process asked for that no other one can share.
    pub fn read() -> Option<Usage> {
        // SAFETY: both structs are plain numbers, for which 0 is valid. The calls get their real sizes and fill them.
        unsafe {
            let process = GetCurrentProcess();
            let mut memory: PROCESS_MEMORY_COUNTERS_EX = zeroed();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            if K32GetProcessMemoryInfo(process, (&raw mut memory).cast(), size) == 0 { return None }
            let [mut created, mut exited, mut kernel, mut user]: [FILETIME; 4] = zeroed();
            if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) == 0 { return None }
            // In steps of 100 ns.
            let time = |t: FILETIME| Duration::from_nanos((u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) * 100);
            Some(Usage { memory: memory.PrivateUsage as u64, cpu: time(kernel) + time(user) })
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    pub fn read() -> Option<super::Usage> { None }
}
