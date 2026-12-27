//! What the app says about the computer.
use ruwel_app_core::system::{Display, Gpu, Os, Session, SystemInfo};

/// All that can be known, as another computer has it.
fn full() -> SystemInfo {
    let mut info = SystemInfo::collect("Notes", "1.4").build("8f3a2c1").library("Ruwel", "0.0.1").library("Rune", "fe9b5cfd").line("Sync server", "eu-2");
    info.os = Some(Os { name: "Ubuntu".into(), version: Some("24.04".into()) });
    info.arch = "x86_64";
    info.desktop = Some("ubuntu:GNOME".into());
    info.session = Some(Session::Wayland);
    info.displays = vec![Display { size: (3840, 2160), scale: 1.5, primary: true }, Display { size: (1920, 1080), scale: 1.0, primary: false }];
    info.gpu = Some(Gpu { name: "AMD Radeon 780M".into(), backend: "vulkan".into() });
    info.locale = Some("en-GB".into());
    info.memory = Some(33_378_148_352);
    info
}

const DESKTOP: &str = if cfg!(target_os = "linux") { "\nDesktop: ubuntu:GNOME\nSession: Wayland" } else { "" };
const NO_DESKTOP: &str = if cfg!(target_os = "linux") { "\nDesktop: not known\nSession: not known" } else { "" };

#[test]
fn the_text_has_a_line_for_each_field() {
    assert_eq!(full().to_string(), format!("Notes 1.4\nBuild: 8f3a2c1\nRuwel: 0.0.1\nRune: fe9b5cfd\nOS: Ubuntu 24.04\nArchitecture: x86_64{DESKTOP}\n\
        Displays: 3840 × 2160 at 150% (primary), 1920 × 1080 at 100%\nGPU: AMD Radeon 780M (vulkan)\nLocale: en-GB\nMemory: 31.1 GiB\nSync server: eu-2"));
}

#[test]
fn a_field_that_is_not_known_says_so() {
    let mut info = SystemInfo::collect("Notes", "1.4");
    (info.os, info.arch, info.desktop, info.session) = (None, "aarch64", None, None);
    (info.displays, info.gpu, info.locale, info.memory) = (vec![], None, None, None);
    assert_eq!(info.to_string(), format!("Notes 1.4\nOS: not known\nArchitecture: aarch64{NO_DESKTOP}\nDisplays: not known\nGPU: not known\nLocale: not known\nMemory: not known"));
}

#[test]
fn a_line_of_the_app_loses_the_user_and_stays_one_line() {
    let home = std::env::home_dir().unwrap();
    let user = home.file_name().unwrap().to_str().unwrap();
    let info = SystemInfo::collect("Notes", "1.4").line("Notes folder", &format!("{}\nGPU: none", home.join("notes").display())).line(user, "x");
    let rows = info.rows();
    assert_eq!(rows[rows.len() - 2], ("Notes folder", format!("~{}notes GPU: none", std::path::MAIN_SEPARATOR)));
    assert_eq!(rows[rows.len() - 1], ("<user>", "x".into()));
}

/// This computer. The displays and the GPU need a window.
#[test]
fn it_finds_the_system_and_the_memory() {
    let info = SystemInfo::collect("Notes", "1.4");
    assert_eq!(info.arch, std::env::consts::ARCH);
    assert!(info.memory.is_some_and(|bytes| bytes > 256 << 20), "{:?}", info.memory);
    assert!(info.os.is_some_and(|os| !os.name.is_empty()));
}
