# Smooth, Kayzel's fork

[Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) takes the place of the taskbar, the Start menu,
Alt+Tab and the quick settings of Windows 11. It is one native program in Rust, drawn by the compositor of Windows.

This fork is upstream's current version with more on top. It follows every release of upstream. Nearly everything you see is
fursonek's work, so read [their README](https://github.com/fursonek/smooth#readme) first: it says what Smooth is, what it costs and how it
gives your taskbar back.

![The bar with the Steam island, processor, memory, clock, a sign-in code and programs](../docs/fork/images/bar.png)

## What this fork adds

Everything in the pictures is made up: the names, the programs, the games and the numbers.

### Start finds more

<table>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/start-emoji.png" width="400" alt="Emoji. :fire, and Enter types it into the window you came from"><br><b>Emoji.</b> <code>:fire</code>, and Enter types it into the window you came from</td>
<td width="50%" valign="top"><img src="../docs/fork/images/start-units.png" width="400" alt="Units. 5 km in mi"><br><b>Units.</b> <code>5 km in mi</code></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/start-currency.png" width="400" alt="Currencies, with the daily rates of the European Central Bank"><br><b>Currencies</b>, with the daily rates of the European Central Bank</td>
<td width="50%" valign="top"><img src="../docs/fork/images/start-windows.png" width="400" alt="Open windows by title or app, on every screen and virtual desktop"><br><b>Open windows</b> by title or app, on every screen and virtual desktop</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/start-clips.png" width="400" alt="What you copied. clip and a word"><br><b>What you copied.</b> <code>clip</code> and a word</td>
<td width="50%" valign="top"><img src="../docs/fork/images/start-sources.png" width="400" alt="Steam games, Zed workspaces, Git projects, T3 Code threads and Obsidian notes in one list"><br><b>Steam games, Zed workspaces, Git projects, T3 Code threads</b> and Obsidian notes in one list</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/start-code.png" width="400" alt="An Obsidian note whose name you type in full comes first"><br><b>An Obsidian note</b> whose name you type in full comes first</td>
<td width="50%" valign="top"><img src="../docs/fork/images/start-confirm.png" width="400" alt="It asks first before it restarts, signs out or empties the bin"><br><b>It asks first</b> before it restarts, signs out or empties the bin</td>
</tr>
</table>

### The clipboard

<table>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/clips.png" width="400" alt="Ctrl+1 to Ctrl+9 paste the first nine"><br><b>Ctrl+1 to Ctrl+9</b> paste the first nine</td>
<td width="50%" valign="top"><img src="../docs/fork/images/shortcuts.png" width="400" alt="A second shortcut beside Win+V, and a switch that opens the list where you type"><br><b>A second shortcut</b> beside Win+V, and a switch that opens the list where you type</td>
</tr>
</table>

### Batteries

![Six rings on the bar, each with its percentage](../docs/fork/images/batteries.png)

Mice, keyboards and headsets behind a Logitech receiver, without G HUB, and game controllers. Up to six rings on the bar, green while they charge.
The Bluetooth panel lists them too, also while Bluetooth is off.

<img src="../docs/fork/images/bluetooth.png" width="300" alt="The Bluetooth panel with the batteries of other devices">

### Panels that say where it goes

<table>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/memory.png" width="260" alt="Memory by program, and what sits unused"><br><b>Memory</b> by program, and what sits unused</td>
<td width="33%" valign="top"><img src="../docs/fork/images/memory-open.png" width="260" alt="What a program is made of, one click further"><br><b>What a program is made of</b>, one click further</td>
<td width="33%" valign="top"><img src="../docs/fork/images/menu-program.png" width="260" alt="Close, restart or slow down. Ending one takes a long press"><br><b>Close, restart or slow down.</b> Ending one takes a long press</td>
</tr>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/cpu.png" width="260" alt="Processor: who works the hardest"><br><b>Processor</b>: who works the hardest</td>
<td width="33%" valign="top"><img src="../docs/fork/images/gpu.png" width="260" alt="Graphics card with clocks, power, fan and hot spot"><br><b>Graphics card</b> with clocks, power, fan and hot spot</td>
<td width="33%" valign="top"><img src="../docs/fork/images/network.png" width="260" alt="Network: who uses it"><br><b>Network</b>: who uses it</td>
</tr>
</table>

### A task manager

![Programs with what each one takes](../docs/fork/images/tasks.png)

It opens with Ctrl+Shift+Esc and is a process of its own: nothing of it runs while it is closed.

<table>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-search.png" width="400" alt="Search by name, number or path"><br><b>Search</b> by name, number or path</td>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-ask.png" width="400" alt="An app with several processes is asked about before it ends"><br><b>An app with several processes</b> is asked about before it ends</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-performance.png" width="400" alt="The last minute of processor, memory, disks and network"><br><b>The last minute</b> of processor, memory, disks and network</td>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-gpu.png" width="400" alt="And of each graphics card, with its sensors"><br><b>And of each graphics card</b>, with its sensors</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-startup.png" width="400" alt="What starts when you sign in, with a switch for each"><br><b>What starts when you sign in</b>, with a switch for each</td>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-locked.png" width="400" alt="One click to administrator, offered where the rights are missing"><br><b>One click to administrator</b>, offered where the rights are missing</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-guarded.png" width="400" alt="The same in the menu of a process only an administrator can end"><br><b>The same in the menu</b> of a process only an administrator can end</td>
<td width="50%" valign="top"><img src="../docs/fork/images/tasks-admin.png" width="400" alt="As administrator it goes on where it was, and the locks are gone"><br><b>As administrator</b> it goes on where it was, and the locks are gone</td>
</tr>
</table>

