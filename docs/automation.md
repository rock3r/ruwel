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
| nothing | Look at the app: `windows`, `look`, `wait`, `quick_accessibility_check`, `picture` |
| `--use` | Also use it: `press`, `click`, `drag`, `scroll`, `type_text`, `press_key` |
| `--no-pictures` | Not get pictures of the windows |

The arguments after the app go to the app. The app quits when the agent closes the connection. An app that asks a question first, such as
"Save the changes?", is stopped after 3 seconds. If something kills `ruwel-drive` itself, the app stays open, but no program can drive it any more.

- `look` gives what a screen reader gets, with one line for each element. An element without a name for a screen reader has no name for the agent.
- `press` needs a key, and a `look` at the same window before it. It fails when the window changed after that `look`.
  A text field takes no `press`: the agent clicks its place, and then types.
- An error about time does not mean that nothing happened. The agent must look before it tries again, or it can send something twice.
- `click`, `drag` and `scroll` take the same units as the places in `look`.
- `quick_accessibility_check` is Rune's own check. It finds names that are missing and text with a low contrast, also in Jewel's own colours. It
  does not try the keyboard, and it does not find elements with a wrong role. [`ui.check_accessibility()`](testing-apps.md#accessibility) in a test finds these too.

An app that starts with `ruwel::fonts::app` shows "(driven by a program)" in the title of its main window. An app that draws its own title must
call `ruwel::automation::title("My app")`. `ruwel::automation::is_driven()` tells the app that a program can drive it, for example to
use test data.

## Threat model

**What we protect:** the data that the app shows, what the app can do for its user, and the user's files.

**Who is trusted:** the developer who starts the session, the agent program that this developer chose, and the **code** of the app. The app runs
with all the rights of the developer, and `ruwel-drive` believes its answers. Don't use it for a program that you would not start yourself.

**Who is not trusted:** other users, other computers, programs that try to connect, and **all content that the app shows**. A
message, a web page or a file on the screen can hold text that tries to deceive an agent.

| Threat | What stops it | How we know |
| --- | --- | --- |
| Someone drives the app of a user | A normal release build has no server, with the flag or with the variable `RUNE_INSPECT_SOCKET`. See below for the exceptions | Tried with a release build of the showcase on Linux |
| Another program connects to the app | `ruwel-drive` starts the app and talks to it through a pipe between the two. There is no socket, no port and no name to connect to. It refuses an argument for the app that would open a socket | Tried on Linux and macOS |
| The developer does not know that a program can drive the app | The title of the main window says it. A title bar that the app draws itself needs `automation::title` | Tests |
| The agent does more than the developer wants | It can only look, without `--use` | Tests |
| The agent gives the app a file of its choice, starts a recording or uses another command of Rune's server | There are no tools for this. Each tool makes its own request from checked values. A name or an argument that is not in the list is an error | Tests |
| The agent reads or changes the clipboard of the user | With `--use`, Copy and Paste in the app use a clipboard of the session. This is also true for Ruwel's menus and popups. It is not true for a window that the app opens with Rune's `Overlay`, or for code that uses the clipboard without Rune | Tried on Linux, with a second app that used the real clipboard. `Overlay`: read in the source |
| The agent acts on a window that changed | `press` fails. **`click`, `drag`, `scroll`, `type_text` and `press_key` don't have this protection** | Tests, and tried on Linux |
| A picture stays on the disk, or another file is read in its place | It goes to a new folder that only the user can open. `ruwel-drive` reads only a real file that is a PNG, and then deletes the file and the folder. Another program of the same user could still change the file in that moment | Tests |
| Text on the screen gives orders to the agent | Nothing here can stop this. `ruwel-drive` tells the agent that the content is data, and that it must ask the user before an action that sends, buys, deletes or shares something | An agent can ignore it |
| A password on the screen | Rune leaves the text of a secure field out of `look`. A picture shows what the user sees. Use `--no-pictures` for such an app | Read in the source of Rune |

### What stays open

- **The agent can do all that the app can do for you**, with its buttons, menus and shortcuts. It can delete a document, send a message, open a file or a
  link, drag a file out of the app, or quit. Use test data and a test account.
- **A debug build has Rune's own server too.** `--inspect-socket PATH` opens it for each program of the same user, with commands that `ruwel-drive`
  leaves out: it can choose files and drop them, and it can record a video with `ffmpeg`. Don't use it for an app with real data.
- **A release build with the feature `tooling`, `hot` or `test-hooks` of Rune has the server.** So does one with debug assertions and the feature `devtools`.
  Don't ship these.
- **Without `--use`, the clipboard is the user's.** The agent has no tool that uses it, but the app can.

The live check below passed on Linux (X11) and macOS. Windows and Wayland have not been tried.

## Check that it works

`tools/drive_smoke.py` starts the showcase through `ruwel-drive` and checks what each tool does in the app. It needs a display.

```sh
(cd rune-intui && cargo build --bin showcase --bin ruwel-drive)
python3 tools/drive_smoke.py     # about 10 s
```
