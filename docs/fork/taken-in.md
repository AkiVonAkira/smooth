# What others have built

From the rows of [FORK.md](../../FORK.md) that name a pull request. Every change was read in full before it went in: which
addresses it asks, which files it reads, which programs it starts, which rights it wants. When upstream takes one of them,
theirs wins and the row goes.

| What | By | What differs from the original |
| --- | --- | --- |
| [Letters under Win+X](https://github.com/fursonek/smooth/pull/1948) | Suraj Shankhpal | Nothing |
| [Clicks on tray icons](https://github.com/fursonek/smooth/pull/1862) | souryy | Nothing |
| [Win key over windows of an administrator](https://github.com/fursonek/smooth/pull/1925) | Sai3Karthi | Nothing |
| [Full-screen windows nobody can see](https://github.com/fursonek/smooth/pull/1930) | Rene Guerrero Perez | Nothing |
| [Cover art in the pill](https://github.com/fursonek/smooth/pull/1766) | spoonkuh | Nothing |
| [Rolling digits](https://github.com/fursonek/smooth/pull/1909) | Querido-Fue | The large numbers of our memory and processor panels roll too |
| [Wallpaper Engine](https://github.com/fursonek/smooth/pull/1684) | 123gg456 | Nothing |
| [Darker strip behind the bar](https://github.com/123gg456atonix/smooth/pull/7) | 123gg456 | Only without "Background behind the bar", which has a look of its own |
| [Notification sound](https://github.com/123gg456atonix/smooth/pull/16) | 123gg456 | Quiet in "Do not disturb" and while the screen is shared |
| [Programs on the network](https://github.com/123gg456atonix/smooth/pull/14) | 123gg456 | Counted only while the panel is open. Speeds need an administrator; otherwise it says how many connections a program has. IPv6 is only counted, and what goes over UDP is missing |
| [Word by word lyrics](https://github.com/123gg456atonix/smooth/pull/46) | 123gg456, 3aks | Title, artist and length of the song go to `lrc.red` first, then to `lrclib.net`, and only with the words of songs switched on |
| [Music buttons and quick player](https://github.com/123gg456atonix/smooth/pull/28) | RuslanAdyghe | Without seeking by the wheel, and without a setting for the width of the words, which our pill keeps by itself |
| [Repair Windows](https://github.com/123gg456atonix/smooth/pull/41) | 123gg456 | A plain menu. Temporary files go only from the user's own folder and only after two days; links are left alone; what deletes or restarts something asks first |
| [Graphics card](https://github.com/123gg456atonix/smooth/pull/25) | RuslanAdyghe | In the panel that was there. The driver is asked only while the panel is open |
| [Notifications at the top](https://github.com/123gg456atonix/smooth/pull/26) | ChamathSadaru, RuslanAdyghe | One more place of upstream's card instead of a second kind of notification. The newest takes the place of the one before, where the original stacks three |
| [Steam](https://github.com/123gg456atonix/smooth/pull/24) | Aztek92, RuslanAdyghe | Reads the files of Steam on this computer and asks no server. English only |
| [Downloads in the pill](https://github.com/123gg456atonix/smooth/pull/21) | damian5602, 123gg456 | Asleep until something changes in the folder for downloads. The notes of a browser are read only while it has an unfinished file there. Private windows are left out where the browser says so. Without a panel |

Left out on purpose: mail, Hyper-V, a touch keyboard, "clean memory", other animations of panels, another order of the
settings, T3 Code as a chat, Liquid Glass, and the height of the bar.

## Trying Wallpaper Engine

Read its `config.json` to see what each screen shows. Do not start `wallpaper64.exe`, also not with `-control`, from an SSH session:
the copy on the desktop was gone afterwards. Restarting the service "Wallpaper Engine Service" brings it back without a window.