### Steam

![The games played last, and below them all games as covers](../docs/fork/images/steam.png)

It reads Steam's files on your computer and asks no server.

<table>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/steam-island.png" width="260" alt="The island on the bar"><br><b>The island</b> on the bar</td>
<td width="33%" valign="top"><img src="../docs/fork/images/steam-game.png" width="260" alt="The menu of a game"><br><b>The menu</b> of a game</td>
<td width="33%" valign="top"><img src="../docs/fork/images/steam-status.png" width="260" alt="Your status"><br><b>Your status</b></td>
</tr>
</table>

### Music

![The words of a song light up in the pill](../docs/fork/images/music-lyrics.png)

Words light up one by one as they are sung, in the pill and in the player.

<table>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/cover-thumbnail.png" width="260" alt="Cover as a small picture"><br><b>Cover</b> as a small picture</td>
<td width="33%" valign="top"><img src="../docs/fork/images/cover-fade.png" width="260" alt="fading into the pill"><br>fading into the pill</td>
<td width="33%" valign="top"><img src="../docs/fork/images/cover-blur.png" width="260" alt="or behind the words"><br>or behind the words</td>
</tr>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/music-keys.png" width="260" alt="Buttons beside the song"><br><b>Buttons</b> beside the song</td>
<td width="33%" valign="top"><img src="../docs/fork/images/lyrics.png" width="260" alt="The whole song in the player"><br><b>The whole song</b> in the player</td>
<td width="33%" valign="top"><img src="../docs/fork/images/quick-player.png" width="260" alt="A player in quick settings"><br><b>A player</b> in quick settings</td>
</tr>
</table>

### Notifications and downloads

<table>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/note.png" width="400" alt="Notifications at the top edge. The line below fills until they go"><br><b>Notifications at the top edge.</b> The line below fills until they go</td>
<td width="50%" valign="top"><img src="../docs/fork/images/note-square.png" width="400" alt="They follow &quot;Round corners&quot;"><br>They follow "Round corners"</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/loading.png" width="400" alt="Downloads of browsers and Steam in the pill"><br><b>Downloads</b> of browsers and Steam in the pill</td>
<td width="50%" valign="top"><img src="../docs/fork/images/notifications.png" width="400" alt="The sound of Windows, and where notifications show"><br><b>The sound</b> of Windows, and where notifications show</td>
</tr>
</table>

### AI limits

As T3 Code draws them, pooled over all accounts of a service. The cards can be put in another order.

<img src="../docs/fork/images/ai-limits.png" width="400" alt="The limits of three services, each pooled over its accounts">

### Looks

<table>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/corners-0.png" width="260" alt="Corners inside corners. What lies in a panel follows it at 0 %"><br><b>Corners inside corners.</b> What lies in a panel follows it at 0 %</td>
<td width="33%" valign="top"><img src="../docs/fork/images/corners-40.png" width="260" alt="at 40 %"><br>at 40 %</td>
<td width="33%" valign="top"><img src="../docs/fork/images/corners-100.png" width="260" alt="and at 100 % of &quot;Round corners&quot;"><br>and at 100 % of "Round corners"</td>
</tr>
</table>
<table>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/wallpaper.png" width="400" alt="Wallpaper Engine, and a map of your screens to choose the one that changes"><br><b>Wallpaper Engine</b>, and a map of your screens to choose the one that changes</td>
<td width="50%" valign="top"><img src="../docs/fork/images/windows-wide.png" width="400" alt="Previews of ultrawide windows without bands"><br><b>Previews of ultrawide windows</b> without bands</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="../docs/fork/images/digits.png" width="400" alt="Digits that roll when a number changes"><br><b>Digits that roll</b> when a number changes</td>
<td width="50%" valign="top"><img src="../docs/fork/images/strip.png" width="400" alt="A darker strip behind the bar while a window is maximised"><br><b>A darker strip</b> behind the bar while a window is maximised</td>
</tr>
</table>

### Small things

<table>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/one-screen.png" width="260" alt="Settings for one screen, such as the numbers beside the batteries"><br><b>Settings for one screen</b>, such as the numbers beside the batteries</td>
<td width="33%" valign="top"><img src="../docs/fork/images/vpn.png" width="260" alt="Tailscale and Proton VPN beside the VPNs of Windows"><br><b>Tailscale and Proton VPN</b> beside the VPNs of Windows</td>
<td width="33%" valign="top"><img src="../docs/fork/images/win-x.png" width="260" alt="Win+X opens this menu, and a letter chooses"><br><b>Win+X</b> opens this menu, and a letter chooses</td>
</tr>
<tr>
<td width="33%" valign="top"><img src="../docs/fork/images/repair.png" width="260" alt="Repair Windows, in the menu of the bar"><br><b>Repair Windows</b>, in the menu of the bar</td>
<td width="33%" valign="top"><img src="../docs/fork/images/keyboard.png" width="260" alt="Another keyboard language shows in the pill"><br><b>Another keyboard language</b> shows in the pill</td>
</tr>
</table>

These have nothing to look at:

- The bar is there a few seconds after you sign in, because a task starts it and not the slow queue of Windows.
- Alt+Tab goes back to programs such as Cheat Engine, whose visible window belongs to a hidden one.
- The Win key opens this Start also over the window of an administrator.
- Tray icons of programs that only have a hidden panel take clicks.
- With "Only its own" apps, each screen keeps its pins in an order of its own.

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
