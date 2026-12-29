//! What a bug report must say about the app and the computer, without what says who the user is. See `docs/about.md`.
use std::{env, fmt, sync::OnceLock};

use rune::{FrameGate, FrameObservation};

use crate::redact::Redactor;

/// The app, and the computer it runs on. Its [`Display`](fmt::Display) form is the text for a bug report.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemInfo {
    pub app: String,
    pub version: String,
    pub build: Option<String>,
    /// Name and version.
    pub libraries: Vec<(String, String)>,
    pub os: Option<Os>,
    /// The architecture that the app was built for.
    pub arch: &'static str,
    /// Linux only, as `XDG_CURRENT_DESKTOP` has it, such as `ubuntu:GNOME`.
    pub desktop: Option<String>,
    /// Linux only.
    pub session: Option<Session>,
    pub displays: Vec<Display>,
    /// The GPU that draws the app. Only an app that calls [`watch_gpu`] has it.
    pub gpu: Option<Gpu>,
    /// The language that the user prefers most, such as `en-GB`.
    pub locale: Option<String>,
    /// All the memory of the computer, in bytes.
    pub memory: Option<u64>,
    lines: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Os {
    pub name: String,
    pub version: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session { Wayland, X11 }

/// Without its name, which can be the user's, such as "Ann's iPad".
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// In pixels.
    pub size: (u32, u32),
    pub scale: f64,
    pub primary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    /// What Rune draws with, such as `vulkan`.
    pub backend: String,
}

static GPU: OnceLock<Gpu> = OnceLock::new();

pub(crate) fn note_gpu(meta: &rune::GpuMeta) {
    let _ = GPU.set(Gpu { name: meta.adapter_name.to_string(), backend: meta.backend.to_owned() });
}

/// Remembers which GPU draws the app's window, for [`SystemInfo::collect`]. It takes the place of the app's own
/// [`rune::App::on_frame_observation_when`], and stops after the first frame that says which GPU it is.
/// An app with the profiler calls `profiler::frames` in its place, which remembers the GPU too.
pub fn watch_gpu<S: 'static>(app: rune::App<S>) -> rune::App<S> {
    let gate = FrameGate::new(true);
    let seen = gate.clone();
    app.on_frame_observation_when(gate, move |observation| if let FrameObservation::GpuMeta(meta) = observation {
        note_gpu(meta);
        seen.set_enabled(false);
    })
}

impl SystemInfo {
    /// Reads all it can. Call it on the UI thread while a window is open, or it has no displays.
    pub fn collect(app: impl Into<String>, version: impl Into<String>) -> Self {
        let var = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
        let linux = cfg!(target_os = "linux");
        Self {
            app: app.into(),
            version: version.into(),
            build: None,
            libraries: Vec::new(),
            os: platform::os(),
            arch: env::consts::ARCH,
            desktop: linux.then(|| var("XDG_CURRENT_DESKTOP")).flatten(),
            session: linux.then(|| session(var)).flatten(),
            displays: rune::displays().into_iter().map(|d| Display { size: d.size, scale: d.scale, primary: d.primary }).collect(),
            gpu: GPU.get().cloned(),
            locale: rune::system_languages().into_iter().next(),
            memory: platform::memory(),
            lines: Vec::new(),
        }
    }

    /// The build number or the commit of the app.
    pub fn build(mut self, build: impl Into<String>) -> Self { self.build = Some(build.into()); self }

    pub fn library(mut self, name: impl Into<String>, version: impl Into<String>) -> Self { self.libraries.push((name.into(), version.into())); self }

    /// Adds a line of the app's own, without the user's name and home folder.
    pub fn line(mut self, label: &str, value: &str) -> Self {
        let redactor = Redactor::for_this_user();
        let clean = |text: &str| redactor.redact(text).replace(char::is_control, " ");
        self.lines.push((clean(label), clean(value)));
        self
    }

    /// Each line of the text after the first, as a label and a value.
    pub fn rows(&self) -> Vec<(&str, String)> {
        let known = |value: Option<String>| value.unwrap_or_else(|| "not known".to_owned());
        let list = |items: Vec<String>| (!items.is_empty()).then(|| items.join(", "));
        let session = self.session.map(|session| format!("{session:?}"));
        let mut rows = Vec::new();
        rows.extend(self.build.clone().map(|build| ("Build", build)));
        rows.extend(self.libraries.iter().map(|(name, version)| (&**name, version.clone())));
        rows.push(("OS", known(self.os.as_ref().map(Os::to_string))));
        rows.push(("Architecture", self.arch.to_owned()));
        if cfg!(target_os = "linux") {
            rows.push(("Desktop", known(self.desktop.clone())));
            rows.push(("Session", known(session)));
        }
        rows.push(("Displays", known(list(self.displays.iter().map(Display::to_string).collect()))));
        rows.push(("GPU", known(self.gpu.as_ref().map(Gpu::to_string))));
        rows.push(("Locale", known(self.locale.clone())));
        rows.push(("Memory", known(self.memory.map(|bytes| format!("{:.1} GiB", bytes as f64 / f64::from(1 << 30))))));
        rows.extend(self.lines.iter().map(|(label, value)| (&**label, value.clone())));
        rows
    }
}

