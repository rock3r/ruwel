# Updates

An app can tell the user that a new version exists, with its release notes. It can also install that version, if the user wants it, or
open the page to download it from.

The app reads a feed: one file on its server, which the developer signs. **The signature is what makes it safe.** Without it, whoever
controls the server or the network could show each user a link to their own "update". The app has the public key in its code, and
believes only a feed that the private key signed.

![The dialog with the notes of two new versions, in the light theme](img/updates.png)

- `ruwel_update`, in `rune-intui/update/`, reads and signs the feed. It uses neither Rune nor Ruwel, so any app can use it.
- `ruwel_app::updates` shows a banner and a dialog.

Both work on macOS, Windows and Linux, not in a browser. **Nothing happens on its own:** without these calls, an app asks no server.

## Tell the user

```rust
use ruwel_app::updates::{self, Updates, updates_banner, updates_dialog};
use ruwel_update::Checker;

const FEED: &str = "https://example.com/updates";
const KEYS: &[&str] = &["41c6…"]; // what `ruwel-update new-key` printed

// At the start. The last argument is a file of its own in the app's folder:
let checker = Checker::new("com.example.notes", env!("CARGO_PKG_VERSION"), FEED, KEYS, data_folder.join("updates.json"))?;
let mut updates = Updates::new("Notes", checker).every(Duration::from_secs(24 * 60 * 60));
updates.set_waker(move || waker()); // the one that `AppSpec::setup` gives
// In the poll of the app:
s.updates.poll(tx)
// In the handler of an item of the menu, such as "Check for Updates…":
updates::check(s, tx, |s| &mut s.updates);
// In the view, at the top of the window, and at its root:
updates_banner(s, &t, &icons, scale, |s| &s.updates, |s| &mut s.updates)
updates_dialog(s, cx, &t, |s| &s.updates, |s| &mut s.updates)
```

![The banner, which says that a version is available, with the links Update and Skip This Version](img/updates-banner.png)

- **If the user asks,** the dialog opens at once. It tells about a new version, that there is none, or why the check failed.
- **With `every`,** the app also checks on its own, at the start and then this often. It counts from the last good check, also one of an
  earlier start. It shows only a banner, and only for a new version. An error is quiet. After an error, it tries again in an hour.
- **Not Now** hides the version until the next start. So do Escape, Open Download Page, and the button that closes the banner.
- **Skip This Version** hides it, and older ones, for good. The dialog still shows it if the user asks.
- **Links** in the notes open only if they start with `https`.
- `check_quietly` checks now as `every` does, for an app with its own times. `open` shows a result that the app has already.

The [showcase](SHOWCASE.md) has all of it on its Updates page, with a small server on the same computer.

## Install the version

With an installer, the dialog has the button Update in place of Open Download Page:

![The dialog while it downloads a version, with a bar, the size, and the buttons Cancel and Continue in Background](img/updates-download.png)

1. **Update** downloads the package. The user can go on with their work, or cancel.
2. The installer checks the package and unpacks it next to the app. The app that runs doesn't change.
3. **Restart** asks the windows of the app whether it can quit, as the menu item Quit does. A window can say no. Then the version stays ready.
4. The installer puts the new version in the place of the old one, and starts it.
5. **If the new version ends before it shows its window, the old version comes back.** At its start, it says so in a banner.

If the user quits without Restart, the version is not installed. The next start needs a new check and a new click on Update. So an app
never installs a version that you took back meanwhile. After the last day of the feed, **Update** and **Restart** also look at the server
again first.

**An installer is your own code for now:** implement the trait `Install`, and give it to `Updates::with_installer`. Ruwel will have one that uses
Rune's updater ([#415](https://github.com/rock3r/ruwel/issues/415)). `Updates::install`, `cancel`, `restart` and `step` do the same as the
buttons, for an app with its own.

The key of a package in the feed says for which system it is, such as `macos-aarch64`, `windows-x86_64`, `linux-x86_64-folder` or
`linux-x86_64-appimage`. `ruwel-update package <file>` prints the size and the hash of a package, for the feed.

## Use only the checker

```rust
// On a thread of its own, because `check` waits for the server:
if asked_by_user || checker.due(Duration::from_secs(24 * 60 * 60)) {
    match checker.check() {
        Ok(releases) => show(releases), // the newest first, and none if the app is up to date
        Err(error) => log::warn!("{error}"),
    }
}
```

- **A `Release`** has its version, its day, its notes in Markdown and its page. `check` gives all versions that are newer than the app, so
  the notes can cover what the user missed. It never gives an older one.
- **A preview** such as `1.5.0-beta.1` counts only if a preview runs now. `previews` changes that.
- **`skip`** remembers that the user doesn't want a version. `is_skipped` says so for this version and the older ones. Use it for a check that the user
  did not ask for. `check` gives a skipped version all the same.
