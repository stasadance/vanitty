---
title: Is there a Ghostty for Windows?
description: "Ghostty has no Windows app and isn't planning one. Where that stands in December 2026, the unofficial builds, and other terminals to use on Windows."
head:
    - tag: title
      content: "Ghostty on Windows in 2026: status and alternatives"
---

No, and there won't be one from the Ghostty project any time soon. [Ghostty](https://ghostty.org) runs on macOS, Linux and FreeBSD.

In April 2026 a Windows version was still something the team [might look at late in the year](https://github.com/ghostty-org/ghostty/discussions/12290). On October 10, Ghostty's creator Mitchell Hashimoto [closed a pull request](https://github.com/ghostty-org/ghostty/pull/14608) for building the core on Windows, writing that Windows support there is no longer a priority. The [main discussion](https://github.com/ghostty-org/ghostty/discussions/2563) about it, open since 2023, was locked the same day. The [1.4 release notes](https://ghostty.org/docs/install/release-notes/1-4-0) say the app has no Windows roadmap.

The part that does support Windows is libghostty-vt, a library that parses terminal output. The project wants other people to build Windows terminals on top of it.

## Unofficial versions

We haven't used either of these.

[Wintty](https://wintty.io/ghostty-for-windows/) is a Windows app around Ghostty's core. You can build it from source for free, or sponsor the project to get the installer.

[ghostty-release-kit](https://github.com/congzhangzh/ghostty-release-kit) publishes test builds. According to the notes for the December 5 build, it was tested under Wine and not on a Windows machine.

You can also run the Linux version in WSL, which can open Linux windows on your desktop. Ghostty 1.4 needs GTK 4.18, and Ubuntu 24.04 has an older one.

## Other terminals

[Windows Terminal](https://github.com/microsoft/terminal) is probably already on your computer. If you haven't tried it in a few years, it now has Sixel images and kitty's keyboard protocol.

[WezTerm](https://github.com/wezterm/wezterm) is the closest to Ghostty in features, and it also supports kitty's graphics. Get a nightly build, since the last stable release is from February 2024.

[Alacritty](https://github.com/alacritty/alacritty) is small and has no tabs or splits.

[Vanitty](/) is the one we make. It draws with Direct3D, has tabs, splits, ligatures and 29 themes, and [finds PowerShell, Git Bash and WSL](/blog/powershell-git-bash-wsl/) by itself. It doesn't have kitty's graphics or keyboard protocol, so if you used those in Ghostty, go with WezTerm.

```powershell
irm https://vanitty.dev/install.ps1 | iex
```
