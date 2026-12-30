use crate::agents;
use smooth_core::agents::Row;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

pub(crate) struct Thread {
    pub row: Row,
    pub updated: i64,
}

impl Thread {
    pub(crate) fn rows(rows: Vec<Vec<String>>) -> Vec<Self> {
        rows.into_iter().filter_map(Self::parse).collect()
    }
    fn parse(values: Vec<String>) -> Option<Self> {
        let [id, title, updated, project, parent, run, status, queued, request, background] = <[String; 10]>::try_from(values).ok()?;
        let row = Row { id, title, project, parent, run, status, queued: queued == "1", request, background };
        Some(Self { row, updated: updated.parse().ok()? })
    }
}

struct Cache {
    root: PathBuf,
    stamp: (u64, SystemTime),
    at: Instant,
    threads: Arc<[Thread]>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

pub(crate) fn snapshot(root: &Path) -> Option<Arc<[Thread]>> {
    let stamp = agents::stamp(root)?;
    let mut slot = CACHE.lock().ok()?;
    if let Some(c) = slot.as_ref().filter(|c| c.root == root && c.stamp == stamp && c.at.elapsed() < Duration::from_secs(60)) {
        return Some(c.threads.clone());
    }
    let threads: Arc<[Thread]> = agents::query(root)?.into();
    *slot = Some(Cache { root: root.into(), stamp, at: Instant::now(), threads: threads.clone() });
    Some(threads)
}

pub fn threads() -> Vec<(String, String, i64, String)> {
    let Some(root) = agents::root() else { return vec![] };
    let Some(rows) = snapshot(&root) else { return vec![] };
    let Some(base) = agents::link(&root, "") else { return vec![] };
    rows.iter().filter(|t| !t.row.title.is_empty()).map(|t| (t.row.title.clone(), t.row.project.clone(), t.updated, format!("{base}{}", smooth_core::search::encode(&t.row.id)))).collect()
}

#[test]
fn bad_timestamp_skips_only_one_thread() {
    let row = |id: &str, at: &str| [id, "Demo", at, "Sample", "", "run", "running", "1", "", ""].map(String::from).into();
    let threads = Thread::rows(vec![row("a", "1704067200"), row("b", "invalid"), row("c", "1704067220")]);
    assert_eq!(threads.iter().map(|t| t.row.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
    assert!(threads.iter().all(|t| t.row.queued));
}

#[test]
fn thread_time() {
    let fields = ["demo", "Orbit controls", "1704067200", "Planetarium", "", "sample", "running", "1", "", ""];
    let t = Thread::parse(fields.map(String::from).into()).unwrap();
    assert_eq!(t.updated, 1704067200);
    assert_eq!(t.row.project, "Planetarium");
    assert_eq!(t.row.title, "Orbit controls");
    assert!(t.row.queued);
    assert!(Thread::parse(vec![]).is_none());
}
