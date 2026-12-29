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

## Where upstream changed the same thing

| Upstream | Which wins, and why |
| --- | --- |

## Checks before every release

The commands are in fleet's `adopted.json`. Here: what each one catches, and failures that upstream has too.

## Release


How it is published, how to read it back, and how to take a bad one back: not set up yet.
