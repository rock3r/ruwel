# The Ruwel agent plugin

The Ruwel skill teaches a coding agent how to build, style, debug and test Ruwel interfaces. You
install it once in your agent, and the agent loads it when you work on a Ruwel app. This page
says how to install and update it in Claude Code, Codex, Antigravity and other agents.

The repository is private for now. Each install command below needs a GitHub account that can read
`rock3r/ruwel`.

## Install and update

| Agent | Install | Update |
| --- | --- | --- |
| Claude Code | `claude plugin marketplace add rock3r/ruwel`, then `claude plugin install ruwel@ruwel` | `claude plugin marketplace update ruwel`, then `claude plugin update ruwel@ruwel` |
| Codex | `codex plugin marketplace add rock3r/ruwel`, then `codex plugin add ruwel@ruwel` | `codex plugin marketplace upgrade ruwel`, then `codex plugin add ruwel@ruwel` again |
| Antigravity | `agy plugin install https://github.com/rock3r/ruwel` | Run the same install command again |
| Any other agent | Copy `plugins/ruwel/skills/ruwel/` into the agent's skills folder | Copy the folder again |

The plugin name and the marketplace name are both `ruwel`, so the install id is `ruwel@ruwel`.

### Claude Code

Run these commands in a terminal:

```sh
claude plugin marketplace add rock3r/ruwel
claude plugin install ruwel@ruwel
```

Inside a Claude Code session, `/plugin install ruwel --marketplace rock3r/ruwel` does both steps.
It needs Claude Code 2.1.275 or later.

To check the install, run `claude plugin details ruwel`. Its component inventory lists one skill,
`ruwel`. In a session, the skill is `/ruwel:ruwel`.

The plugin has no `version` field. Claude Code then uses the git commit as the version, so every
change to the plugin reaches users on their next update.

### Codex

Run these commands in a terminal:

```sh
codex plugin marketplace add rock3r/ruwel
codex plugin add ruwel@ruwel
```

`codex plugin list` shows `ruwel@ruwel` as installed. In a session, the skill is `ruwel:ruwel`.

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
plugin and its skill.

Antigravity has no update command for plugins installed from the command line. To update, run the
install command again.

### Other agents

The skill follows the open Agent Skills layout: a `SKILL.md` file and a `references/` folder.
Copy the folder into the folder where your agent reads skills. Many agents read
`~/.agents/skills/`:

```sh
git clone https://github.com/rock3r/ruwel
mkdir -p ~/.agents/skills
cp -R ruwel/plugins/ruwel/skills/ruwel ~/.agents/skills/
```

Copy from `plugins/ruwel/skills/ruwel`, not from `.agents/skills/ruwel`. The second path is a
symbolic link, and `cp -R` copies the link, not the files. To update, pull the repository and copy
the folder again.

## How the repository holds the plugin

This section is for people who change the skill.

| Path | What it holds |
| --- | --- |
| `plugins/ruwel/skills/ruwel/` | The skill: `SKILL.md` and `references/`. This is the only copy |
| `plugins/ruwel/.claude-plugin/plugin.json` | The Claude Code manifest |
| `plugins/ruwel/plugin.json` | The Agent Plugins manifest, which Codex and Antigravity read |
| `.claude-plugin/marketplace.json` | The marketplace for Claude Code. Antigravity reads it too |
| `.agents/plugins/marketplace.json` | The marketplace for Codex |
| `.agents/skills/ruwel` | A symbolic link to `plugins/ruwel/skills/ruwel`, so agents that work in this repository load the skill |
| `.claude/skills` | A symbolic link to `.agents/skills`, because Claude Code reads `.claude/skills/` and not `.agents/skills/` |
| `plugins/ruwel-evals/` | The skill's evals. They are outside the plugin folder, so they do not ship to users. The `files` paths in `evals.json` are relative to this folder |

The plugin ships only the `ruwel` skill. The `babysit-pr` skill in `.agents/skills/` is for work
on this repository, and it is not part of the plugin.

`python3 tools/check_plugin.py` fails when the links, the manifests or the evals do not agree. It
also fails when the plugin folder holds evals or another skill, and when a link in the skill points
outside the skill folder. An installed copy has only the skill folder, so such a link would break.
It also fails when a `ruwel::` path in the skill names an item that `rune-intui/src/ruwel/` does not
declare or re-export with `pub`, such as `ruwel::dropdown_link` for `ruwel::link::dropdown_link`.
`tools/test_check_plugin.py` tests the check and runs it on the repository.

To check the manifests, run the validator of each agent:

```sh
claude plugin validate .
claude plugin validate plugins/ruwel
agy plugin validate plugins/ruwel
```

The validators warn that the manifests have no version. That is on purpose: see the Claude Code
section above.
