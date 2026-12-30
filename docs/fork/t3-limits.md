# How the accounts of T3 Code are asked for

From the row of `t3limits.rs` in [FORK.md](../../FORK.md). All of it has to survive a sync.

- It is asked with `t3 usage limits` every five minutes at most, or a minute after it did not answer, while the island or the panel shows, and the question ends when nobody looks any more.
- The last good answer is kept in `t3-limits.json`, so that it shows after a start until there is a new one; it goes when the switch goes off.
- In it are only the fields that `kept.rs` names: percentages, clocks, plans, initials and labels.
- Addresses, links and keys are taken out of every text, here and on the screen, and notices are not kept.
- The page of the settings says why there was no answer.
- The hubs are asked for the names of plans, for offers and for the resets that T3 Code does not know of, every ten minutes at most, each one once and without a key; without an answer to one of the two the other still counts.
- Their addresses come from `usageLimitSources` in T3 Code's `userdata\settings.json`, of which only `kind`, `url` and `enabled` are read, never `managementKey`