- **An error doesn't mean that the app is up to date.** If the user asked, say that the check failed. If not, only log it.
- **The request says nothing** about the user, the computer or the version of the app. The server still sees the IP address, so ask the user before the first check if your rules need it.

`check` gives up after 30 seconds. It uses the proxy and the certificates of the system, and follows up to five redirects, to `https` only.

| Error | What it means |
| --- | --- |
| `Unreachable` | There is no network, the server fails, or its answer is larger than 1 MB |
| `Feed` | The file is no feed, its signature is wrong, or something in it is wrong |
| `OtherApp` | The feed is for another app that uses the same key |
| `Older` | An earlier check saw a feed with a larger number |
| `Different` | An earlier check saw another feed with the same number |
| `Expired` | The last day of the feed is over, or the clock of the computer is wrong |

## Make a feed

Make the key once:

```sh
ruwel-update new-key notes.key
```

It prints the public key, for the app's code. **Keep `notes.key` secret, and keep a copy of it.** Whoever has it can show each user any link.
If you lose it, the apps that users already have get no more updates. Don't put it on the server with the feed.

Write the feed for each new version:

```json
{
  "app": "com.example.notes",
  "number": 12,
  "expires": "2027-06-30",
  "releases": [
    {
      "version": "1.5.0",
      "date": "2026-12-29",
      "notes": "Notes can have **pictures**.",
      "page": "https://example.com/download",
      "systems": ["macos", "windows"],
      "packages": {
        "macos-aarch64": {
          "url": "https://example.com/notes-1.5.0-macos-aarch64.tar.zst",
          "size": 18350112,
          "sha256": "9f2c…"
        }
      }
    }
  ]
}
```

| Field | What it is |
| --- | --- |
| `app` | The id that the app gives to `Checker::new` |
| `number` | Larger than in the last feed, also after a small change. An app that saw 12 refuses 11, and another 12 |
| `expires` | The last day on which apps believe the feed, in UTC. **Sign a new feed before it**, also when there is no new version |
| `releases` | The versions, in any order. Keep the old ones for the users who missed them |
| `page` | An `https` address. Nothing else is possible |
| `systems` | `linux`, `macos` or `windows`. Without it, the version is for all |
| `packages` | What the app can install itself. Without it, the user gets the page |

**To take a version back,** sign a feed without it. An app that has it ready, but did not restart yet, forgets it at its next check.

Sign it, and put the result on the server:

```sh
ruwel-update sign notes.key feed.json updates
```

`sign` refuses a feed that an app could not read, such as one of more than 1 MB. It also refuses a number that is not larger than the one in the old `updates`.

**The server must not change the file.** The signature covers each byte, so another line ending breaks it. If the file is in Git, set it to
`-text` in `.gitattributes`.

### Change the key

1. Make the new key, and add its public key to the list in the app.
2. Sign the feed with both keys: `ruwel-update sign old.key new.key feed.json updates`.
3. When no user has the older app any more, sign only with the new key.

If somebody took the key, that person can offer their own program as an update, and can sign for all apps that still have it in their list. A new key can't change that: tell the users in another way.

## What can go wrong, and what stops it

| Attack or mistake | What stops it |
| --- | --- |
| Somebody changes the feed on the server or on its way | The Ed25519 signature. Nothing in the feed is read before a key agrees |
| Somebody puts back an old feed, to hide a fix | The number, which the app keeps on the disk |
| Somebody shows the same old feed for a long time | The last day |
| Somebody uses the feed of another app of the same developer | The id of the app |
| Somebody uses something else that the key signed | The signature also covers the first line, `app-update-feed 1` |
| The feed offers an older version | The app compares the versions itself |
| A link starts a program or opens a file | The page must start with `https` |
| Somebody changes a package on the server or on its way | The feed has its size and its SHA-256, and the signature covers both. The installer must check the whole file before it unpacks it |
| The developer takes a version back after the download | The next check removes it. A start of the app never installs one that was ready before |
| The new version starts, but works badly | **Nothing.** Test it, take it back, and offer a better one with a larger version number |
| The new version changes the user's data so that the old one can't read it | **Nothing.** Keep a copy of the data before you change its format |

What it can't stop: a stolen key, a program that already runs as this user, and a server that gives no answer. After a new installation the app has seen no number yet, so only the last day protects it from an old feed. The same is true if the app can't write the file of the `Checker`.

## The format

The file is text. The first line is `app-update-feed 1`. Then comes a line `signature <128 hexadecimal digits>` for each key, at most eight, and an
empty line. The rest is the JSON. Each signature covers the first line with its line feed, and the JSON. Fields that the app doesn't know are left out, so a later version can add some.

## What was tested

The tests change and cut each byte of a feed, and check old, expired and foreign feeds, a changed key, and the program. A real server on
the same computer gives errors, redirects and an answer that is too long. By hand, on Linux and
macOS: a server with `https` works, and one with an expired or unknown certificate is refused.

The installation in the tests and in the showcase is not a real one. Not tested: a proxy, and Windows.
