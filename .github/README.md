# Smooth, Kayzel's fork

[Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) takes the place of the taskbar, the Start menu,
Alt+Tab and the quick settings of Windows 11. It is one native program in Rust, drawn by the compositor of Windows.

This fork is upstream's current version with more on top. It follows every release of upstream. Nearly everything you see is
fursonek's work, so read [their README](https://github.com/fursonek/smooth#readme) first: it says what Smooth is, what it costs and how it
gives your taskbar back.

![The bar with the Steam island, processor, memory, clock, a sign-in code and programs](../docs/fork/images/bar.png)

## What this fork adds

**Start finds more.** Emoji (`:fire`), units and currencies (`20 usd in eur`), open windows by title, the clipboard history (`clip `),
Obsidian notes, Zed workspaces, Git projects, Steam games and T3 Code threads. What can lose your work asks before it does it.

![Start converting units](../docs/fork/images/start.png)

**Batteries.** Mice, keyboards and headsets behind a Logitech receiver, without G HUB, and game controllers. Up to six rings on the bar, with
the percentage beside each.

**Panels that say where it goes.** Memory, processor and graphics card name the programs behind the number, what each one is made of, and what sits
unused. Hold a row to end it. The graphics card also shows clocks, power and fan, and the network panel names the programs that use it.

![The panel of the memory](../docs/fork/images/memory.png)

**A task manager.** Programs with the processes that belong to them, a search by name, number or path, graphs of the last minute, and a switch for
everything that starts at sign-in. It is a process of its own: nothing of it runs while it is closed.

![The task manager](../docs/fork/images/tasks.png)

**An island for Steam.** Your games as covers, the ones played last, downloads and your own status. It reads Steam's files on your computer and asks no server.

![The Steam panel](../docs/fork/images/steam.png)

**Music and notifications.** Words that light up as they are sung, three styles for the cover, buttons beside the song, a player in quick settings, downloads in
the pill, and notifications as a pill at the top edge.

![A notification at the top edge](../docs/fork/images/note.png)

**AI limits as T3 Code draws them,** pooled over all accounts of a service.

**Many small things.** Settings of its own for each screen, previews as wide as an ultrawide window, highlights that follow the corners of
their panel, Tailscale and Proton VPN, Wallpaper Engine, digits that roll, "Repair Windows" in the menu of the bar, and a start a few seconds after
signing in.

The full list, with the test that guards each part, is in [FORK.md](../FORK.md). What is new is in the
[changelog](../docs/fork/CHANGELOG.md).

## How it differs

- What is only here is in English. Everything from upstream keeps its languages.
- Most additions to the bar and the pill are off until you switch them on.
- The version is upstream's with two digits behind it: `0.7.108` is a build of upstream's 0.7.1.

## Getting it

There is no download here. The builds go to my own computers only. For a finished program, take
[upstream's release](https://github.com/fursonek/smooth/releases/latest). To build this fork, get [Rust](https://rustup.rs) and either the
Visual Studio C++ build tools or MinGW-w64, on Windows 11:

```
git clone https://github.com/AkiVonAkira/smooth
cd smooth
cargo build --release
target\release\smooth.exe --try
```

`--try` starts it beside the normal taskbar and changes nothing. `--install` copies it to your programs, `--uninstall` removes it.

**Updates.** A copy you built does not update itself: it looks for new versions at my release server, which answers only with a key. You can
switch the look off under *Settings → About*. To update, run `git pull` and build again.

**Going back.** `smooth.exe --uninstall` returns the taskbar of Windows. To change to upstream's Smooth, uninstall this one and install theirs. Both keep
their settings in `%LOCALAPPDATA%\Smooth`. Keep a copy of the folder first.

## Privacy

[What upstream says](https://github.com/fursonek/smooth#privacy) holds here too: no telemetry and no account. The differences:

| | |
|---|---|
| New versions | nothing about you, to `releases.kayzel.com` instead of GitHub |
| Lyrics, if you switch them on | title, artist and length of each song, to `lrc.red` first, then [LRCLIB](https://lrclib.net) |
| Currencies in Start | nothing about you, to the [European Central Bank](https://www.ecb.europa.eu) once a day |
| Downloads in the pill, if you switch them on | nothing leaves the computer. While a browser has an unfinished file, its own notes about downloads are read |
| Steam, Obsidian, Zed, Git projects | nothing leaves the computer. Their lists are read, never changed |
| AI limits with T3 Code | the hubs that T3 Code itself is set up with are asked for names of plans |

## Thanks

To fursonek and everyone who builds Smooth. Parts of this fork are the work of others, and the commits carry their names:
[123gg456](https://github.com/123gg456atonix/smooth), RuslanAdyghe, Aztek92, 3aks, damian5602, ChamathSadaru, Querido-Fue, spoonkuh, Suraj Shankhpal,
Sai3Karthi, souryy and Rene Guerrero Perez. [What came from whom](../docs/fork/taken-in.md).

## Licence

[GNU GPL, version 3](../LICENSE), as upstream. `motion`, `shapes` and `compose` are under MIT or Apache 2.0. Not affiliated with Microsoft, Valve or any
program named here.
