---
title: Make your production server red
description: "Give each SSH server its own colors, icon and entry in the new tab menu, so you always know which machine you're typing on."
head:
    - tag: title
      content: "Terminal colors per SSH server: make production red"
---

Most people who work on servers have a story about running the right command on the wrong one. The prompt did say `prod`, but nobody reads the prompt.

A red window is harder to miss.

## Add the server as a profile

A profile in [Vanitty](/) is a program with its own look. It can be a shell, or `ssh`.

1. Open the settings with <kbd>Ctrl+,</kbd> (<kbd>⌘,</kbd> on macOS) and go to **Profiles**.
2. Click **New profile** and name it, such as "Production".
3. Set **Shell** to `ssh`.
4. Under **Arguments**, type the server, such as `deploy@example.com`, and press Enter.

It's now in the new tab menu, next to your shells.

![The Profiles page of the settings, with shells and two servers](../../../assets/shots/profiles.png)

## Make it red

1. Go to **Appearance**.
2. Under **Scope** at the top, pick "Production". What you change now is only for that profile.
3. Click **Background** and choose a dark red, such as `#2a0808`. Text stays easy to read on it.
4. Set **Border** to a brighter red if you like.

Do the same for staging in dark yellow, and leave your own machine as it is. If everything has a color, none of them is a warning.

One thing to watch: if `ssh` fails right away, say because the server is down, Vanitty opens your own shell in that tab instead and shows a notice. The tab keeps its red color, but you're on your own machine.

## Keep the details in your SSH config

Ports, keys and jump hosts are easier to keep in `~/.ssh/config`. Then they also work for `scp`, `git` and everything else that uses SSH:

```
Host prod
    HostName example.com
    User deploy
    Port 2222
    ServerAliveInterval 60
```

Now the profile's only argument is `prod`. The last line sends a small message every 60 seconds, so that quiet connections aren't dropped.

## Start in tmux

If the connection breaks, whatever was running on the server usually stops with it. tmux keeps it going. Give the profile these arguments, one at a time:

```
-t
prod
tmux new -A -s main
```

That joins the session called `main`, or starts it if there is none. Close the tab, open it again, and you're back where you were.

To copy text from there to your own computer, see [Copy from tmux, Vim and SSH](/blog/copy-from-tmux-vim-ssh/).

## No "unknown terminal" errors

Some terminals use a name that servers don't know, and you get errors like `missing or unsuitable terminal`. [Ghostty](https://ghostty.org/docs/help/terminfo) and [kitty](https://sw.kovidgoyal.net/kitty/faq/) both have help pages about it, and both have ways to fix it.

Vanitty calls itself `xterm-256color`, which nearly every server knows, so there's nothing to copy over.

## Links to servers

If a wiki page or a README shown in the terminal has an `ssh://` link, you can click it. Vanitty shows you where it goes and asks before connecting.

## Try it

Vanitty is free and open source, for Windows, macOS and Linux. See [Install](/docs/install/).
