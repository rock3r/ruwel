# Uploads

`ruwel_app_core::upload` sends a file to the app's own server, such as a bug report. It says how much is out, it can be
cancelled, and it says "sent" only when the server has the whole file.

It is behind the feature `upload`. It works on macOS, Windows and Linux, not in a browser. It is only the client: this page also
[says what the server must do](#the-server).

**Nothing uses it on its own.** The [bug report dialog](bug-report.md#send-the-report) sends a report only in an app that gives it a server.

## Send a file

```rust
use ruwel_app_core::upload::{UploadError, UploadId, Uploader};

const REPORTS: &str = "https://example.com/reports";

let uploader = Uploader::new(REPORTS)?;
let id = UploadId::random()?;
let size = zip.len() as f32;
// In the work of a background task, because `send` waits for the server:
let receipt = uploader.send(&id, "application/zip", zip, |sent| {
    task.report(sent as f32 / size, "Sending the report");
    task.check().is_ok()
})?;
```

`send` calls the function once before it starts, and then about 20 times a second, also when nothing moves. It gets the number of bytes that are out, and
returns false to cancel. See [background-tasks.md](background-tasks.md) for `task`.

**All bytes can be out before the server has them.** So don't write "Sent" when the progress is at its end. Write it when `send`
returns a `Receipt`. The receipt can have a reference, such as `NOTES-42`, for the user to quote. It is text from the server, so
don't open it as a link.

## When it fails

| Error | What it means | What the app can do |
| --- | --- | --- |
| `Cancelled` | The function returned false. The connection is closed | Nothing. The server can have the file if the cancel came late |
| `TryLater` | There is no network, the server has a problem, or its answer was lost | Try again with **the same id**, and not before `after`. `why` is a `Delay`: `Status` when the server is busy, and `Other` for the rest |
| `Refused` | The server doesn't want the file | Say so, and keep the file for the user |
| `NotConfirmed` | The address belongs to a server that doesn't follow the protocol | As above. The app or the server has a mistake |
| `TooLarge` | The file has more bytes than `max_bytes`, which is 32 MB at first | Send less. Nothing went out |

**Keep the id with the file until the server has it.** After a lost answer the app can't know whether the file arrived. With the
same id, another try is safe: the server recognises it. With a new id, the server gets a second report.

`send` fails with `TryLater` after a minute in which nothing happens. `patience` changes that time. A slow upload that goes on has
no limit.

## Send it later

`ruwel_app_core::outbox` keeps files in a folder until the server has them. It sends one after the other on its own thread, tries
again after an error, and goes on after a restart of the app.

```rust
use ruwel_app_core::outbox::{Config, Outbox, State};

// When the app starts. The second argument wakes the window after a change:
let outbox = Outbox::open(Config::new(data_folder.join("outbox"), uploader), move || waker())?;
// The file is on the disk when this returns:
let id = outbox.add(&zip)?;
// In the view:
let text = match outbox.item(&id).map(|item| item.state) {
    Some(State::Queued(None)) => "Waits to be sent".to_owned(),
    Some(State::Queued(Some(why))) => format!("Not sent yet: {why}"),
    Some(State::Sending(bytes)) => format!("Sending, {bytes} bytes"),
    Some(State::Sent(receipt)) => format!("Sent. {}", receipt.reference.unwrap_or_default()),
    Some(State::Failed(_)) | None => "Not sent".to_owned(),
};
```

- **"Queued" is not "sent".** A file is `Sent` only with the receipt of the server. Then it is deleted from the folder.
- **The waits get longer:** half a minute, then twice as long after each try that fails, up to an hour. If the server asks for a longer
  wait, the outbox does that. `try_now` ends the outbox's own wait, but not the one of the server.
- **A file that the server refuses stays in the folder as `Failed`.** The outbox doesn't send it again. `read` gives its bytes, so the
  user can save it. `remove` deletes it.
- **There are limits.** The folder takes at most 20 files and 100 MB, from all processes together. Then `add` fails, and the app must say so. After 30 days a file
  that waits becomes `Failed`, and 30 days later the outbox deletes it.
- **A file belongs to one process.** Two windows of the app in two processes can use the same folder. When a process ends, also in a
  crash, another one takes its files after at most an hour, or when it starts.

**The files are not encrypted.** The outbox keeps the bytes as they are. On macOS and Linux only the user can read the folder. On
Windows it has the access rights of the folder around it, so put it in the user's own data folder.

The [bug report dialog](bug-report.md#send-the-report) uses this outbox, and shows each state to the user.

## What keeps the file safe

- **The address comes from the app.** Never read it from the data that goes up, or from an answer. `Uploader::new` takes only
  `https`, or `http` to `localhost` and the loopback addresses of this computer.
- **It follows no redirect**, so a server can't send the file to another place.
- **It uses the certificates and the proxy of the system**, as the [image loader](image-loading.md) does. A file for this computer
  uses no proxy.
- **An error has no address in its text**, so the log doesn't have it either.
- **A key in the app is not a secret.** `Uploader::header` can add one, but anyone who has the app can read it. The server must
  also limit how much it takes.

The file goes up as it is. Take private data out before that: [report-data.md](report-data.md) does it for a bug report.

## The server

The client sends one request for each try:

```http
PUT /reports/5f0c2a9e4b7d41c8a3f6e1d20b9c7a54 HTTP/1.1
Host: example.com
Content-Type: application/zip
Content-Length: 48211
Upload-Id: 5f0c2a9e4b7d41c8a3f6e1d20b9c7a54

(the file)
```

The last part of the path is the id: 32 characters, `0` to `9` and `a` to `f`. `Upload-Id` has it too. The server must:

1. **Refuse an id of another form.** It becomes a file name or a key, so nothing else may get that far.
2. **Read the whole request**, up to a limit of its own, and keep the file only if all of `Content-Length` arrived.
3. **Answer only when the file is safe**, for example on the disk.
4. **Confirm it with status 200, 201 or 204 and the header `Upload-Id`, with the same id.** Without this header the client says
   `NotConfirmed`, because many servers answer 200 to everything.
5. **Accept the same id and the same file again**, and confirm it as before. That is a second try after a lost answer. The same id
   with another file gets 409.

The confirmation counts as soon as the client has the header. A cancel, or a body that never ends, changes nothing after that.

A confirmation can have the reference as its body, in UTF-8: one line of at most 100 characters, with letters, digits, spaces and
ASCII punctuation. The client ignores all else.

| Status | What the client does |
| --- | --- |
| 200 to 299, with `Upload-Id` | `Receipt` |
| 200 to 299, without it | `NotConfirmed` |
| 408, 425, 429, 500 to 599 | `TryLater`. `Retry-After` in seconds sets `after`, at most a day |
| all others, also redirects | `Refused` |

`rune-intui/app-core/tests/upload_server/mod.rs` is a small server that does this, for the tests. To try a server of your own:

```sh
cargo run -p ruwel-app-core --features upload --example upload -- http://localhost:8080/reports report.zip
```
