//! What another thread of the app does now: where it is, and whether it still takes work. No part of this is in Rune or in the
//! standard library.
//!
//! **Between the stop and the start of the thread, and in the handler of the signal, only what is there now.** The thread can hold the lock of the allocator, of
//! the linker or of anything else. So nothing there may allocate, take a lock or panic: the app would never go on.

/// The most functions of a stack.
#[cfg(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64")))]
const MOST: usize = 128;

#[cfg(target_os = "macos")]
pub use mac::Thread;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub use linux::Thread;
#[cfg(all(windows, target_arch = "x86_64"))]
pub use windows::Thread;

/// A system without a safe way to read the stack.
#[cfg(not(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64"))))]
#[derive(Clone)]
pub struct Thread;
#[cfg(not(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64"))))]
impl Thread {
    pub fn current() -> Option<Self> { Some(Self) }
    pub fn answers(&self, _: std::time::Duration) -> bool { false }
    pub fn stack(&self) -> Result<String, String> { Err("this system gives no safe way to read it".into()) }
}

#[cfg(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64")))]
fn listed(build: Option<String>, frames: impl Iterator<Item = String>) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for (i, frame) in frames.enumerate() { let _ = writeln!(text, "{i:>4}: {frame}"); }
    let _ = write!(text, "\nBuild: {}", build.as_deref().unwrap_or("unknown"));
    text
}

/// The function, or only the file and the place in it when the app has no symbols.
#[cfg(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_env = "gnu")))]
fn place(at: usize, first: bool) -> String {
    // SAFETY: zeros are a valid `Dl_info`, `dladdr` fills it, and its texts live as long as their libraries.
    unsafe {
        use std::ffi::{CStr, c_void};
        let mut info: libc::Dl_info = std::mem::zeroed();
        // The others are return addresses, which can be in the next function already.
        if libc::dladdr((at - usize::from(!first)) as *const c_void, &mut info) == 0 { return format!("{at:#x}") }
        let text = |text: *const libc::c_char| (!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy());
        let file = text(info.dli_fname).unwrap_or_default();
        let name = text(info.dli_sname).map(|name| format!("  {name}")).unwrap_or_default();
        format!("{} + {:#x}{name}", file.rsplit('/').next().unwrap_or_default(), at - info.dli_fbase as usize)
    }
}

/// `thread_suspend`, then the chain of frame pointers. Apple's ABI has them in each function on arm64. On x86_64, Rust leaves them
/// out.
#[cfg(target_os = "macos")]
mod mac {
    use std::{ffi::c_void, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, thread, time::Duration};

    unsafe extern "C" {
        static _dispatch_main_q: c_void;
        fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
    }
    #[cfg(target_arch = "aarch64")]
    unsafe extern "C" {
        fn mach_thread_self() -> u32;
        fn _dyld_get_image_header(index: u32) -> *const u32;
        fn thread_suspend(thread: u32) -> i32;
        fn thread_resume(thread: u32) -> i32;
        fn thread_get_state(thread: u32, flavor: i32, state: *mut u64, count: *mut u32) -> i32;
        fn pthread_get_stackaddr_np(thread: libc::pthread_t) -> *mut u8;
        fn pthread_get_stacksize_np(thread: libc::pthread_t) -> usize;
    }

    #[derive(Clone)]
    #[cfg_attr(not(target_arch = "aarch64"), allow(dead_code))]
    pub struct Thread { port: u32, low: usize, high: usize }

    impl Thread {
        #[cfg(not(target_arch = "aarch64"))]
        pub fn current() -> Option<Self> { Some(Self { port: 0, low: 0, high: 0 }) }
        #[cfg(target_arch = "aarch64")]
        pub fn current() -> Option<Self> {
            // SAFETY: they only ask about this thread. The port stays valid, because nothing gives it back.
            unsafe {
                let me = libc::pthread_self();
                let high = pthread_get_stackaddr_np(me) as usize;
                Some(Self { port: mach_thread_self(), low: high.checked_sub(pthread_get_stacksize_np(me))?, high })
            }
        }

