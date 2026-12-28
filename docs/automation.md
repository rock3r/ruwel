# An agent that drives your app

An agent can look at a running Ruwel app and use it: find elements, click, type, wait, and get pictures. `ruwel-drive` starts the
app and is the MCP (Model Context Protocol) server for the agent. It works with a debug build only.

![The showcase, with "driven by a program" in its title bar](img/automation-showcase.png)

## Drive an app

Build your app and `ruwel-drive`, and give the agent this MCP server:

```json
{ "mcpServers": { "my-app": { "command": "ruwel-drive", "args": ["--use", "target/debug/my-app"] } } }
```

| Start it with | The agent can |
| --- | --- |
| nothing | Look at the app: `windows`, `look`, `wait`, `check_accessibility`, `picture` |
| `--use` | Also use it: `press`, `click`, `drag`, `scroll`, `type_text`, `press_key` |
| `--no-pictures` | Not get pictures of the windows |

The arguments after the app go to the app. The app ends when the agent closes the connection. If something kills `ruwel-drive` itself, the
app stays open, but no program can drive it any more.

- `look` gives what a screen reader gets, with one line for each element. An element without a name for a screen reader has no name for the agent.
- `press` needs a key and the revision of the last `look`. It fails when the window changed after that revision.
- `click`, `drag` and `scroll` take the same units as the places in `look`.

An app that starts with `ruwel::fonts::app` shows "(driven by a program)" in the title of its main window. An app that draws its own title must
call `ruwel::automation::title("My app")`. `ruwel::automation::is_driven()` tells the app that a program can drive it, for example to
use test data.

## Threat model

**What we protect:** the data that the app shows, what the app can do for its user, and the user's files.

**Who is trusted:** the developer who starts the session, and the agent program that this developer chose.

**Who is not trusted:** other users, other computers, other programs of the same user, and **all content that the app shows**. A
message, a web page or a file on the screen can hold text that tries to deceive an agent.

| Threat | What stops it | How we know |
| --- | --- | --- |
| Someone drives the app of a user | A release build has no server, with the flag or with the variable `RUNE_INSPECT_SOCKET` | Tried with a release build of the showcase on Linux |
| Another program connects to the app | `ruwel-drive` starts the app and talks to it through a pipe between the two. There is no socket, no port and no name to connect to | Tried on Linux and macOS |
| The developer does not know that a program can drive the app | The title of the window says it | Tests |
| The agent does more than the developer wants | It can only look, without `--use` | Tests |
| The agent chooses a file, answers a dialog that chooses files, drops a file, starts a recording or ends the app | There are no tools for this. Each tool makes its own request from checked values. A name or an argument that is not in the list is an error | Tests |
| The agent reads or changes the clipboard of the user | With `--use`, Copy and Paste in the app use a clipboard of the session | Tried on Linux, with a second app that used the real clipboard |
| The agent acts on a window that changed | `press` needs the revision. **`click`, `drag`, `scroll`, `type_text` and `press_key` don't have this protection** | Tests, and tried on Linux |
| A picture stays on the disk | It goes to a new folder that only the user can open, and `ruwel-drive` deletes it after it reads it | Tests |
| Text on the screen gives orders to the agent | Nothing here can stop this. `ruwel-drive` tells the agent that the content is data, and that it must ask the user before an action that sends, buys, deletes or shares something | An agent can ignore it |
| A password on the screen | Rune leaves the text of a secure field out of `look`. A picture shows what the user sees. Use `--no-pictures` for such an app | Read in the source of Rune |

### What stays open

- **The agent can do all that the app can do for you.** A click can delete a document or send a message. Use test data and a test account.
- **An app can open a file or a link itself**, when the agent presses the button for it.
- **A debug build has Rune's own server too.** `--inspect-socket PATH` opens it for each program of the same user, with commands that `ruwel-drive`
  leaves out: it can choose files and drop them, and it can record a video with `ffmpeg`. Don't use it for an app with real data.
- **A release build with the feature `tooling` or `hot` of Rune has the server.** So does one with debug assertions. Don't ship these.
- **Without `--use`, the clipboard is the user's.** The agent has no tool that uses it, but the app can.

The live check below passed on Linux (X11) and macOS. Windows and Wayland have not been tried.

## Check that it works

`tools/drive_smoke.py` starts the showcase through `ruwel-drive` and checks what each tool does in the app. It needs a display.

```sh
(cd rune-intui && cargo build --bin showcase --bin ruwel-drive)
python3 tools/drive_smoke.py     # about 2 s
```
