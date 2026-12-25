---
title: Set up your terminal for Claude Code and Codex
description: "Run several coding agents side by side and know when one needs you: splits, bell sounds, line breaks and getting your layout back after a restart."
head:
    - tag: title
      content: "Terminal setup for Claude Code and Codex: splits, bells, line breaks"
---

Coding agents such as Claude Code and Codex work for minutes at a time, then stop and wait for you. With two or three running, the hard part is noticing which one is waiting.

Here's a setup for that. The agents' settings work in most terminals. The rest is how to do it in [Vanitty](/).

## Give each agent its own pane

Split the window so the agent is on one side and your own shell on the other. That's <kbd>Ctrl+Shift+D</kbd>, or <kbd>⌘D</kbd> on macOS.

If two agents work on the same repository, give each its own folder with a git worktree, so they don't edit the same files:

```sh
git worktree add ../myproject-fix -b fix
```

Once the panes are how you like them, choose **Save Layout** in the menu. **Open Layout** brings back the same splits and folders with fresh shells.

## Hear when one needs you

Programs can ring the terminal's bell. It takes two switches.

**1. Tell the agent to ring it.** For [Claude Code](https://code.claude.com/docs/en/terminal-config), in `~/.claude/settings.json`:

```json
{
    "preferredNotifChannel": "terminal_bell"
}
```

For [Codex](https://learn.chatgpt.com/docs/config-file/config-reference), in `~/.codex/config.toml`:

```toml
[tui]
notifications = true
notification_method = "bel"
```

Codex only does this while you're somewhere else. Set `notification_condition = "always"` to hear it every time.

**2. Turn on the bell in your terminal.** In Vanitty, it's **Bell** on the Terminal page of the [settings](/docs/settings/), and it's off at first. You can pick your own sound there too.

Test it in any pane:

```sh
printf '\a'
```

## See which tab changed

In Vanitty, a tab you're not looking at gets a dot when something in it prints text or rings the bell. Tabs also show the title that the program sets, and Claude Code puts its status in front of that title.

## Line breaks in a prompt

<kbd>Shift+Enter</kbd> only works in terminals that tell programs about the Shift key. Many don't, and Vanitty is one of them for now: it sends a plain Enter, which submits your prompt.

<kbd>Ctrl+J</kbd> adds a line break in Claude Code and Codex, in any terminal. In Claude Code, you can also type `\` and then press Enter.

## Hand over files and screenshots

Drop a file onto the pane, and Vanitty pastes its path with the right quotes. That's the quickest way to point an agent at a screenshot or a log.

The other way around, <kbd>Ctrl</kbd>+Click (<kbd>⌘</kbd>+Click on macOS) on a file path the agent mentions opens the file.

## Keep more of the output

Vanitty keeps 1,000 lines per pane unless you change it. Agents print a lot, so raise **Scrollback** on the Terminal page. Then <kbd>Ctrl+Shift+F</kbd>, or <kbd>⌘F</kbd>, searches all of it.

## After a restart

**Reopen Last Session** brings back your windows, tabs, splits, folders and the text in them. It doesn't restart the programs. For that, ask the agent in each pane to pick up where it left off:

```sh
claude --continue
codex resume
```

## Install

Vanitty is free and open source, for Windows, macOS and Linux. See [Install](/docs/install/).
