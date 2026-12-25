---
title: PowerShell, Git Bash and WSL in one window
description: "Use PowerShell, Command Prompt, Git Bash and every WSL system as tabs and splits in one Windows terminal. Vanitty finds them for you."
head:
    - tag: title
      content: "One Windows terminal for PowerShell, Git Bash and WSL"
---

In Vanitty, click the arrow next to the new tab button. It lists PowerShell, PowerShell 7, Command Prompt, Git Bash and each of your WSL systems, whichever of those you have installed. It looks for them when it starts, so restart it after adding a WSL system.

![The Profiles page of the settings, with a list of shells and servers](../../../assets/shots/profiles.png)

To change what opens by default, press <kbd>Ctrl+,</kbd> and set **Default profile** on the Profiles page. <kbd>Ctrl+Shift+D</kbd> and <kbd>Ctrl+Shift+E</kbd> split the window right and down.

If you keep typing `ls -la` into Command Prompt, give each shell its own theme: pick the shell under **Scope** on the Appearance page, then choose one.

## Extra profiles

You can add any command as a profile. For a root shell in Ubuntu, set **Shell** to `wsl.exe` and add `--distribution`, `Ubuntu`, `--user` and `root` as separate arguments. The names of your systems are in the output of:

```powershell
wsl --list --verbose
```

Microsoft has a [list of the other options](https://learn.microsoft.com/en-us/windows/wsl/basic-commands).

Two more that are good to know: `explorer.exe .` in WSL opens the current Linux folder in File Explorer, and `wsl` in front of a command in PowerShell runs it in Linux, as in `wsl ls -la`.

## Compared to Windows Terminal

Windows Terminal also finds PowerShell and WSL. If Git Bash isn't in its menu, you [add it to the settings file](https://learn.microsoft.com/en-us/windows/terminal/dynamic-profiles).

If you only use Windows and that works for you, there's little reason to switch. We'd suggest Vanitty if you also work on a Mac or Linux and want one terminal for all of them, or if you want [tabs, splits and their text](/blog/restore-terminal-tabs/) back after a reboot.

A limitation on Windows: new tabs open in the profile's folder. On macOS and Linux they open in the folder you're in.

```powershell
irm https://vanitty.dev/install.ps1 | iex
```

This installs for your user only and doesn't ask for admin rights.
