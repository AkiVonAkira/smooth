# The task manager

`smooth.exe --tasks` opens a window that lists every process, draws the graphs of the last minute and switches what starts at sign-in.

- **A process of its own.** A crash in it cannot take the bar along, and nothing of it runs while it is closed. A second start brings the first to the front.
- **Who opens it.** `Tools::tasks` in `core/src/config.rs` decides for every button, menu and search. A program chosen under Settings, General, Programs goes first, then ours, unless `tools.smooth_tasks` is off. The "…" menu of the window has the one of Windows.
- **Ctrl+Shift+Esc** opens ours unless `keys.tasks` or `tools.smooth_tasks` is off or another program is chosen (`Config::takes_tasks_key`). Our key hook takes it only while the bar runs, so without the bar Windows' own one comes.
- **Rights.** When Smooth runs as administrator, Explorer starts the window without those rights. If that fails, Windows' own one opens.
- **Run as administrator.** A button in the head, in the note when something was refused, and in the menus of what is locked. Windows asks, then a second one starts with `after=<process> tab=… app=…` and waits for the first to end, so the tab and the pick stay (`Resume` in `window/control.rs`). After a No the first one stays as it was. With another user's password the new one has the settings of that user.
- **What the rights are for.** `use_all_rights` in `platform/src/taskmgr.rs` switches the debug privilege on, without which even an administrator cannot end what belongs to the accounts of Windows. Only this process does that, never the bar. `lsass.exe` and `winlogon.exe` are still never ended: Windows does not call them critical, but restarts or signs out without them. "Run new task" and "Show the file" still go through Explorer, without the rights.
- **The numbers.** CPU is the part of the whole processor, by time. Memory is the private working set. "Cached" is the standby list; Windows adds the few modified pages. I/O is everything a process reads and writes, files or not. A new process, or a pause of more than five seconds, begins at 0. `the_numbers_are_those_windows_has` in `platform/src/taskmgr.rs` prints ours beside the performance counters of Windows.
- **Order.** Rows keep their place while the pointer moves over the list or a menu is open.
- **Ending.** Only the very process that was in the list, never one Windows stops without, and never the desktop. An app with several processes is asked about first, and the question counts only those that may be ended. T3 Code's server and its agents are an entry of their own, so ending the app leaves them running.
- **Updates and removal** close the window first, because Windows keeps the file of whatever is running.
- **Pictures.** `smooth --render tasks out.png`, and `tasks-performance`, `tasks-startup`, `tasks-menu`, `tasks-ask`, `tasks-search`, `tasks-least`, `tasks-gpu`, `tasks-nothing`, `tasks-wait`, `tasks-locked`, `tasks-guarded`, `tasks-admin`, `tasks-tip`. All of it is made up.

Upstream has an open one, [#2144](https://github.com/fursonek/smooth/pull/2144), inside the bar's process and with a security scanner. None of its code is here. If upstream takes it, compare the two before a sync brings it in.
