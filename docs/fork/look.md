# Corners and previews

From the rows of `nest.rs` and `previews_wide.rs` in [FORK.md](../../FORK.md). All of it has to survive a sync.

## Corners

What lights up under the pointer, is pressed, chosen or has the keyboard follows the corners of what it is in, at any value of "Round corners": the outer radius minus the gap, and from a gap of 12 on (8 for a control on a card) its own corners, scaled by that setting. Cards, tiles, fields, buttons and sliders are scaled too. The first and the last thing on an island are as far from its end as from its edges.

Where: `crates/shell/src/views/nest.rs`; `shape`, `plate`, `spot` and `segments` in `crates/shell/src/ui.rs` ask it for every radius; the glass is told at the top of `draw` in `views/mod.rs`, lists get it through `beside` in `surface.rs`; `END` and `SIDE` in `views/bar.rs`; `squeeze` and `go` in `crates/compose/src/parts.rs`; the radius of each live picture in `crates/compose/src/thumbs.rs`; `render/hover.rs`. On Windows, smooth.exe --render bar set=look.corners=50 hover=all draws it.

## Previews of very wide windows

The preview of a window wider than 16:9 is as wide as the window asks for, at the usual height, so the picture has no bands. It stays on the screen, also with several beside each other, and keeps its width while it is dragged.

Where: `crates/shell/src/views/previews_wide.rs`, called in `size` and `app_windows` of `views/widgets.rs` and at the top of `refresh` in `app.rs`; `shapes` in `state.rs`; `wide` of `Cargo` in `overlay.rs` and `input.rs`; one line for `windows-wide` and `windows-mixed` in `render.rs`, which calls `staged`. On Windows, smooth.exe --render windows-wide draws it.
