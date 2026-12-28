# The Ruwel agent plugin

The Ruwel plugin ships two skills for coding agents: `ruwel` and `rune`. The `ruwel` skill covers
how to start an app, the components by task, the parts of `ruwel-app` and `ruwel-app-core`, tests with
`ruwel-test`, the layout linter and the inspector. The `rune` skill covers element keys, `El`, `Cx`,
`Tx`, layout, handlers, colour, headless `Runtime` tests and Ruwel's Rune patches.

Both skills link to each other. Install the plugin once in your agent, and the agent loads the
skill that fits your task. This page shows how to install and update the plugin in Claude Code,
Codex, Antigravity and other agents.

The repository is private for now. Each install command below needs a GitHub account that can read
`rock3r/ruwel`.

## Install and update

| Agent | Install | Update |
| --- | --- | --- |
| Claude Code | `claude plugin marketplace add rock3r/ruwel`, then `claude plugin install ruwel@ruwel` | `claude plugin marketplace update ruwel`, then `claude plugin update ruwel@ruwel` |
| Codex | `codex plugin marketplace add rock3r/ruwel`, then `codex plugin add ruwel@ruwel` | `codex plugin marketplace upgrade ruwel`, then `codex plugin add ruwel@ruwel` again |
| Antigravity | `agy plugin install https://github.com/rock3r/ruwel` | Run the same install command again |
| Any other agent | Copy `plugins/ruwel/skills/rune/` and `plugins/ruwel/skills/ruwel/` into the agent's skills folder | Copy both folders again |

The plugin name and the marketplace name are both `ruwel`, so the install id is `ruwel@ruwel`.

### Claude Code

Run these commands in a terminal:

```sh
claude plugin marketplace add rock3r/ruwel
claude plugin install ruwel@ruwel
```

Inside a Claude Code session, `/plugin install ruwel --marketplace rock3r/ruwel` does both steps.
It needs Claude Code 2.1.275 or later.

To check the install, run `claude plugin details ruwel`. Its component inventory lists two skills,
`rune` and `ruwel`. In a session, the skills are `/ruwel:rune` and `/ruwel:ruwel`.

The plugin has no `version` field. Claude Code then uses the git commit as the version, so every
change to the plugin reaches users on their next update.

### Codex

Run these commands in a terminal:

```sh
codex plugin marketplace add rock3r/ruwel
codex plugin add ruwel@ruwel
```

`codex plugin list` shows `ruwel@ruwel` as installed. In a session, the skills are `ruwel:rune` and
`ruwel:ruwel`.

Codex stores the plugin under version `1.0.0` because the manifest has no version. To update,
refresh the marketplace and run `codex plugin add ruwel@ruwel` again. The second command replaces
the stored copy.

### Antigravity

Run this command in a terminal:

```sh
agy plugin install https://github.com/rock3r/ruwel
```

Antigravity reads the marketplace file at the root of the repository
(`.claude-plugin/marketplace.json`) and installs the `ruwel` plugin that it lists. You can also
install from a local clone: `agy plugin install ./ruwel` for the whole repository, or
`agy plugin install ./ruwel/plugins/ruwel` for the plugin folder only. `agy plugin list` shows the
plugin and its skills.

Antigravity has no update command for plugins installed from the command line. To update, run the
install command again.

### Other agents

Each skill follows the open Agent Skills layout: a `SKILL.md` file and a `references/` folder. Copy
both skill folders into the folder where your agent reads skills so the links between `rune` and
`ruwel` resolve. Many agents read `~/.agents/skills/`:

```sh
git clone https://github.com/rock3r/ruwel
mkdir -p ~/.agents/skills
cp -R ruwel/plugins/ruwel/skills/rune ruwel/plugins/ruwel/skills/ruwel ~/.agents/skills/
```

Copy from `plugins/ruwel/skills/` rather than `.agents/skills/`. The paths in `.agents/skills/` are
symbolic links, and `cp -R` copies the links instead of the files. To update, pull the repository
and copy both folders again.

## How the repository holds the plugin

This section is for people who change the skills.

| Path | What it holds |
| --- | --- |
| `plugins/ruwel/skills/rune/` | The Rune skill: `SKILL.md` and `references/`. This is the only copy |
| `plugins/ruwel/skills/ruwel/` | The Ruwel skill: `SKILL.md` and `references/`. This is the only copy |
| `plugins/ruwel/.claude-plugin/plugin.json` | The Claude Code manifest |
| `plugins/ruwel/plugin.json` | The Agent Plugins manifest, which Codex and Antigravity read |
| `.claude-plugin/marketplace.json` | The marketplace for Claude Code. Antigravity reads it too |
| `.agents/plugins/marketplace.json` | The marketplace for Codex |
| `.agents/skills/rune`, `.agents/skills/ruwel` | Symbolic links to their folders in `plugins/ruwel/skills/`, so agents that work in this repository load both skills |
| `.claude/skills` | A symbolic link to `.agents/skills`, because Claude Code reads `.claude/skills/` instead of `.agents/skills/` |
| `plugins/rune-evals/`, `plugins/ruwel-evals/` | Each skill's evals. They stay outside the plugin folder, so they do not ship to users. The `files` paths in each `evals.json` are relative to its folder |

The plugin ships only the `rune` and `ruwel` skills. The `babysit-pr` skill in `.agents/skills/` is
for work on this repository, and it does not ship in the plugin.

`python3 tools/check_plugin.py` fails when the links, the manifests or the evals do not agree. It
also fails when the plugin folder holds evals or another skill, or when a relative link in a skill
points outside `plugins/ruwel/skills/`. An installed copy has only that skills folder, so a link
outside it breaks.

The script also checks each path of `ruwel::`, `ruwel_app::`, `ruwel_app_core::`, `ruwel_test::` and
`rune::` in the skills against the source of that crate. It skips a crate when its source is absent,
such as Rune before `./setup.sh` runs. `tools/test_check_plugin.py` tests the script and runs it on
the repository.

**Each public component must be in `components.md` or `app-parts.md`.** The script finds the functions
that return an `El` and the types with a `view`. When you add a component, give it a line there that
says when to use it. If an app never calls it, add it to `NOT_IN_CATALOGUE` in the script, with the reason.

### The examples compile

`cargo test -p ruwel-agent-pack` compiles each `rust` block of `plugins/ruwel/skills/ruwel/references/`.
It opens each example in a window, in the light and the dark theme, checks its layout, clicks its
buttons, and checks that its icons are in the program. `rune-intui/agent-pack/build.rs` takes the blocks
from the Markdown files, so there is no copy to keep up to date. The first word of a block says what it is:

| A block that starts with | Is |
| --- | --- |
| `use`, and has a `fn main` | A whole program. Its own tests run too |
| `use`, without a `fn main` | The imports for the examples after it in the file |
| `fn`, `const` or `impl` | Code that the examples of the same file use |
| Anything else | An example: code that ends in an `El`, an `Option`, a `Vec` or a tuple of them |

An example can use `s` (the state), `cx`, `t` (the theme), `icons` and `scale`. A line
`// State: name: Type = value` gives the state a field. The examples of a file share one state, so a
field needs a name that no other example of the file has. The name of the test in a failure has the
file, and its output has the line of the example.

To check the manifests, run the validator of each agent:

```sh
claude plugin validate .
claude plugin validate plugins/ruwel
agy plugin validate plugins/ruwel
```

The validators warn that the manifests have no version. That is on purpose: see the Claude Code
section above.
