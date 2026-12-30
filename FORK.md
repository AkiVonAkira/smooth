# Kayzel's changes to smooth

This is [fursonek/smooth](https://github.com/fursonek/smooth) with the changes below. `main` here carries them. The last upstream version in it is `0b93af734ee2cc3ff02f89d10e24eb874bd22107`.

This file is for whoever brings in upstream's updates. Keep it under 2,500 words. Longer notes go in `docs/fork/<topic>.md`, linked from their row.

## What must survive a sync

Each row names what fails when the change is lost: a test, or `picture: <name>` for looks. `none: <reason>` is allowed where neither can work.

| What a person sees | Where | Test |
| --- | --- | --- |
| The battery of a Logitech mouse, keyboard or headset at a receiver or on its cable, by name, without G HUB | `crates/core/src/peripherals/hidpp.rs`, `crates/platform/src/peripherals.rs`, one line each in both `lib.rs`, a feature of `windows` in `crates/platform/Cargo.toml` | `a_mouse_behind_its_receiver`, `older_devices` |
| The battery of a game controller, as "~65%" because XInput knows four steps. One that says it has a cable has no ring | `crates/core/src/peripherals/hidpp.rs`, `crates/platform/src/peripherals.rs` | `only_batteries_of_controllers_count`, `controllers_have_names` |
| A ring stays for half an hour while a mouse sleeps. One that sleeps at the start is asked every two seconds for a while, because it misses most questions | `Memory` and `Pace` in `crates/core/src/peripherals.rs` | `a_ring_stays_while_the_mouse_sleeps`, `who_sleeps_is_asked_again_soon_but_not_for_ever`, `a_sleeping_mouse_is_soon_reported` |
| Those batteries are read when the bar shows them, then every minute for as long as it does, and after something is plugged in, also with Bluetooth off | `start` in `crates/platform/src/peripherals.rs`; in `crates/shell/src/app.rs` a field, its start, `Msg::Peripherals` and the last line of `look_at_devices`; one line in `jobs.rs`, two in `state.rs` | `a_stream_of_other_reports_does_not_hold_us_up`, `started_hidden_it_reads_as_soon_as_it_is_shown`, `a_sleeping_mouse_is_asked_on_after_hiding`. The rest needs the devices: the probe example prints them with the argument batteries |
| Up to six rings on the bar instead of three | `rings` in `crates/core/src/peripherals.rs` | `more_than_three_rings_and_the_fullest_go_first`, `a_controller_that_windows_knows_has_one_ring` |
| The percentage beside each ring, with a switch in the settings (on at first), and green while it is charged | `crates/shell/src/views/bar/batteries.rs`, called once in `views/bar.rs` where upstream has its loop over `rings`; `device_percent` in `crates/core/src/config.rs` | `the_bar_has_a_ring_and_a_number_for_each`, `only_a_charging_battery_is_green`. On Windows, smooth.exe --render bar set=status.devices=true draws it |
| "Batteries of devices" in the Bluetooth panel, also while Bluetooth is off. The panel is as high as its rows, up to a limit | `section` and `panel` in `crates/shell/src/views/peripherals.rs`, a call to each in `views/quick.rs`, one line for `bluetooth-off` and `bluetooth-one` in `render.rs` | `the_panel_is_as_high_as_what_is_in_it`, `every_one_of_ours_has_a_row`. On Windows, smooth.exe --render bluetooth, bluetooth-one and bluetooth-off with set=status.devices=true draw it |
| The switch for the rings is there on a computer without Bluetooth | `crates/shell/src/views/settings/batteries.rs`, called once in `views/settings.rs` where upstream has its switch | `none: drawn only. Pictures need Windows and the sync runs on Proxima, so after a sync look at smooth.exe --render settings-islands on Windows` |
| It never updates itself to a release of upstream | `crates/shell/src/fork.rs`, three lines at the top of `look` in `crates/shell/src/update.rs` | `no_release_of_upstream_is_looked_for` |
| The preview of a window wider than 16:9 is as wide as the window asks for, at the usual height, so the picture has no bands. It stays on the screen, also with several beside each other, and keeps its width while it is dragged | `crates/shell/src/views/previews_wide.rs`, called in `size` and `app_windows` of `views/widgets.rs` and at the top of `refresh` in `app.rs`; `shapes` in `state.rs`; `wide` of `Cargo` in `overlay.rs` and `input.rs`; one line for `windows-wide` and `windows-mixed` in `render.rs`, which calls `staged` | `only_a_window_wider_than_usual_gets_a_wider_card`, `an_ultrawide_window_fills_its_place_and_neighbours_stay_apart`, `wide_cards_never_leave_the_screen`, `a_tick_of_the_clock_measures_nothing`, `a_size_of_nothing_counts_as_unknown`. On Windows, smooth.exe --render windows-wide draws it |

## Where upstream changed the same thing

| Upstream | Which wins, and why |
| --- | --- |
| `bluetooth::rings` picks three rings, of Bluetooth devices only | Ours, `peripherals::rings`. Theirs is still there and tested, but nothing calls it. When they change how it picks, look whether ours should too |
| The switch "Batteries of devices" only shows with Bluetooth, and its line below speaks of Bluetooth | Ours: always there, without that line |
| `docs/DESIGN.md` says batteries at a receiver are not shown | Left as it is, so that it does not clash |
| The version in `Cargo.toml` | Ours, see Release |

## Checks before every release

The commands are in fleet's `adopted.json`. Here: what each one catches, and failures that upstream has too.

## Release

The version has to be three plain numbers. `Version::parse` takes `0.7.1-kayzel.1` for no version at all, and then the program believes it is 0.0.0. So the last number is upstream's with two digits of ours behind it: `0.7.101` is our first build of 0.7.1, and `0.7.1012` would be the twelfth of 0.7.10. It is in `Cargo.toml` and `Cargo.lock`, and `smooth.exe --version` prints it.

How it is published, how to read it back, and how to take a bad one back: not set up yet.