        /// The main queue runs in a dialog of the system too.
        pub fn answers(&self, most: Duration) -> bool {
            extern "C" fn answer(answered: *mut c_void) {
                // SAFETY: it is the `Arc` that `answers` gave away for this one call.
                unsafe { Arc::from_raw(answered.cast::<AtomicBool>()) }.store(true, SeqCst);
            }
            let answered = Arc::new(AtomicBool::new(false));
            // SAFETY: the queue lives as long as the process, and `answer` takes the pointer once. An app that never goes on keeps it.
            unsafe { dispatch_async_f(&raw const _dispatch_main_q, Arc::into_raw(answered.clone()).cast_mut().cast(), answer) };
            thread::sleep(most);
            answered.load(SeqCst)
        }

        #[cfg(not(target_arch = "aarch64"))]
        pub fn stack(&self) -> Result<String, String> { Err("a Mac with an Intel processor gives no safe way to read it".into()) }
        #[cfg(target_arch = "aarch64")]
        pub fn stack(&self) -> Result<String, String> { Ok(super::listed(build(), self.read()?.into_iter().enumerate().map(|(i, at)| super::place(at, i == 0)))) }

        #[cfg(target_arch = "aarch64")]
        pub(super) fn read(&self) -> Result<Vec<usize>, String> {
            let (mut found, mut len) = ([0; super::MOST], 0);
            // SAFETY: it is another thread than this one, and it goes on below in any case. See the top of this file.
            if unsafe { thread_suspend(self.port) } != 0 { return Err("the thread could not be stopped".into()) }
            let known = self.walk(&mut found, &mut len);
            // SAFETY: as above.
            unsafe { thread_resume(self.port) };
            if !known { return Err("the thread could not be read".into()) }
            Ok(found[..len].to_vec())
        }

        #[cfg(target_arch = "aarch64")]
        fn walk(&self, found: &mut [usize; super::MOST], len: &mut usize) -> bool {
            /// The words of an `arm_thread_state64_t`: x0 to x28, fp, lr, sp, pc, and one for the flags.
            const STATE: (i32, usize) = (6, 34);
            let (fp, lr, pc) = (29, 30, 32);
            // The system signs the return addresses of its libraries in the bits above.
            const ADDRESS: usize = (1 << 47) - 1;
            let (mut state, mut count) = ([0u64; STATE.1], STATE.1 as u32 * 2);
            // SAFETY: `state` has as many words as `count` says.
            if unsafe { thread_get_state(self.port, STATE.0, state.as_mut_ptr(), &mut count) } != 0 { return false }
            let mut push = |at: usize| if at & ADDRESS != 0 && let Some(place) = found.get_mut(*len) { *place = at & ADDRESS; *len += 1 };
            // SAFETY: both words are in the stack of the thread, which stands still.
            let saved = |frame: usize| (frame >= self.low && frame.is_multiple_of(8) && frame <= self.high - 16).then(|| unsafe { (*(frame as *const usize), *((frame + 8) as *const usize)) });
            push(state[pc] as usize);
            let mut frame = state[fp] as usize;
            // A function that calls nothing has its return address only in `lr`.
            if saved(frame).is_some_and(|(_, back)| back & ADDRESS != state[lr] as usize & ADDRESS) { push(state[lr] as usize) }
            for _ in 0..super::MOST {
                let Some((next, back)) = saved(frame) else { break };
                push(back);
                if next <= frame { break }
                frame = next;
            }
            true
        }
    }

