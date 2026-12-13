// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The disk side of the CARTS rack: the library folder, its scan, and the playlists in carts.json.
//!
//! Why a separate file: the files on the disk are one job. The API and the player use the state only in memory.
//! Used by: lib.rs (`state`, `library_dir`), api.rs (`save`, `scan`).

use crate::{decode, LibItem, Playlist, State, CARTS, MODS};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Gives the library folder: WBS_CARTS_DIR, else ~/Music/Carts.
///
/// Why: the user puts the cart files in one folder. WBS_CARTS_DIR lets a test or a second install use another one.
pub fn library_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("WBS_CARTS_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    home.join("Music").join("Carts")
}

/// Gives the path of carts.json, next to the log of the Tap. Why: the playlists stay with the other Tap state.
fn save_path() -> PathBuf {
    wbs_log::log_path().with_file_name("carts.json")
}

/// Lists each audio file in `dir` and its subfolders, sorted by path (case ignored). Makes `dir` if it is not there.
///
/// Why: the LIBRARY shows these files. It opens each file to read its length, so call it without the state lock.
pub(crate) fn scan(dir: &Path) -> Vec<LibItem> {
    /// Adds the audio files under `d` to `out`, with paths relative to `root`.
    fn walk(root: &Path, d: &Path, out: &mut Vec<LibItem>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| decode::EXTS.contains(&x.to_ascii_lowercase().as_str())) {
                let rel = p.strip_prefix(root).unwrap_or(&p).components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(LibItem { secs: decode::seconds(&p), path: rel, name });
            }
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    out
}

/// Reads the library and carts.json into a new state. With no saved playlist, it makes "CARTS 1" from the whole
/// library.
///
/// Why: the first call of `state()` needs the state as the user left it.
pub(crate) fn load() -> State {
    let dir = library_dir();
    let library = scan(&dir);
    let v = std::fs::read_to_string(save_path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    let mut playlists = BTreeMap::new();
    if let Some(m) = v.get("playlists").and_then(Value::as_object) {
        for (name, p) in m {
            let tracks = p.get("tracks").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
            let mut pl = Playlist::laid(tracks);
            if let Some(o) = p.get("offsets").and_then(Value::as_array) {
                for (m, x) in o.iter().enumerate().take(MODS) {
                    pl.offsets[m] = x.as_u64().unwrap_or(0) as usize;
                }
            }
            if let Some(l) = p.get("loops").and_then(Value::as_array) {
                for (m, row) in l.iter().enumerate().take(MODS) {
                    for (c, x) in row.as_array().into_iter().flatten().enumerate().take(CARTS) {
                        pl.loops[m][c] = x.as_bool().unwrap_or(false);
                    }
                }
            }
            playlists.insert(name.clone(), pl);
        }
    }
    if playlists.is_empty() {
        // The first playlist: the whole library, in order.
        playlists.insert("CARTS 1".into(), Playlist::laid(library.iter().map(|i| i.path.clone()).collect()));
    }
    let current = v.get("current").and_then(Value::as_str).filter(|c| playlists.contains_key(*c)).map(String::from).unwrap_or_else(|| playlists.keys().next().cloned().unwrap_or_default());
    State { dir, library, playlists, current, dirty: false, carts: Default::default(), error: String::new() }
}

/// Writes the current playlist name and all the playlists to carts.json, and clears `dirty`.
///
/// Why: SAVE, SAVE AS, DELETE and a playlist pick must stay after a restart of the Tap.
pub(crate) fn save(s: &mut State) -> Result<(), String> {
    let pls: Map<String, Value> = s
        .playlists
        .iter()
        .map(|(n, p)| (n.clone(), json!({"tracks": p.tracks, "offsets": p.offsets, "loops": p.loops})))
        .collect();
    let path = save_path();
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&path, json!({"current": s.current, "playlists": pls}).to_string()).map_err(|e| format!("{}: {e}", path.display()))?;
    s.dirty = false;
    wbs_log::info("carts", &format!("playlists saved ({})", path.display()));
    Ok(())
}

impl State {
    /// Makes a state with no library and one empty playlist. It reads nothing from the disk.
    ///
    /// Why: `devices()` must answer fast before the first scan of the library.
    pub(crate) fn empty() -> State {
        let mut playlists = BTreeMap::new();
        playlists.insert("CARTS 1".to_string(), Playlist::laid(Vec::new()));
        State { dir: PathBuf::new(), library: Vec::new(), playlists, current: "CARTS 1".into(), dirty: false, carts: Default::default(), error: String::new() }
    }
}
