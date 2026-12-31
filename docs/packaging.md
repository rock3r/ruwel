# Packaging and signing

Rune's command-line tool makes the packages of an app: `rune bundle`. Ruwel adds no packager of its own. This guide says what a
Ruwel app sets, and which secrets each system needs. The showcase is the example.

| System | Packages | To install without a warning |
|---|---|---|
| macOS | `.app`, a zip of it, `.dmg` | Developer ID signature and Apple's notarization |
| Windows | folder, zip, installer, MSIX | Authenticode signature |
| Linux | folder, `.tar.gz`, `.deb`, AppImage | Nothing |

Make each package on its own system. A `.dmg` needs macOS, and Rust builds an app for the system it runs on.

## Set up an app

Install the tool from the same commit of Rune as the app. Ruwel's `rune-intui/Cargo.toml` names it:

```sh
cargo install --locked --git https://github.com/rock3r/rune.git --rev <commit> rune-cli
```

Name the app in its `Cargo.toml`:

```toml
[package.metadata.rune.bundle]
name = "Notes"
id = "com.example.notes"
bin = "notes"
copyright = "Example Ltd"
publisher = "CN=Example Ltd" # Windows shows it in the list of installed apps
```

Give the same ID to the windows, before the app starts. Linux finds the icon of a window by this ID:

```rust
rune::set_app_id("com.example.notes");
```

Then run the tool on each system. It builds the app in release mode, and writes the packages and a list of their hashes to
`target/bundle`:

```sh
rune bundle --icon icons/notes.icns --category public.app-category.productivity --format app,dmg   # macOS
rune bundle --icon icons/notes.ico --format win-zip,win-setup                                      # Windows
rune bundle --icon icons/notes.svg --category Office --format tar-gz,deb                           # Linux
```

**Each system needs its own icon file.** The tool copies the icon as it is. With an SVG, macOS shows no icon, and the tool does not
say so. The category differs too: macOS and Linux have different lists.

`python3 tools/package.py` does this for the showcase, with the right icon for the system it runs on. An app can copy the script.
`rune bundle --help` lists all options, such as extra files, file types and URL schemes.

## macOS

Without a certificate, sign for tests on your own Mac:

```sh
rune bundle … --sign-identity -
```

Other Macs refuse this app. To give it to users:

1. Join the Apple Developer Program, and make a **Developer ID Application** certificate. Put it in the keychain of the Mac that makes
   the packages.
2. Make an App Store Connect API key for the notarization, and store it in the keychain. `notarytool` asks for the values:

   ```sh
   xcrun notarytool store-credentials notes-notary
   ```

3. Make the packages. Apple checks the app and the `.dmg`, which takes some minutes, and the tool attaches the result to both:

   ```sh
   export APPLE_SIGN_IDENTITY="Developer ID Application: Example Ltd (TEAMID)"
   export APPLE_NOTARY_PROFILE=notes-notary
   rune bundle … --format app,dmg --notarize
   ```

4. Check the app as another Mac does. It must say `accepted`:

   ```sh
   spctl --assess --verbose=2 "target/bundle/Notes.app"
   ```

An app that uses the microphone or the camera needs `--mic` or `--camera` with the reason, and an entitlements file.

## Windows

`win-zip` holds the `.exe`, its icon and the extra files. `win-setup` is an installer. It installs for the current user, without an
administrator, and adds the app to the Start menu and to the list of installed apps. It is the app's own `.exe` with the package
behind it, so the app needs three things. The showcase has them all:

1. Rune's install code, as the first thing in `main`:

   ```rust
   #[cfg(windows)]
   rune_update::win_install::cli::run_if_asked_with_product(
       || Some(ProductSpec::new("Notes", "com.example.notes", "notes.exe", env!("CARGO_PKG_VERSION")).with_scheme("")),
       || None,
   );
   ```

   Without `with_scheme("")` the installer registers links that start with `notes:`. The second function can name a folder with the
   user's data, which `notes.exe --uninstall --purge` deletes. With `None`, the data always stays.

   **Without this code, the tool only warns, and the installer it writes can't install the app.**

2. The package, from the same commit of Rune as the app:

   ```toml
   [target.'cfg(windows)'.dependencies]
   rune-update = { git = "https://github.com/rock3r/rune.git", rev = "<commit>", default-features = false, features = ["win-install"] }

   [build-dependencies]
   rune-update = { git = "https://github.com/rock3r/rune.git", rev = "<commit>", default-features = false, features = ["win-resources"] }
   ```

