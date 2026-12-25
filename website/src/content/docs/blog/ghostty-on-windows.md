---
title: Is there a Ghostty for Windows?
description: "Ghostty has no Windows app and isn't planning one. Where that stands in December 2026, the unofficial builds, and other terminals to use on Windows."
head:
    - tag: title
      content: "Ghostty on Windows in 2026: status and alternatives"
---

No. As of December 2026, [Ghostty](https://ghostty.org) runs on macOS, Linux and FreeBSD, and its makers aren't working on a Windows app.

## What the project says

People have asked since 2023, and for a while the answer was "later". In October 2026 it changed:

- On October 10, Ghostty's creator Mitchell Hashimoto [closed a pull request](https://github.com/ghostty-org/ghostty/pull/14608) that tested its core on Windows. He wrote that Windows support for the main app is no longer a priority.
- The same day, the [long-running discussion](https://github.com/ghostty-org/ghostty/discussions/2563) about a Windows version was closed and locked.
- The [notes for Ghostty 1.4](https://ghostty.org/docs/install/release-notes/1-4-0), from October 27, say there's no roadmap for the app on Windows.

What does work on Windows is **libghostty-vt**, the library that reads what programs print. The project tests it there, and suggests that others build Windows terminals with it.

## Unofficial builds

Others are doing that. Neither of these comes from the Ghostty project, and we haven't tried them:

- **[Wintty](https://wintty.io/ghostty-for-windows/)** puts a Windows interface around Ghostty's core. The source is free to build. The ready-made installer is for people who sponsor the project.
- **[ghostty-release-kit](https://github.com/congzhangzh/ghostty-release-kit)** publishes early test builds. The notes for its December 5 build say it was tested under Wine, not on real Windows.

## What to use instead

It depends on what drew you to Ghostty.

- **It's fast and simple:** [Alacritty](https://github.com/alacritty/alacritty) runs on Windows. It has no tabs or splits.
- **It works well without setup:** [Windows Terminal](https://github.com/microsoft/terminal) comes with Windows 11 and is updated often.
- **You can shape it in a config file:** [WezTerm](https://github.com/wezterm/wezterm) goes further than most. Use a nightly build, as the last stable one is from February 2024.
- **It's native, looks good and is the same on your other computers:** that's what we're going for with [Vanitty](/). It runs on Windows, macOS and Linux, draws on the GPU, and has tabs, splits, ligatures and 29 themes.

On Windows, Vanitty finds PowerShell, Git Bash and your WSL systems by itself. Here's [how that works](/blog/powershell-git-bash-wsl/).

Two things Ghostty has that Vanitty doesn't are kitty's graphics protocol and its keyboard protocol. If your tools need those, look at WezTerm first.

## Or run it in WSL

WSL can show Linux apps on Windows, so Ghostty's Linux version is an option too. You'd be running a Linux window next to your Windows ones, and it needs a recent system: Ghostty 1.4 requires GTK 4.18, which is newer than what Ubuntu 24.04 has.

## Try Vanitty

```powershell
irm https://vanitty.dev/install.ps1 | iex
```

There are also `.exe` and `.msi` downloads. See [Install](/docs/install/).
