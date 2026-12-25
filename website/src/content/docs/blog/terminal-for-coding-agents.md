---
title: Set up your terminal for Claude Code and Codex
description: "Get a sound when Claude Code or Codex is waiting for you, type line breaks, and run several agents in one window."
head:
    - tag: title
      content: "Terminal setup for Claude Code and Codex: splits, bells, line breaks"
---

This covers getting a sound when an agent is waiting for you, typing line breaks, and running a few agents next to each other. The agent settings work in most terminals. The rest is for Vanitty.

## A sound when it needs you

Claude Code only sends notifications by itself in a few terminals. To make it ring the terminal bell everywhere, put this in `~/.claude/settings.json` ([docs](https://code.claude.com/docs/en/terminal-config)):

```json
{
    "preferredNotifChannel": "terminal_bell"
}
```

For Codex, in `~/.codex/config.toml` ([docs](https://learn.chatgpt.com/docs/config-file/config-reference)):

```toml
[tui]
notifications = true
notification_method = "bel"
```

Codex stays quiet while its pane has focus. Add `notification_condition = "always"` if you want to hear it then too.

Your terminal also has to play the bell. In Vanitty that's off by default: turn on **Bell** on the Terminal page of the settings, and choose a sound file if you don't like the built-in one. `printf '\a'` tests it.

## Line breaks

Use <kbd>Ctrl+J</kbd>. It works in Claude Code and Codex, in every terminal.

<kbd>Shift+Enter</kbd> depends on the terminal. In Vanitty it adds a line, without any setup. If it sends your half-written prompt instead, update Vanitty.

## Several agents at once

<kbd>Ctrl+Shift+D</kbd> (<kbd>⌘D</kbd> on macOS) splits the window. If two agents work in the same repository, give each a worktree so they don't edit the same files:

```sh
git worktree add ../myproject-fix -b fix
```

A tab in the background gets a dot when something in it prints or rings the bell. Agents print constantly, so the dot alone won't tell you that one is finished. The tab's title helps more, because Claude Code puts its status there.

If you use the same arrangement every day, **Save Layout** in the menu stores the splits and their folders.

## Files

Dropping a file on a pane pastes its path, which is how you give an agent a screenshot. <kbd>Ctrl</kbd>+Click (<kbd>⌘</kbd>+Click on macOS) opens a path that the agent printed.

## Long output

A pane keeps 1,000 lines by default, and an agent goes through that quickly. Raise **Scrollback** on the Terminal page. <kbd>Ctrl+Shift+F</kbd> (<kbd>⌘F</kbd>) searches it.

## After a reboot

**Reopen Last Session** restores the tabs, splits, folders and text, but not the running programs. In each pane, `claude --continue` or `codex resume` gets the conversation back.