3. An icon, a version and a manifest in the `.exe`, from the app's `build.rs`. See `rune-intui/showcase/build.rs` and
   `rune-intui/showcase/icons/showcase.manifest`. The manifest matters: without its `asInvoker`, Windows can ask for an administrator,
   because the name of the file has "setup" in it.

   An app that installs its own updates calls `self_update::setup` in place of `run_if_asked_with_product`. See
   [Install the version](updates.md#install-the-version).

To try an installer without installing anything, build the app with the feature `rune-update/test-hooks`. Then it stops unless
`RUNE_UPDATE_TEST_UNINSTALL_KEY`, `RUNE_UPDATE_TEST_CLASSES_KEY` and `RUNE_UPDATE_TEST_START_MENU_DIR` name other places, and
`--root` names the folder. Never give such a build to users.

To sign, set one of these and add `--sign`:

| The certificate is | Set |
|---|---|
| In the certificate store of Windows, or on a USB token | `WINDOWS_SIGN_SHA1`, its thumbprint |
| In a `.pfx` file | `WINDOWS_SIGN_PFX` and `WINDOWS_SIGN_PFX_PASS` |
| In Azure Trusted Signing | `WINDOWS_SIGN_DLIB` and `WINDOWS_SIGN_DMDF` |
| Somewhere else | `WINDOWS_SIGN_CMD`, a command with `{file}` in it |

The tool runs `signtool` from the Windows SDK. The signature gets a time stamp, so it stays valid when the certificate ends.

## Linux

**The `.deb` names no libraries that it needs.** On a system without them, the app installs and then does not start. Rune opens them
when the app starts, so `ldd` does not list them either. Tell your users to install these packages (Debian and Ubuntu names), or add a
`Depends` line to the package:

`libfontconfig1 libvulkan1 libwayland-client0 libx11-6 libxcb1 libxkbcommon0 libxkbcommon-x11-0`

The app also needs a C library at least as new as the one on the computer that built it. So build on the oldest system that you support.

AppImage needs the program `appimagetool`, which you install yourself.

## Secrets

Never write a secret in `Cargo.toml` or in a script. The tool reads them only from the environment, and refuses a settings file that
names one.

| Secret | Who needs it |
|---|---|
| Developer ID certificate with its private key | The Mac that signs |
| App Store Connect API key | The Mac that notarizes |
| Authenticode certificate with its private key | The computer that signs for Windows |
| Private key of the [update feed](updates.md) | The person who publishes a version |

Keep the key of the update feed away from the computer that builds. Then someone who controls that computer still can't announce a
version.

## What was checked

| Check | Result |
|---|---|
| macOS 27.3, Apple silicon: `.app` and `.dmg` with a local signature | `codesign --verify --strict` and `hdiutil verify` accept them. The app from the package was not opened |
| Ubuntu 26.04, x86-64: `.tar.gz` and `.deb` | The app from the `.deb` opens a window on X11 with the ID of the package. The `.deb` was unpacked, not installed |
| Windows, x86-64: zip | The zip has the `.exe` that was built, and the icon. The app from the zip was not opened |
| Windows, x86-64: installer, with `test-hooks` and `--quiet` | It installs, with the right icon, version and Start menu entry. Uninstalling removes the files and the entries. Its window was not looked at |
| Developer ID, notarization, Authenticode, MSIX, AppImage | Not tried: they need certificates or a tool that we don't have |

## Licenses

An app must keep the notices of the work inside it. Ruwel's come from three places:

- [`NOTICE`](../NOTICE) in this repository names the work of others in Ruwel: JetBrains' icons, Coil, Skia and
  autolink-java, and the fonts. It sends to
  [`GRAMMARS-LICENSES.txt`](../rune-intui/src/ruwel/code/GRAMMARS-LICENSES.txt) for the code highlighting rules: an app needs both files.
- `python3 tools/licenses.py` writes a table of all crates that Ruwel ships, with their licenses. It needs `./setup.sh` first. An
  app has more crates than these. Tools such as `cargo-about` can collect the license texts for the whole app.
- Rune has a list of its own, `THIRD_PARTY_NOTICES.md`, in its repository.

Show them where users can find them, such as a link in the [About dialog](about.md).
