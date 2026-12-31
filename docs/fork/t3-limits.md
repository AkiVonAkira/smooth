# How the accounts of T3 Code are asked for

From the row of `t3limits.rs` in [FORK.md](../../FORK.md). All of it has to survive a sync.

- It is asked with `t3 usage limits` every five minutes at most, or a minute after it did not answer, while the island or the panel shows, and the question ends when nobody looks any more.
- The last good answer is kept in `t3-limits.json`, so that it shows after a start until there is a new one; it goes when the switch goes off.
- In it are only the fields that `kept.rs` names: percentages, clocks, plans, initials and labels.
- Addresses, links and keys are taken out of every text, here and on the screen, and notices are not kept.
- The page of the settings says why there was no answer.
- The hubs are asked for the names of plans, for offers and for the resets that T3 Code does not know of, every ten minutes at most, each one once and without a key; without an answer to one of the two the other still counts.
- Their addresses come from `usageLimitSources` in T3 Code's `userdata\settings.json`, of which only `kind`, `url` and `enabled` are read, never `managementKey`

## An account that two sources know

An account that T3 Code and a source of one's own both know counts once, on the bar and in the panel. Its numbers are those of T3 Code unless another reading is newer; one from a page of one's own has to be 15 minutes newer. Such an account belongs to the service its name begins with, and to the account of T3 Code with the same name in the settings or with a clock in common and none that differs. Any other one is an account of its own and stays. No address of an account is shown or written down.

Where: `board`, `hear`, `hidden` and `scrub` in `crates/core/src/usage/pools.rs`. On Windows, smooth.exe --render widget-ai with own, or with t3 own, draws it.

## The order of the cards

The cards of the services can be put in another order: dragged by the head, with "Move up" and "Move down" in the menu of the head, or with Ctrl and an arrow. `ai.order` holds the services as T3 Code calls them; one that is not there keeps its place, and one that is new comes last.

Where: `take`, `drag`, `drop` and `moved` in `crates/shell/src/views/limits_pooled.rs`, `in_order` in `usage/pools.rs`; `take_card`, `drag_card`, `drop_card`, `move_card` and `Grab::Card` in `crates/shell/src/input.rs`, `limits_drag` and `Menu::LimitsCard` in `state.rs`, one line each in `app.rs` and `views/menu.rs`. On Windows, smooth.exe --render widget-ai t3 held=codex,-120 draws it.
