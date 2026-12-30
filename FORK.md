# Kayzel's changes to smooth

This is [fursonek/smooth](https://github.com/fursonek/smooth) with the changes below. `main` here carries them. The last upstream version in it is `0b93af734ee2cc3ff02f89d10e24eb874bd22107`.

This file is for whoever brings in upstream's updates. Keep it under 2,500 words. Longer notes go in `docs/fork/<topic>.md`, linked from their row.

## What must survive a sync

Each row names what fails when the change is lost: a test, or `picture: <name>` for looks. `none: <reason>` is allowed where neither can work.

| What a person sees | Where | Test |
| --- | --- | --- |
| Ctrl+1 through Ctrl+9 paste the matching item in the current clipboard results. | `clips.rs`, `views/clips.rs` | `quick_keys_paste_in_result_order`, picture: clips |
| Clipboard shortcuts can open near the caret, then the pointer, then the bar. | `config.rs`, `views/settings.rs`, `util.rs`, `input.rs`, `state.rs`, `app.rs`, `overlay.rs`, `render.rs` | `clips_follow_the_caret_without_leaving_the_screen`, picture: clips-caret |
| Settings, Keys accepts a second clipboard shortcut such as Ctrl+' alongside Win+V. | `config.rs`, `keys.rs`, `app.rs`, `state.rs`, `acts.rs`, `views/settings.rs` | `clips_chord_uses_virtual_keys`, picture: settings-keys |
| The VPN tile and panel show Tailscale and Proton VPN alongside Windows profiles. Click Tailscale to switch it or sign in. Click Proton VPN to open its app. | `crates/platform/src/vpn_apps.rs`, `vpn.rs`, `net.rs`, and `crates/shell/src/views/quick.rs` with `quick/vpn_apps.rs`, `state.rs` and `render.rs` | `tailscale_status`, `proton_requires_an_up_adapter_with_its_name`, `vpn_clicks_follow_the_provider`. On Windows, smooth.exe --render vpn draws the panel. |
| The battery of a Logitech mouse, keyboard or headset at a receiver or on its cable, by name, without G HUB | `crates/core/src/peripherals/hidpp.rs`, `crates/platform/src/peripherals.rs`, one line each in both `lib.rs`, a feature of `windows` in `crates/platform/Cargo.toml` | `a_mouse_behind_its_receiver`, `older_devices` |
| The battery of a game controller, as "~65%" because XInput knows four steps. One that says it has a cable has no ring | `crates/core/src/peripherals/hidpp.rs`, `crates/platform/src/peripherals.rs` | `only_batteries_of_controllers_count`, `controllers_have_names` |
| A ring stays for half an hour while a mouse sleeps. One that sleeps at the start is asked every two seconds for a while, because it misses most questions | `Memory` and `Pace` in `crates/core/src/peripherals.rs` | `a_ring_stays_while_the_mouse_sleeps`, `who_sleeps_is_asked_again_soon_but_not_for_ever`, `a_sleeping_mouse_is_soon_reported` |
| Those batteries are read when the bar shows them, then every minute for as long as it does, and after something is plugged in, also with Bluetooth off | `start` in `crates/platform/src/peripherals.rs`; in `crates/shell/src/app.rs` a field, its start, `Msg::Peripherals` and the last line of `look_at_devices`; one line in `jobs.rs`, two in `state.rs` | `a_stream_of_other_reports_does_not_hold_us_up`, `started_hidden_it_reads_as_soon_as_it_is_shown`, `a_sleeping_mouse_is_asked_on_after_hiding`. The rest needs the devices: the probe example prints them with the argument batteries |
| Up to six rings on the bar instead of three | `rings` in `crates/core/src/peripherals.rs` | `more_than_three_rings_and_the_fullest_go_first`, `a_controller_that_windows_knows_has_one_ring` |
| The percentage beside each ring, with a switch in the settings (on at first), and green while it is charged | `crates/shell/src/views/bar/batteries.rs`, called once in `views/bar.rs` where upstream has its loop over `rings`; `device_percent` in `crates/core/src/config.rs` | `the_bar_has_a_ring_and_a_number_for_each`, `only_a_charging_battery_is_green`. On Windows, smooth.exe --render bar set=status.devices=true draws it |
| "Batteries of devices" in the Bluetooth panel, also while Bluetooth is off. The panel is as high as its rows, up to a limit | `section` and `panel` in `crates/shell/src/views/peripherals.rs`, a call to each in `views/quick.rs`, one line for `bluetooth-off` and `bluetooth-one` in `render.rs` | `the_panel_is_as_high_as_what_is_in_it`, `every_one_of_ours_has_a_row`. On Windows, smooth.exe --render bluetooth, bluetooth-one and bluetooth-off with set=status.devices=true draw it |
| The switch for the rings is there on a computer without Bluetooth | `crates/shell/src/views/settings/batteries.rs`, called once in `views/settings.rs` where upstream has its switch | `none: drawn only. Pictures need Windows and the sync runs on Proxima, so after a sync look at smooth.exe --render settings-islands on Windows` |
| The panel of the AI limits as T3 Code draws its own: a card for each service, a bar for each limit in which every account has its part, what comes back next in thin lines, and a mark for an even pace. Sources of one's own are drawn the same way | `crates/shell/src/views/limits_pooled.rs`, called from `size`, `plans_height` and `body` in `views/widgets.rs`; the numbers in `crates/core/src/usage/pools.rs` | `the_panel_is_as_high_as_what_is_in_it`. On Windows, smooth.exe --render widget-ai t3 draws it |
| Its numbers are those of T3 Code: size of plans, pace, what comes back, who is usable | `pools` and `fill` in `crates/core/src/usage/pools.rs`; `crates/core/tests/t3` holds what T3 Code's own functions answer | `pools_and_pace_are_those_of_t3s_own_functions`, `what_was_used_stays_used_after_a_reset_as_in_t3s_own_functions`, `plans_of_all_sizes_and_missing_clocks_count_as_in_t3s_own_functions` |
| With the switch T3 Code on, all accounts it knows, also those behind a hub. It is asked with `t3 usage limits` every five minutes at most, while the island or the panel shows, and the question ends when nobody looks any more. The hubs are asked for the names of plans and for offers every ten minutes at most, each one once and without a key. Their addresses come from `usageLimitSources` in T3 Code's `userdata\settings.json`, of which only `kind`, `url` and `enabled` are read, never `managementKey` | `crates/shell/src/t3limits.rs`, `add_hubs` in `crates/core/src/usage/pools.rs`, three lines in `limits` in `crates/shell/src/jobs.rs` and a field of `Found`, one line in `demand` in `crates/shell/src/app.rs`, `talk_while` in `crates/platform/src/ask.rs` | `reads_the_answer_of_t3`, `nobody_looks_so_nothing_is_started`, `a_question_ends_when_nobody_looks_any_more_and_is_asked_again_later`, `a_program_nobody_waits_for_is_ended`, `an_answer_that_makes_no_sense_leaves_the_last_good_one`, `plans_are_asked_for_only_where_an_address_is_given`, `the_settings_of_t3_tell_the_hubs_but_no_key`, `hubs_from_the_settings_are_asked_once_and_never_hear_a_key`, `the_script_names_the_program`, `without_a_script_the_newest_version_counts`, `a_broken_or_missing_answer_gives_nothing` |
| An account that T3 Code and a source of one's own both know counts once, on the bar and in the panel with the newest reading, and no address of an account is shown or written down | `board`, `hear`, `hidden` and `anonymous` in `crates/core/src/usage/pools.rs` | `what_is_written_by_hand_joins_the_pools_of_t3_without_counting_twice`, `the_newest_reading_counts_for_the_panel_and_the_bar`, `addresses_are_never_shown` |
| "In the panel" on the page of the AI limits brings back upstream's cards | `crates/shell/src/views/settings/limits.rs`, called in `views/settings.rs` where upstream has "Accounts of one service together"; `ai.style` in `crates/core/src/config.rs`, whose choices are in `usage/pools.rs` | `limits_fit_the_last_warning_and_scroll_only_at_the_screen_edge` tests the cards |
| It never updates itself to a release of upstream | `crates/shell/src/fork.rs`, three lines at the top of `look` in `crates/shell/src/update.rs` | `no_release_of_upstream_is_looked_for` |
| The preview of a window wider than 16:9 is as wide as the window asks for, at the usual height, so the picture has no bands. It stays on the screen, also with several beside each other, and keeps its width while it is dragged | `crates/shell/src/views/previews_wide.rs`, called in `size` and `app_windows` of `views/widgets.rs` and at the top of `refresh` in `app.rs`; `shapes` in `state.rs`; `wide` of `Cargo` in `overlay.rs` and `input.rs`; one line for `windows-wide` and `windows-mixed` in `render.rs`, which calls `staged` | `only_a_window_wider_than_usual_gets_a_wider_card`, `an_ultrawide_window_fills_its_place_and_neighbours_stay_apart`, `wide_cards_never_leave_the_screen`, `a_tick_of_the_clock_measures_nothing`, `a_size_of_nothing_counts_as_unknown`. On Windows, smooth.exe --render windows-wide draws it |

## Where upstream changed the same thing

| Upstream | Which wins, and why |
| --- | --- |
| `bluetooth::rings` picks three rings, of Bluetooth devices only | Ours, `peripherals::rings`. Theirs is still there and tested, but nothing calls it. When they change how it picks, look whether ours should too |
| The switch "Batteries of devices" only shows with Bluetooth, and its line below speaks of Bluetooth | Ours: always there, without that line |
| `docs/DESIGN.md` says batteries at a receiver are not shown | Left as it is, so that it does not clash |
| The panel of the AI limits has a card for each account | Ours is the default, theirs is a setting. When theirs shows something new, look whether ours should too |
| New texts have to be in all languages | The few of our panel and its setting ("usable", "next in", "for", "No limit", "Weekly", "All accounts together", "A card for each account") stay English and do not go through `tr`, so that the language files do not clash |
| The version in `Cargo.toml` | Ours, see Release |

## Checks before every release

The commands are in fleet's `adopted.json`. Here: what each one catches, and failures that upstream has too.

## Release

The version has to be three plain numbers. `Version::parse` takes `0.7.1-kayzel.1` for no version at all, and then the program believes it is 0.0.0. So the last number is upstream's with two digits of ours behind it: `0.7.101` is our first build of 0.7.1, and `0.7.1012` would be the twelfth of 0.7.10. It is in `Cargo.toml` and `Cargo.lock`, and `smooth.exe --version` prints it.

How it is published, how to read it back, and how to take a bad one back: not set up yet.
