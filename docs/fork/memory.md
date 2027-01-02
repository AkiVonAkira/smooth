# The panels of memory, processor and graphics card

Upstream lists six programs with a number each. Here the panels also say where all of it goes and what each program is made of, and a program can be closed, restarted, slowed down or ended from its row.

## What it does

- **The bar in the card.** Memory: programs, Windows, file cache, free. Processor: programs, Windows, free. The parts always add up to the whole. What the parts are is decided by `memory` and `load`; where a reading does not fit, "Windows" gives way first and never goes below zero.
- **Real names.** A console host, `cmd`, `powershell` and the like are nobody's program, so the last program on the way to them has the row. What a launcher, a terminal or a shell started from another folder has a row of its own, as upstream does it (#1793). Everything below `t3.exe` counts to the row of T3 Code while its window is there. `System`, `Registry`, `Memory Compression`, `Secure System` and the small parts that every sign-in has (`sihost`, `dllhost` and the like) are Windows and not in the list. `svchost` and what is behind the start menu or the search have a plain name in `known`.
- **An open row** shows the parts of a program, six at most.
- **Not used for a while** (memory): the window was not in front for an hour. **Busy in the background** (processor): 3 % on average since the panel opened, at least five seconds. Three rows each. Not there: what is in front, plays something, runs as administrator or is not ours to end; for the memory also terminals and what works right now.
- **Restart** reads the command line and the folder of each process with a window before it closes them, and starts them that way again, without the words that only hide a program at sign-in. If Windows does not tell how one was started, nothing is closed. Apps from the Store, and a process that another one in the same folder has started, go the way the bar starts any app.
- **Slow down** gives a program the lowest priority and the efficiency mode of Windows. The bar remembers the priority and the efficiency setting each process had and puts exactly that back, also when it quits.
- **Give back** starts this program once more with `--give-back` as administrator, which empties the file cache and ends. No task, no service, no setting stays.

## What must stay

- **T3's server is never ended, closed or slowed down.** `top` puts `t3.exe` and all below it into `Process.server` and never into `Process.all`, and every act goes over `all`. `may_end` refuses `t3.exe` itself.
- **A command line stays in `platform`.** There may be keys in it. `command` reads it only for processes of the user, hands it to one function and wipes it. `kind` gives out a `Kind`, while a row is open. `Again` has no way to be printed, and wipes what it holds once it was used.
- **Nothing starts with more rights than it had.** `allowed` compares the user and the level of rights before anything is closed. `Again::start` uses `CreateProcessW`, which never asks for an administrator.
- **A window is closed only if its process is still the one from the list.** `still_theirs` compares number and start time at the click, for a menu can stand open for long.
- **The answer of `GetTokenInformation` points into itself**, so `Token` keeps it in one place.
- **Closing is asking.** The x, "Close all" and "Restart" send the windows what their own x would send. Only "Hold to end task" ends anything, after 0.8 seconds.
- **Rows keep their places** while somebody points at one or has one open. While somebody points, a program that has ended keeps its row too, dimmed and with nothing to do in it, and no line is added: the panel grows upwards, so one more would move them all. The pointer counts once it has moved, because the panel opens right under the click.
- **Nothing looks while no panel is open**, but for the time a window was last in front, noted when Windows tells of another one.
- **The x of a row is always in the list of places**, or the numbers of the places below it would change under the pointer. It is only painted on the row somebody is at. A finger does not see it, so there it opens the row.

## Where it is

- `crates/core/src/programs.rs`: all that is decided, with its tests in `programs/tests.rs`.
- `crates/platform/src/programs.rs`: what is asked of Windows. `again.rs`: starting a program the way it was started.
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
| `platform/src/wins.rs` | `process`, and `process_aumid` is open to its neighbours |
| `shell/src/surface.rs`, `ui.rs`, `win.rs` | `Out.hold` and `Page::fill`, and the key that is let go |
| `shell/src/views/limits_pooled.rs` | its dots are open to its neighbours |

The texts are in all languages. "End {}?" and "What is not saved in it is lost" went with the question.

Pictures: `--render` with `memory`, `memory-open`, `memory-idle`, `menu-program`, `menu-hold`, `cpu`, `cpu-open`, `cpu-busy`.
