use smooth_platform::sources::{obsidian, steam, t3, zed};
use std::time::Instant;

fn count<T>(label: &str, load: impl FnOnce() -> Vec<T>) {
    let start = Instant::now();
    let rows = load();
    println!("{label} {} {:.2} ms", rows.len(), start.elapsed().as_secs_f64() * 1000.);
}
fn main() {
    let dirs = std::env::args().skip(1).collect::<Vec<_>>();
    count("threads", t3::threads);
    count("workspaces", zed::workspaces);
    count("projects", || zed::projects(&dirs));
    count("notes", obsidian::notes);
    count("games", steam::games);
}
