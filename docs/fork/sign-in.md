# How the bar starts with Windows

Upstream writes itself into the registry key `Run`. Windows starts the programs there one after another and waits in between. With fifteen of them the bar came 122 seconds after Explorer. A task that starts at sign-in has no queue: another program with one was up after 4.

- **The switch** in the settings makes or removes the task. A normal user may do that for their own sign-in.
- **An entry in `Run`** becomes the task at the next start, and goes away. With both, the second start would open the settings. One that was switched off in the Task Manager stays off.
- **Where Windows allows no task** the entry in `Run` stays: being late is better than not being there.
- **Priority 4.** Without one a task gets 7, which is slower than other programs, also at reading from the disk.
- **Out of the job.** What a task starts is in a job for good, and so is every program opened from the bar. Some cannot update themselves then. So the first process has Explorer be the parent of a second one, and leaves. When Explorer is in a job too, or has no desktop after five seconds, the first one goes on.

The rules are in `crates/core/src/signin.rs`, Windows in `crates/platform/src/signin.rs`. They are called from `autostart`, `mend_autostart`, `set_autostart`, `install` and `uninstall` in `crates/shell/src/install.rs` and from the first lines of `run` in `crates/shell/src/main.rs`. `crates/platform/Cargo.toml` asks for one more feature of `windows`.