    /// The UUID of the program, which `dwarfdump --uuid` shows for its symbols too.
    #[cfg(target_arch = "aarch64")]
    fn build() -> Option<String> {
        const UUID: u32 = 0x1b;
        // SAFETY: the header of the program has 8 words. After it come as many commands as it says, each with its kind and its size.
        unsafe {
            let header = _dyld_get_image_header(0);
            if header.is_null() { return None }
            let mut command = header.add(8);
            for _ in 0..*header.add(4) {
                if *command == UUID { return Some(std::slice::from_raw_parts(command.add(2).cast::<u8>(), 16).iter().map(|byte| format!("{byte:02X}")).collect()) }
                command = command.byte_add(*command.add(1) as usize);
            }
        }
        None
    }
}

/// A signal, and the unwinder of the C runtime in its handler. The thread reads itself, so it needs no rights and nothing stops it.
/// In glibc 2.35 and later, libgcc 12 and later finds the tables without a lock.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod linux {
    use std::{ffi::c_void, ptr, sync::{Mutex, Once, PoisonError, atomic::{AtomicU32, AtomicUsize, Ordering::{Acquire, Relaxed, Release}}}, thread, time::{Duration, Instant}};

    unsafe extern "C" {
        fn _Unwind_Backtrace(each: extern "C" fn(*mut c_void, *mut c_void) -> i32, data: *mut c_void) -> i32;
        fn _Unwind_GetIP(context: *mut c_void) -> usize;
    }

    /// The handler, and the function that the kernel returns to after it.
    const OF_THE_SIGNAL: usize = 2;
    static FOUND: [AtomicUsize; super::MOST] = [const { AtomicUsize::new(0) }; super::MOST];
    static LEN: AtomicUsize = AtomicUsize::new(0);
    /// The number of the read that is wanted, and of the last one that is ready. A late answer to an earlier read is no answer.
    static WANTED: AtomicU32 = AtomicU32::new(0);
    static READY: AtomicU32 = AtomicU32::new(0);

    fn signal() -> i32 { libc::SIGRTMIN() + 5 }

    extern "C" fn each(context: *mut c_void, _: *mut c_void) -> i32 {
        const GO_ON: i32 = 0;
        const END: i32 = 4;
        let len = LEN.load(Relaxed);
        let Some(place) = FOUND.get(len) else { return END };
        // SAFETY: the unwinder gives this function its context.
        place.store(unsafe { _Unwind_GetIP(context) }, Relaxed);
        LEN.store(len + 1, Relaxed);
        GO_ON
    }

    extern "C" fn handler(_: i32) {
        // SAFETY: `errno` belongs to this thread, and the code that the signal interrupts can still need it.
        unsafe {
            let errno = *libc::__errno_location();
            let wanted = WANTED.load(Acquire);
            LEN.store(0, Relaxed);
            _Unwind_Backtrace(each, ptr::null_mut());
            READY.store(wanted, Release);
            *libc::__errno_location() = errno;
        }
    }

    #[derive(Clone)]
    pub struct Thread { process: i32, thread: i32 }

    impl Thread {
        pub fn current() -> Option<Self> {
            static ONCE: Once = Once::new();
            // SAFETY: zeros are a valid `sigaction`, and the handler does only what a handler may do.
            ONCE.call_once(|| unsafe {
                // The first call can load libgcc_s, which allocates.
                _Unwind_Backtrace(each, ptr::null_mut());
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = handler as *const () as usize;
                action.sa_flags = libc::SA_RESTART | libc::SA_ONSTACK;
                libc::sigemptyset(&mut action.sa_mask);
                libc::sigaction(signal(), &action, ptr::null_mut());
            });
            // SAFETY: they only ask who this is.
            unsafe { Some(Self { process: libc::getpid(), thread: libc::syscall(libc::SYS_gettid) as i32 }) }
        }

        /// A dialog of the system is another program here, and Rune waits for it. So the app must say so: see `expected_wait`.
        pub fn answers(&self, _: Duration) -> bool { false }

        pub fn stack(&self) -> Result<String, String> { Ok(super::listed(build(), self.read()?.into_iter().enumerate().map(|(i, at)| super::place(at, i == 0)))) }

        pub(super) fn read(&self) -> Result<Vec<usize>, String> {
            static ONE: Mutex<()> = Mutex::new(());
            let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
            let wanted = WANTED.load(Relaxed) + 1;
            WANTED.store(wanted, Release);
            // SAFETY: `current` set the handler of this signal.
            if unsafe { libc::syscall(libc::SYS_tgkill, self.process, self.thread, signal()) } != 0 { return Err("the thread could not be asked".into()) }
            let start = Instant::now();
            while READY.load(Acquire) != wanted {
                // Such as one that waits for a disk that doesn't answer.
                if start.elapsed() > Duration::from_millis(500) { return Err("the thread takes no signal".into()) }
                thread::sleep(Duration::from_micros(50));
            }
            let found = FOUND[..LEN.load(Relaxed)].iter().skip(OF_THE_SIGNAL).map(|at| at.load(Relaxed));
            Ok(found.take_while(|&at| at != 0).collect())
        }
    }

    /// The build ID of the program, which `readelf --notes` shows for its symbols too.
    fn build() -> Option<String> {
        const NOTES: u32 = libc::PT_NOTE;
        const BUILD_ID: u32 = 3;
        extern "C" fn program(info: *mut libc::dl_phdr_info, _: usize, id: *mut c_void) -> i32 {
            // SAFETY: the parts of the program are loaded at these places, and `id` is the variable of `build`.
            unsafe {
                let (info, id) = (&*info, &mut *id.cast::<Option<String>>());
                for part in std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum as usize).iter().filter(|part| part.p_type == NOTES) {
                    let mut notes = std::slice::from_raw_parts((info.dlpi_addr + part.p_vaddr) as *const u8, part.p_memsz as usize);
                    while let Some((head, rest)) = notes.split_first_chunk::<12>() {
                        let word = |i: usize| u32::from_ne_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
                        let (name, bytes) = (word(0) as usize, word(4) as usize);
                        let start = name.next_multiple_of(4);
                        let Some(value) = rest.get(start..start + bytes) else { break };
                        if word(8) == BUILD_ID && rest.starts_with(b"GNU\0") { *id = Some(value.iter().map(|byte| format!("{byte:02x}")).collect()); return 1 }
                        notes = rest.get(start + bytes.next_multiple_of(4)..).unwrap_or_default();
                    }
                }
            }
            // The first is the program. The others are its libraries.
            1
        }
        let mut id: Option<String> = None;
        // SAFETY: it calls `program` before it returns.
        unsafe { libc::dl_iterate_phdr(Some(program), (&raw mut id).cast()) };
        id
    }
}

