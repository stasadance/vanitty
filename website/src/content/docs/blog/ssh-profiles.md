---
title: Make your production server red
description: "Give each SSH server its own colors, icon and entry in the new tab menu, so you always know which machine you're typing on."
head:
    - tag: title
      content: "Terminal colors per SSH server: make production red"
---

If your production server looks the same as your laptop, sooner or later you'll run something on the wrong one. Giving it a red background takes a minute.

In Vanitty, open the settings (<kbd>Ctrl+,</kbd>, or <kbd>⌘,</kbd> on macOS) and go to **Profiles**. Click **New profile**, call it "Production", set **Shell** to `ssh` and add the server as an argument, such as `deploy@example.com`. It's now in the new tab menu.

![The Profiles page of the settings, with shells and two servers](../../../assets/shots/profiles.png)

Then go to **Appearance**, pick "Production" under **Scope**, and set **Background** to a dark red. `#2a0808` is dark enough to read normal text on. The other profiles keep their colors.

We'd stop at one or two servers. If all of them have a color, you'll stop noticing.

## When the connection fails

If `ssh` exits right away, for example because the server is down, Vanitty shows a notice and opens your local shell in that tab. The tab stays red, even though you're on your own machine.

## Host settings

Put ports, keys and jump hosts in `~/.ssh/config`, where `scp` and `git` can use them too:

```
Host prod
    HostName example.com
    User deploy
    Port 2222
    ServerAliveInterval 60
```

The profile then needs only `prod` as its argument. `ServerAliveInterval` sends a message every 60 seconds, which stops routers from dropping an idle connection.

## Reconnecting to the same session

With tmux on the server, use these three arguments:

```
-t
prod
tmux new -A -s main
```

This attaches to a session named `main`, or creates it. When your connection drops, open the profile again and everything is still running. Copying text out of it takes [one tmux setting](/blog/copy-from-tmux-vim-ssh/).

## "Missing or unsuitable terminal"

This error means the server has no entry for your terminal's name. Users of [Ghostty](https://ghostty.org/docs/help/terminfo) and [kitty](https://sw.kovidgoyal.net/kitty/faq/) run into it, and those pages have the fix. Vanitty identifies as `xterm-256color`, which practically every server has.
