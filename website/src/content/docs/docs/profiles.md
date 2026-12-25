---
title: Profiles
description: "Set up a Vanitty profile for each shell or server, with its own command, folder, colors and icon."
---

A profile is a shell, or any other program, with its own settings. Open one from the arrow next to the new tab button, or from the menu.

![The Profiles page, with Bash, Fish, Zsh and two servers](../../../assets/shots/profiles.png)

## What's in the list

- **All profiles** holds the settings that every profile shares. A profile uses them unless it has its own.
- **System shell** is the profile you start with. It runs your system's own shell.
- On Windows, the shells Vanitty finds are there too: PowerShell, PowerShell 7, Command Prompt, Git Bash and each WSL system. Click one to change it.

The profile marked **Default** is the one that new windows, tabs and splits use. Pick another under **Default profile** at the top of the page.

## Add your own

1. Open the settings and go to **Profiles**.
2. Click **New profile** and give it a name.
3. Set **Shell** to the program to run and **Arguments** to what it's started with. For a server, that's `ssh` and its address.

If the program fails to start or `ssh` can't connect, the tab stays open with the error until you press a key.

Click the icon to pick another one. Until you do, Vanitty picks it from the name and shell.

## Give a profile its own look

Pick the profile under **Scope** at the top of a settings page, such as Appearance. What you change now is only for that profile. That's handy for making a production server red.
