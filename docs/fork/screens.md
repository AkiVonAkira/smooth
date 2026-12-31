# What one screen has of its own

From the rows of `config/screens.rs` in [FORK.md](../../FORK.md). All of it has to survive a sync.

## The language of the keyboard

Another keyboard language shows in the pill as one of the "Small changes", also with the language never on the bar. With the language on the bar it shows without "Small changes" too, as upstream does. `status.keyboard_pill = false` turns it off everywhere.

Where: `tells_keyboard` and `watches_keyboard` in `crates/core/src/config/screens.rs`, asked by `look_at_keyboard` and `changed` in `crates/shell/src/app.rs` and by `render.rs`; `typed_with` in `crates/shell/src/state/screens.rs`, which `app.rs` calls; a filter where `views/bar.rs` draws the language; the condition of "Name it in the pill" in `views/settings.rs`, and `small_changes` in `views/settings/screens.rs` for the line below the switch.

## Numbers of one screen

One screen can have its own numbers beside device batteries, battery percentage and count of recent apps: `device_percent`, `battery_percent` and `recent` in `[bar.screens.<screen>]`. Settings, Islands, with a screen chosen at the top.

Where: three fields of `OnScreen` and one line of `repair` in `crates/core/src/config.rs`, `config/screens.rs`; `crates/shell/src/state/screens.rs`, whose `apps_on` calls upstream's under the name `apps_beside_recent`; `recent_most` and `bar.screens` in `app.rs`; `RecentOn` in `state.rs` and `input.rs`; `ctx.monitor` in `views/bar.rs` and `bar/batteries.rs`; `views/settings/screens.rs`. On Windows, smooth.exe --render settings-islands-screen set=status.devices=true draws the settings.
