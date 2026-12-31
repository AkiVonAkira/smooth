# The panels of memory, processor and graphics card

Upstream lists six programs with a number each. Here the panels also say where all of it goes and what each program is made of, and a program can be closed, restarted, slowed down or ended from its row.

## What it does

- **The bar in the card.** Memory: programs, Windows, file cache, free. Processor: programs, Windows, free. The parts always add up to the whole. What the parts are is decided by `memory` and `load`; where a reading does not fit, "Windows" gives way first and never goes below zero.
- **Real names.** A console host, `cmd`, `powershell` and the like are nobody's program, so the last program on the way to them has the row. Everything below `t3.exe` counts to the row of T3 Code while its window is there. `System`, `Registry`, `Memory Compression` and `Secure System` are Windows and not in the list.
- **An open row** shows the parts of a program, six at most.
- **Not used for a while** (memory): the window was not in front for an hour. **Busy in the background** (processor): 3 % on average since the panel opened, at least five seconds. Three rows each. Not there: what is in front, plays something, runs as administrator or is not ours to end; for the memory also terminals and what works right now.
- **Slow down** gives a program the lowest priority and the efficiency mode of Windows. The bar remembers what each process had and puts it back, also when it quits.
- **Give back** starts this program once more with `--give-back` as administrator, which empties the file cache and ends. No task, no service, no setting stays.

## What must stay

- **T3's server is never ended, closed or slowed down.** `top` puts `t3.exe` and all below it into `Process.server` and never into `Process.all`, and every act goes over `all`. `may_end` refuses `t3.exe` itself.
- **Of a command line only one word is taken.** There may be keys in it. `kind` in `platform` reads it only for processes of the user and only while a row is open, wipes it, and hands on a `Kind`.
- **Closing is asking.** The x, "Close all" and "Restart" send the windows what their own x would send. Only "Hold to end task" ends anything, after 0.8 seconds.
- **Rows keep their places** while somebody points at one or has one open.
- **Nothing looks while no panel is open**, but for the time a window was last in front, noted when Windows tells of another one.
- **The x of a row is always in the list of places**, or the numbers of the places below it would change under the pointer. It is only painted on the row somebody is at. A finger does not see it, so there it opens the row.

## Where it is

- `crates/core/src/programs.rs`: all that is decided, with its tests in `programs/tests.rs`.
- `crates/platform/src/programs.rs`: what is asked of Windows.
- `crates/compose/src/hold.rs`: the line that fills up.
- `crates/shell/src/programs.rs`: what is known and what a click does. `crates/shell/src/views/programs.rs`: the pictures. `crates/shell/src/render/programs.rs`: made-up programs for `--render`.

Upstream's files call them in a few lines:

| File | What |
| --- | --- |
| `core/src/stats.rs` | `owner` skips hosts, `top` uses `Family`, more fields in `Process`, `may_end` refuses T3's server |
| `platform/src/stats.rs` | `Sampler::list` beside `top`, both on `samples`; more in `Ask` and `Stats` |
| `shell/src/app.rs` | `listed_by`, `Tick::Held`, `Msg::Program`, `front` and `windows` where Windows tells of them, `closed` in `demand`, `leave` at the end |
| `shell/src/input.rs` | `holds_key`, `let_key_go`, `holds_still`, `hold` in `feel`, `over_program`, `tapped`, `spend_finger` |
| `shell/src/views/widgets.rs` | the size and the drawing of the three panels; upstream's `big` and `top` are gone |
| `shell/src/views/menu.rs`, `state.rs`, `acts.rs` | the menu of a program draws itself; upstream's question `Menu::End` is gone |
| `shell/src/surface.rs`, `ui.rs`, `win.rs` | `Out.hold` and `Page::fill`, and the key that is let go |
| `shell/src/views/limits_pooled.rs` | its dots are open to its neighbours |

The texts are in all languages. "End {}?" and "What is not saved in it is lost" went with the question.

Pictures: `--render` with `memory`, `memory-open`, `memory-idle`, `menu-program`, `menu-hold`, `cpu`, `cpu-open`, `cpu-busy`.
