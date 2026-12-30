use super::{Field, List};

pub(super) fn settings(l: &mut List) {
    let cfg = &l.ui.st.cfg.search;
    l.toggle("T3 Code", "Recent threads by title or project", cfg.t3, |c| c.search.t3 ^= true);
    l.toggle("Zed", "Recent workspaces and Git projects", cfg.zed, |c| c.search.zed ^= true);
    if cfg.zed {
        l.field("Project folders", "Separate parent folders with a semicolon", Field::Projects, r"C:\Code; D:\Work");
    }
    l.toggle("Obsidian", "Notes by title", cfg.obsidian, |c| c.search.obsidian ^= true);
    l.toggle("Steam", "Installed games", cfg.steam, |c| c.search.steam ^= true);
}
