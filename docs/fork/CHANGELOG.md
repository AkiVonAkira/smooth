# Changes of this fork

What is under a version becomes the text of its release, and what the program shows before it updates. What is new of
upstream comes from `CHANGELOG.md` by itself.

## 0.7.203

### Added

- The task manager has a button "Run as administrator". It also shows where something was refused because the rights
  are missing. The window comes back on the same page, with the same program picked.
- As administrator the task manager can end services and other processes of Windows' own accounts.
- Buttons in the task manager that only have a picture say what they do when the pointer rests on them.

### Changed

- The games you played last are at the top of the Steam panel.

### Fixed

- "End task" on an app no longer ends programs whose windows are only on another virtual desktop, where Windows is set
  to leave those off the taskbar. A program with windows on both desktops is still ended as a whole.

## 0.7.202

### Fixed

- A notification at the top follows "Round corners", and so does its shadow. It was always fully round, with the corners
  of a squarer shadow sticking out behind it.

### Changed

- A line along the bottom of that notification fills until it goes. It takes the place of the ring around the icon.

## 0.7.201

### Fixed

- Alt+Tab goes back to programs such as Cheat Engine, whose visible window belongs to a hidden one. They
  counted as never used, so that Alt+Tab went to whatever was open before them. The visible window gets the
  keyboard, too.

## 0.7.110

### Added

- A task manager in the look of Smooth: programs with the processes that belong to them, a search, graphs
  of the last minute, and a switch for everything that starts when you sign in. The buttons for the Task
  Manager open it. Settings, General has a switch back to the one of Windows.
- Ctrl+Shift+Esc opens it, too. A switch under Settings, Keys gives the shortcut back to Windows. While
  Smooth is not running, the task manager of Windows comes as before.

## 0.7.109

### Added

- With several screens the wallpaper panel shows them as they stand on the desk, each with its
  wallpaper. The marked one changes. Click another to change that one instead.

### Fixed

- Wallpaper Engine is told its own number of the screen, so the right one changes.
- The bar and its glass took the wallpaper of the first screen for every screen while Wallpaper
  Engine numbers its screens.
- The list of wallpapers keeps its order while the panel is open.

## 0.7.108

### Added

- An island for Steam: the games as covers, the last played ones, downloads and the own status.
- Notifications can come as a pill at the top edge, with a ring that runs empty.
- Downloads of browsers and Steam in the pill, with a switch under Alerts.
- The words of a song light up one by one. The cover in the pill has three styles, and there can be
  buttons beside the song. Quick settings can have a player.
- "Repair Windows" in the menu of the bar: Explorer, graphics driver, temporary files, icons, network.
- Clocks, power, fan and hot spot in the panel of the graphics card.
- The programs that use the network, in its panel.
- Wallpapers of Wallpaper Engine in the wallpaper panel.
- Digits that roll when a number changes, a darker strip behind the bar while a window is
  maximised, and the notification sound of Windows. All three are off at first.

### Fixed

- The Win key opens Start over windows of an administrator.
- Letters choose an entry under Win+X, clicks on some tray icons arrive, and a full-screen window
  nobody can see no longer hides the bar.

## 0.7.107

### Added

- The panel of the memory says where it goes: programs, Windows, file cache and free, in one bar.
- The panel of the processor says the same, below its curve.
- A click on a program shows what it is made of: tabs, windows, graphics, helpers. For T3 Code
  the app, the server and each agent.
- "Not used for a while" lists programs that were not in front for an hour, with a way to close
  them all. "Busy in the background" lists those that keep the processor busy meanwhile.
- "Give back" empties the file cache when it is large. Windows asks for an administrator.
- Close a program right from its row. Its menu can close, restart and slow it down.

### Changed

- Programs go by the names people know, and what runs in a hidden console by its own.
- A program is ended by holding "Hold to end task", not after a question.

## 0.7.106

### Changed

- The bar is there a few seconds after signing in. Windows starts programs one after another, and
  with many of them the bar came minutes later. Now a task of its own starts it. The switch in the
  settings works as before.

## 0.7.105

### Changed

- The bars of the AI limits show what comes back next in the dots of T3 Code, which thin out
  toward the end, not in slanted lines.

## 0.7.104

### Changed

- The recent apps stand twice as far from the pinned and open ones, with a taller line between them.

## 0.7.103

### New

- Smooth finds new versions of this fork by itself and offers them in the pill. One click fetches, checks and starts them, and the
  version before comes back when the new one does not start.
- Each screen can have its own battery numbers and recent apps, and its own pins.
- Start finds T3 Code threads, Zed projects, Obsidian notes and Steam games. It converts units and currencies, switches to open
  windows, runs system commands after asking, types emoji and searches the clipboard.
- The clipboard opens with a shortcut of your own, near the text cursor, and Ctrl+1 to 9 paste the first nine. Ditto's text and
  pictures can be brought in.
- AI limits cards can be dragged into another order, and keep the last answer of T3 Code across a restart.

### Changed

- What lights up under the pointer follows the corners of what it is in, at any value of "Round corners".
- The keyboard language shows in the pill as one of the "Small changes", also when the bar does not show it.
- A Bluetooth keyboard, mouse, headset or gamepad gets its own sign on its battery ring.
