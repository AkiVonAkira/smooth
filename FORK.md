# Kayzel's changes to smooth

This is [fursonek/smooth](https://github.com/fursonek/smooth) with the changes below. `main` here carries them. The last upstream version in it is `0b93af734ee2cc3ff02f89d10e24eb874bd22107`.

This file is for whoever brings in upstream's updates. Keep it under 2,500 words. Longer notes go in `docs/fork/<topic>.md`, linked from their row.

## What must survive a sync

Each row names what fails when the change is lost: a test, or `picture: <name>` for looks. `none: <reason>` is allowed where neither can work.

| What a person sees | Where | Test |
| --- | --- | --- |
| The battery of a Logitech mouse, keyboard or headset at a receiver or on its cable, by name, without G HUB | `crates/core/src/peripherals/hidpp.rs`, `crates/platform/src/peripherals.rs`, one line each in both `lib.rs`, a feature of `windows` in `crates/platform/Cargo.toml` | `a_mouse_behind_its_receiver`, `older_devices` |
| The battery of a game controller, as "~65%" because XInput knows four steps. One that says it has a cable has no ring | The same two files | `only_batteries_of_controllers_count`, `controllers_have_names` |
| A ring stays for half an hour while a mouse sleeps | `Memory` in `crates/core/src/peripherals.rs` | `a_ring_stays_while_the_mouse_sleeps` |
| Those batteries are read every minute while the bar shows them, and after something is plugged in, also with Bluetooth off | `start` in `crates/platform/src/peripherals.rs`; in `crates/shell/src/app.rs` a field, its start, `Msg::Peripherals` and the last line of `look_at_devices`; one line in `jobs.rs`, two in `state.rs` | none: needs the devices. `cargo run -p smooth-platform --example probe -- batteries` prints them |
| Up to six rings on the bar instead of three | `rings` in `crates/core/src/peripherals.rs`, called in `crates/shell/src/views/bar.rs` | `more_than_three_rings_and_the_fullest_go_first`, `a_controller_that_windows_knows_has_one_ring` |
| The percentage beside each ring, with a switch in the settings (on at first), and green while it is charged | `crates/shell/src/views/peripherals.rs`, the loop over `rings` in `views/bar.rs`, `device_percent` in `crates/core/src/config.rs` | `the_bar_has_a_ring_and_a_number_for_each`, `only_a_charging_battery_is_green`, picture: `bar` with `set=status.devices=true` |
| "Batteries of devices" in the Bluetooth panel, also while Bluetooth is off | `section` and `height` in `crates/shell/src/views/peripherals.rs`, two lines in `views/quick.rs` | `the_panel_grows_with_them`, picture: `bluetooth` and `bluetooth-off` with `set=status.devices=true` |
| The switch for the rings is there on a computer without Bluetooth | `crates/shell/src/views/settings.rs` | picture: `settings-islands` |
| It never updates itself to a release of upstream | `crates/shell/src/fork.rs`, three lines at the top of `look` in `crates/shell/src/update.rs` | `no_release_of_upstream_is_looked_for` |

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
