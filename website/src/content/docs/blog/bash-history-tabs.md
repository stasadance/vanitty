---
title: Why bash forgets commands from your other tabs
description: "Bash saves history only when a shell exits, so tabs overwrite each other. How to save every command right away, and how to keep a history per pane."
head:
    - tag: title
      content: "Bash history lost between tabs and splits: how to fix it"
---

Bash writes its history to `~/.bash_history` when the shell exits, and by default it overwrites the file. If you close five tabs, you're left with the history of whichever closed last. If a shell gets killed, its history is never written.

Put this in `~/.bashrc`:

```bash
shopt -s histappend
HISTSIZE=10000
HISTFILESIZE=20000
PROMPT_COMMAND="history -a${PROMPT_COMMAND:+; $PROMPT_COMMAND}"
```

`histappend` makes bash append on exit, and `history -a` writes new commands to the file every time the prompt appears. The two sizes are there because bash otherwise keeps only 500 commands. Ubuntu's stock `~/.bashrc` already turns on `histappend` and sets both sizes, so edit those lines there.

To check it, we started a shell, ran a command and killed the shell with `kill -9`. The command was in the history file. Without the lines above, the file didn't exist.

## Sharing history between open tabs

A longer version of this snippet also runs `history -c; history -r` at every prompt, so each tab picks up what the others ran. The catch is the up arrow: it now gives you the last command from any tab, and it's easy to rerun something in the wrong folder.

## Separate history per pane

Vanitty keeps a second history file for every pane, for bash on macOS and Linux. Your `~/.bash_history` works as usual. When you [reopen a session](/blog/restore-terminal-tabs/), each pane loads its own commands last, so the up arrow starts with what you ran in that pane.

Commands are recorded when they start, so a dev server that was still running when you closed the window is in there. The setting is called **Per-pane shell history**, under Session & Updates.

It doesn't work with zsh or fish yet. In zsh, `setopt INC_APPEND_HISTORY` writes commands as you run them, and `SHARE_HISTORY` does that and shares them between tabs. Set one of the two. Fish already saves each command as you run it.
