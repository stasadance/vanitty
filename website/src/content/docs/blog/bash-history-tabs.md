---
title: Why bash forgets commands from your other tabs
description: "Bash saves history only when a shell exits, so tabs overwrite each other. How to save every command right away, and how to keep a history per pane."
head:
    - tag: title
      content: "Bash history lost between tabs and splits: how to fix it"
---

You ran a long command yesterday, in one of five tabs. Today you press the up arrow, and it's gone.

It's not a bug. It's how bash works unless you tell it otherwise.

## What happens

Each bash keeps its history in memory. It writes that to `~/.bash_history` only when it exits, which causes two problems:

- **The last one wins.** By default, bash replaces the file instead of adding to it. Close five tabs, and you may keep the history of only the last.
- **A crash loses everything.** If the shell is killed, it never gets to write.

Some Linux systems, such as Ubuntu, already fix the first one in the `~/.bashrc` they give you. The second one is left to you.

## Save every command right away

Add this to `~/.bashrc`:

```bash
shopt -s histappend
HISTSIZE=10000
HISTFILESIZE=20000
PROMPT_COMMAND="history -a${PROMPT_COMMAND:+; $PROMPT_COMMAND}"
```

- `histappend` adds to the file instead of replacing it.
- `HISTSIZE` and `HISTFILESIZE` keep more commands. Bash keeps 500 if you don't say.
- `history -a` runs before every prompt and writes what's new.

We tried it by killing a shell in the middle of a session. With these lines, the commands were in the file. Without them, there was no file at all.

If your `~/.bashrc` already sets `HISTSIZE` or `HISTFILESIZE`, change those lines instead of adding more.

## Sharing between open tabs

You may find a longer version online that also runs `history -c` and `history -r`, so that every tab sees every command at once. Try it before you keep it. The up arrow then gives you the last command from _any_ tab, which may be one you didn't mean to run here.

## A history for each pane

What you often want is both: everything saved in one place, and an up arrow that remembers what you did _here_.

[Vanitty](/) does that for bash on macOS and Linux, with nothing to set up. Your normal history file works as before. Next to it, each pane keeps a list of its own commands. When you [reopen your last session](/blog/restore-terminal-tabs/), every pane gets its list back. In the pane that ran your server, the up arrow starts your server.

A command is saved when it starts, so one that was still running when the window closed is there too.

You can turn it off with **Per-pane shell history** under Session & Updates in the [settings](/docs/settings/).

## In other shells

- **zsh** has this built in. `setopt INC_APPEND_HISTORY` saves commands right away, and `setopt SHARE_HISTORY` also shares them between open tabs. Use one or the other.
- **fish** saves each command as you run it.

Vanitty's history per pane is only for bash so far.