/// `SuspendThread`, then only a copy of the registers and of the stack. The thread goes on before the copy is read, because
/// `RtlLookupFunctionEntry` can take a lock. Chromium's sampling profiler does the same.
#[cfg(all(windows, target_arch = "x86_64"))]
mod windows {
    use std::{ffi::c_void, ptr, time::Duration};

    /// The `CONTEXT` of x64, in words.
    #[repr(C, align(16))]
    struct Context([u64; 154]);
    impl Context {
        const FLAGS: usize = 0x30 / 8;
        /// `CONTEXT_FULL`: the registers that a function can save.
        const FULL: u64 = 0x10_000b;
        /// From rax to r15.
        const REGISTERS: std::ops::RangeInclusive<usize> = 0x78 / 8..=0xf0 / 8;
        fn rsp(&mut self) -> &mut u64 { &mut self.0[0x98 / 8] }
        fn rip(&mut self) -> &mut u64 { &mut self.0[0xf8 / 8] }
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn OpenThread(access: u32, inherit: i32, id: u32) -> isize;
        fn SuspendThread(thread: isize) -> u32;
        fn ResumeThread(thread: isize) -> u32;
        fn GetThreadContext(thread: isize, context: *mut Context) -> i32;
        fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
        fn RtlLookupFunctionEntry(pc: u64, base: *mut u64, history: *mut c_void) -> *mut c_void;
        fn RtlVirtualUnwind(kind: u32, base: u64, pc: u64, entry: *mut c_void, context: *mut Context, data: *mut *mut c_void, frame: *mut u64, pointers: *mut c_void) -> *mut c_void;
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut isize) -> i32;
        fn GetModuleFileNameW(module: isize, name: *mut u16, size: u32) -> u32;
        fn FreeLibrary(module: isize) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(thread: u32, each: extern "system" fn(isize, isize) -> i32, data: isize) -> i32;
        fn SendMessageTimeoutW(window: isize, message: u32, w: usize, l: isize, flags: u32, millis: u32, result: *mut usize) -> isize;
    }

    #[derive(Clone)]
    pub struct Thread { id: u32, thread: isize, low: usize, high: usize }

    impl Thread {
        pub fn current() -> Option<Self> {
            const SUSPEND_RESUME_AND_READ: u32 = 0x2 | 0x8 | 0x40;
            let (mut low, mut high) = (0, 0);
            // SAFETY: they only ask about this thread. Nothing closes the handle, so it stays valid.
            unsafe {
                GetCurrentThreadStackLimits(&mut low, &mut high);
                let id = GetCurrentThreadId();
                let thread = OpenThread(SUSPEND_RESUME_AND_READ, 0, id);
                (thread != 0).then_some(Self { id, thread, low, high })
            }
        }

        /// A dialog of the system takes the messages of the other windows of its thread too. The window can be one that is
        /// not visible: in a session without a desktop, none is.
        pub fn answers(&self, most: Duration) -> bool {
            extern "system" fn first(window: isize, found: isize) -> i32 {
                // SAFETY: `found` is the variable of `answers`, which waits for this.
                unsafe { *(found as *mut isize) = window };
                0
            }
            const NULL: u32 = 0;
            const ABORT_IF_HUNG: u32 = 2;
            let (mut window, mut result) = (0isize, 0);
            // SAFETY: both only write in the variables above. A window that is gone by then is an error, not a fault.
            unsafe {
                EnumThreadWindows(self.id, first, &raw mut window as isize);
                window != 0 && SendMessageTimeoutW(window, NULL, 0, 0, ABORT_IF_HUNG, most.as_millis() as u32, &mut result) != 0
            }
        }

        pub fn stack(&self) -> Result<String, String> { Ok(super::listed(build(), self.read()?.into_iter().map(place))) }

        pub(super) fn read(&self) -> Result<Vec<usize>, String> {
            // Before the stop, because it allocates. It has room for all of the stack: `RtlVirtualUnwind` doesn't know where a copy ends, so
            // it would read behind one that ends in the middle of a function's part. The system gives memory only to what is used.
            let mut copy = vec![0u64; (self.high - self.low) / 8];
            let mut context = Context([0; 154]);
            context.0[Context::FLAGS] = Context::FULL;
            // SAFETY: it is another thread than this one, and it goes on below in any case. See the top of this file.
            if unsafe { SuspendThread(self.thread) } == u32::MAX { return Err("the thread could not be stopped".into()) }
            // SAFETY: `context` has the size and the alignment of a `CONTEXT`. It returns when the thread has really stopped.
            let known = unsafe { GetThreadContext(self.thread, &mut context) } != 0;
            let low = *context.rsp() as usize;
            // A fiber has another stack.
            let known = known && low.is_multiple_of(8) && (self.low..self.high).contains(&low);
            let words = if known { (self.high - low) / 8 } else { 0 };
            // SAFETY: from its stack pointer to its end, the stack of a thread that stands still can be read.
            if known { unsafe { ptr::copy_nonoverlapping(low as *const u64, copy.as_mut_ptr(), words) } }
            // SAFETY: as for the stop.
            unsafe { ResumeThread(self.thread) };
            if !known { return Err("the thread could not be read".into()) }
            Ok(unwind(&mut context, &mut copy[..words], low))
        }
    }

    /// The module of an address. It stays loaded for as long as this is there: the thread that goes on can unload it, and with it
    /// the tables that `unwind` reads.
    struct Kept(isize);
    impl Kept {
        fn at(at: usize) -> Option<Self> {
            const FROM_ADDRESS: u32 = 4;
            let mut module = 0;
            // SAFETY: with this flag, the second argument is only an address, and no text.
            (unsafe { GetModuleHandleExW(FROM_ADDRESS, at as *const u16, &mut module) } != 0).then_some(Self(module))
        }
    }
    impl Drop for Kept {
        // SAFETY: it gives back what `at` took.
        fn drop(&mut self) { unsafe { FreeLibrary(self.0); } }
    }

    /// Where each function was. What points into the stack must point into the copy, also the registers that are saved in it.
    fn unwind(context: &mut Context, copy: &mut [u64], low: usize) -> Vec<usize> {
        let (new, bytes) = (copy.as_ptr() as usize, size_of_val(copy));
        let moved = |value: u64| if (low..low + bytes).contains(&(value as usize)) { (value as usize - low + new) as u64 } else { value };
        for value in copy.iter_mut() { *value = moved(*value) }
        for register in &mut context.0[Context::REGISTERS] { *register = moved(*register) }
        let (mut found, mut kept) = (vec![], vec![]);
        while found.len() < super::MOST && *context.rip() != 0 {
            let pc = *context.rip();
            found.push(pc as usize);
            let sp = *context.rsp() as usize;
            if sp < new || sp + 8 > new + bytes { break }
            // The module went away since the stop, so nothing knows how to go on.
            let Some(module) = Kept::at(pc as usize) else { break };
            kept.push(module);
            let mut base = 0;
            // SAFETY: the tables stay loaded with `kept`, and the stack pointer is in the copy.
            unsafe {
                let entry = RtlLookupFunctionEntry(pc, &mut base, ptr::null_mut());
                if entry.is_null() {
                    // A function that calls nothing has no table. Its return address is on top. Only the first can be one.
                    if found.len() > 1 { break }
                    *context.rip() = *(sp as *const u64);
                    *context.rsp() += 8;
                } else {
                    let (mut data, mut frame) = (ptr::null_mut(), 0);
                    RtlVirtualUnwind(0, base, pc, entry, context, &mut data, &mut frame, ptr::null_mut());
                }
            }
            if *context.rsp() as usize <= sp { break }
        }
        found
    }

    /// The file and the place in it. The names of the functions are only in the PDB.
    fn place(at: usize) -> String {
        let Some(module) = Kept::at(at) else { return format!("{at:#x}") };
        let mut path = [0u16; 1024];
        // SAFETY: `path` has the size that this says.
        let len = unsafe { GetModuleFileNameW(module.0, path.as_mut_ptr(), path.len() as u32) } as usize;
        format!("{} + {:#x}", String::from_utf16_lossy(&path[..len]).rsplit('\\').next().unwrap_or_default(), at - module.0 as usize)
    }

    /// The GUID and the age of the PDB, as symbol servers write them.
    fn build() -> Option<String> {
        const CODEVIEW: u32 = 2;
        // SAFETY: the headers of the program are loaded with it, and each place below comes from them. See "PE Format" of Microsoft.
        unsafe {
            let base = GetModuleHandleW(ptr::null()) as *const u8;
            let word = |at: usize| base.add(at).cast::<u32>().read_unaligned();
            // The seventh directory of the optional header.
            let directory = word(0x3c) as usize + 24 + 112 + 6 * 8;
            let (first, size) = (word(directory) as usize, word(directory + 4) as usize);
            let entry = (first..first + size).step_by(28).find(|&entry| word(entry + 12) == CODEVIEW)?;
            let data = word(entry + 20) as usize;
            if word(data) != u32::from_le_bytes(*b"RSDS") { return None }
            let short = |at: usize| base.add(at).cast::<u16>().read_unaligned();
            let last: String = (0..8).map(|i| format!("{:02X}", *base.add(data + 12 + i))).collect();
            Some(format!("{:08X}{:04X}{:04X}{last}{:X}", word(data + 4), short(data + 8), short(data + 10), word(data + 20)))
        }
    }
}

