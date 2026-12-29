# Updates

An app can tell the user that a new version exists, with its release notes and the page to download it from. It does not download or
install the version.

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

![The banner, which says that a version is available, with the links What's New and Skip This Version](img/updates-banner.png)

- **If the user asks,** the dialog opens at once. It tells about a new version, that there is none, or why the check failed.
- **With `every`,** the app also checks on its own, at the start and then this often. It counts from the last good check, also one of an
  earlier start. It shows only a banner, and only for a new version. An error is quiet. After an error, it tries again in an hour.
- **Remind Me Later** hides the version until the next start. So do Escape, Download, and the button that closes the banner.
- **Skip This Version** hides it, and older ones, for good. The dialog still shows it if the user asks.
- **Links** in the notes open only if they start with `https`.
- `check_quietly` checks now as `every` does, for an app with its own times. `open` shows a result that the app has already.

The [showcase](SHOWCASE.md) has all of it on its Updates page, with a small server on the same computer.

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
      "systems": ["macos", "windows"]
    }
  ]
}
```

| Field | What it is |
| --- | --- |
| `app` | The id that the app gives to `Checker::new` |
| `number` | Larger than in the last feed. An app that saw 12 refuses 11 |
| `expires` | The last day on which apps believe the feed, in UTC. **Sign a new feed before it**, also when there is no new version |
| `releases` | The versions, in any order. Keep the old ones for the users who missed them |
| `page` | An `https` address. Nothing else is possible |
| `systems` | `linux`, `macos` or `windows`. Without it, the version is for all |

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

If somebody took the key, that person can sign for all apps that still have it in their list. A new key can't change that: tell the users in another way.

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

What it can't stop: a stolen key, a program that already runs as this user, and a server that gives no answer. After a new installation the app has seen no number yet, so only the last day protects it from an old feed.

## The format

The file is text. The first line is `app-update-feed 1`. Then comes a line `signature <128 hexadecimal digits>` for each key, at most eight, and an
empty line. The rest is the JSON. Each signature covers the first line with its line feed, and the JSON. Fields that the app doesn't know are left out, so a later version can add some.

## What was tested

The tests change and cut each byte of a feed, and check old, expired and foreign feeds, a changed key, and the program. A real server on
the same computer gives errors, redirects and an answer that is too long. By hand, on Linux and
macOS: a server with `https` works, and one with an expired or unknown certificate is refused. Not tested: a proxy, and Windows.