/// The app and its version, and then a line for each of [`SystemInfo::rows`].
impl fmt::Display for SystemInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.app, self.version)?;
        self.rows().iter().try_for_each(|(label, value)| write!(f, "\n{label}: {value}"))
    }
}

impl fmt::Display for Os {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        self.version.iter().try_for_each(|version| write!(f, " {version}"))
    }
}

impl fmt::Display for Display {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.size;
        write!(f, "{width} × {height} at {:.0}%{}", self.scale * 100.0, if self.primary { " (primary)" } else { "" })
    }
}

impl fmt::Display for Gpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{} ({})", self.name, self.backend) }
}

fn session(var: impl Fn(&str) -> Option<String>) -> Option<Session> {
    match var("XDG_SESSION_TYPE").as_deref() {
        Some("wayland") => Some(Session::Wayland),
        Some("x11") => Some(Session::X11),
        // A program that ssh or a service started has another type, or none, but it can still have a display.
        _ if var("WAYLAND_DISPLAY").is_some() => Some(Session::Wayland),
        _ => var("DISPLAY").map(|_| Session::X11),
    }
}

/// The name and the version in a file as `/etc/os-release`. Some systems have no version, such as Arch Linux.
#[cfg(any(target_os = "linux", test))]
fn os_release(text: &str) -> Option<Os> {
    let field = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('=')).map(|value| value.trim_matches(['"', '\'']).to_owned());
    Some(Os { name: field("NAME")?, version: field("VERSION_ID") })
}

/// The bytes in a line as `MemTotal:  32595848 kB` of `/proc/meminfo`.
#[cfg(any(target_os = "linux", test))]
fn mem_total(text: &str) -> Option<u64> {
    let kib: u64 = text.lines().find_map(|line| line.strip_prefix("MemTotal:"))?.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(kib * 1024)
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::read_to_string;

    pub fn os() -> Option<super::Os> { super::os_release(&read_to_string("/etc/os-release").or_else(|_| read_to_string("/usr/lib/os-release")).ok()?) }
    pub fn memory() -> Option<u64> { super::mem_total(&read_to_string("/proc/meminfo").ok()?) }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::{ffi::CStr, ptr::null_mut};

    pub fn os() -> Option<super::Os> {
        let version = CStr::from_bytes_until_nul(&sysctl::<64>(c"kern.osproductversion")?).ok()?.to_str().ok()?.to_owned();
        Some(super::Os { name: "macOS".to_owned(), version: Some(version) })
    }

    pub fn memory() -> Option<u64> { sysctl(c"hw.memsize").map(u64::from_ne_bytes) }

    fn sysctl<const N: usize>(name: &CStr) -> Option<[u8; N]> {
        let (mut value, mut len) = ([0; N], N);
        // SAFETY: it writes at most `len` bytes in `value`.
        let result = unsafe { libc::sysctlbyname(name.as_ptr(), value.as_mut_ptr().cast(), &mut len, null_mut(), 0) };
        (result == 0).then_some(value)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use windows_sys::{
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX, OSVERSIONINFOW},
    };

    pub fn os() -> Option<super::Os> {
        let mut info = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        // SAFETY: `info` has its size, as the call needs.
        let status = unsafe { RtlGetVersion(&mut info) };
        let version = format!("{}.{}.{}", info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber);
        (status == 0).then(|| super::Os { name: "Windows".to_owned(), version: Some(version) })
    }

    pub fn memory() -> Option<u64> {
        let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: `status` has its size, as the call needs.
        (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    pub fn os() -> Option<super::Os> { None }
    pub fn memory() -> Option<u64> { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_and_the_version_of_a_linux_system() {
        let of = |text| os_release(text).map(|os| os.to_string());
        assert_eq!(of("PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nVERSION=\"24.04.1\"").as_deref(), Some("Ubuntu 24.04"));
        assert_eq!(of("NAME='Alpine Linux'\nVERSION_ID=3.20.1").as_deref(), Some("Alpine Linux 3.20.1"));
        assert_eq!(of("NAME=\"Arch Linux\"\nID=arch").as_deref(), Some("Arch Linux"));
        assert_eq!(of("ID=arch"), None);
    }

    #[test]
    fn the_memory_of_a_linux_system() {
        assert_eq!(mem_total("MemTotal:       32595848 kB\nMemFree: 1 kB"), Some(32_595_848 * 1024));
        assert_eq!(mem_total("MemFree: 1 kB"), None);
    }

    #[test]
    fn the_session_type_wins_over_the_displays() {
        let of = |vars: &[(&str, &str)]| session(|name| vars.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned()));
        assert_eq!(of(&[("XDG_SESSION_TYPE", "x11"), ("WAYLAND_DISPLAY", "wayland-0")]), Some(Session::X11));
        // XWayland sets `DISPLAY` too.
        assert_eq!(of(&[("XDG_SESSION_TYPE", "wayland"), ("DISPLAY", ":0")]), Some(Session::Wayland));
        assert_eq!(of(&[("XDG_SESSION_TYPE", "tty"), ("WAYLAND_DISPLAY", "wayland-0"), ("DISPLAY", ":0")]), Some(Session::Wayland));
        assert_eq!(of(&[("DISPLAY", ":0")]), Some(Session::X11));
        assert_eq!(of(&[("XDG_SESSION_TYPE", "tty")]), None);
    }
}