#[cfg(all(test, any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", target_env = "gnu"), all(windows, target_arch = "x86_64"))))]
mod tests {
    use super::Thread;
    use std::{alloc::{GlobalAlloc, Layout, System}, hint::black_box, io::Write, sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, mpsc}, thread, time::Duration};

    /// Like the one of the system, but with one lock, so that a thread is often in it. The one of macOS has many.
    struct OneLock;
    static LOCKED: AtomicBool = AtomicBool::new(false);
    impl OneLock {
        fn with<T>(run: impl FnOnce() -> T) -> T {
            while LOCKED.swap(true, SeqCst) { std::hint::spin_loop() }
            let result = run();
            LOCKED.store(false, SeqCst);
            result
        }
    }
    // SAFETY: all of it is done by `System`.
    unsafe impl GlobalAlloc for OneLock {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 { Self::with(|| unsafe { System.alloc(layout) }) }
        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) { Self::with(|| unsafe { System.dealloc(at, layout) }) }
    }
    #[global_allocator]
    static ONE_LOCK: OneLock = OneLock;

    /// A read that allocates while the thread stands would wait for ever.
    #[test]
    fn a_thread_that_allocates_is_read_and_goes_on() {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        static READY: AtomicBool = AtomicBool::new(false);
        static DONE: AtomicBool = AtomicBool::new(false);
        let (send, target) = mpsc::channel();
        let allocates = thread::spawn(move || {
            send.send(Thread::current().unwrap()).unwrap();
            while !DONE.load(SeqCst) {
                black_box(vec![0u8; 100]);
                COUNT.fetch_add(1, SeqCst);
            }
        });
        let reads = thread::spawn(move || {
            let target = target.recv().unwrap();
            while !READY.load(SeqCst) { thread::yield_now() }
            for _ in 0..3000 { target.read().unwrap(); }
            let before = COUNT.load(SeqCst);
            while COUNT.load(SeqCst) == before { thread::yield_now() }
            DONE.store(true, SeqCst);
        });
        // Its first use allocates. From here on, this thread doesn't.
        std::io::stderr().flush().unwrap();
        READY.store(true, SeqCst);
        for _ in 0..300 {
            if DONE.load(SeqCst) || reads.is_finished() { break }
            thread::sleep(Duration::from_millis(100));
        }
        if !DONE.load(SeqCst) && !reads.is_finished() {
            // A panic allocates, which would wait too.
            let _ = std::io::stderr().write_all(b"The reader, or the thread that it read, stands for ever.\n");
            std::process::abort();
        }
        DONE.store(true, SeqCst);
        reads.join().unwrap();
        allocates.join().unwrap();
    }

    /// Such as one with a large array on the stack.
    #[test]
    fn a_large_part_of_the_stack_does_not_end_the_list() {
        type Shared = (mpsc::Sender<Thread>, mpsc::Receiver<()>);
        #[inline(never)]
        fn outer(shared: &Shared) { inner(shared); black_box(shared); }
        #[inline(never)]
        fn inner((ready, end): &Shared) {
            let large = [1u8; 2 << 20];
            black_box(&large);
            ready.send(Thread::current().unwrap()).unwrap();
            end.recv().unwrap();
            black_box(&large);
        }
        let ((ready, target), (end, ended)) = (mpsc::channel(), mpsc::channel());
        let deep = thread::Builder::new().stack_size(8 << 20).spawn(move || outer(&(ready, ended))).unwrap();
        let found = target.recv().unwrap().read().unwrap();
        end.send(()).unwrap();
        deep.join().unwrap();
        let outer = outer as *const () as usize;
        assert!(found.iter().any(|at| (outer..outer + 512).contains(at)), "{outer:#x} is not in {found:#x?}");
    }
}
