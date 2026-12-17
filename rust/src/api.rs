// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The API of the CARTS rack: GET and POST /api/carts, and the devices list (GET /api/plugins).
//!
//! Why a separate file: the API reads and changes the state, but does not play audio or touch the disk itself.
//! Used by: lib.rs (re-exports `status`, `post`, `devices`), plugin.rs.

use crate::player::{lay, STARTED};
use crate::store::{save, scan};
use crate::{flow_id, state, State, CARTS, MODS, SR, STATE};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::atomic::Ordering;

/// Gives the state for GET /api/carts.
///
/// Why: the LIBRARY and PL400 faces of the XTM draw from this answer, and each POST answers with it.
pub fn status() -> Value {
    let s = state();
    let pl = s.pl();
    let name_of = |p: &str| s.library.iter().find(|i| i.path == p).map(|i| i.name.clone()).unwrap_or_else(|| Path::new(p).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default());
    let secs_of = |p: &str| s.library.iter().find(|i| i.path == p).map(|i| i.secs).unwrap_or(0.0);
    let modules: Vec<Value> = (0..MODS)
        .map(|m| {
            let carts: Vec<Value> = (0..CARTS)
                .map(|c| {
                    let k = &s.carts[m][c];
                    let secs = k.pcm.as_ref().map(|p| p.len() as f64 / 2.0 / SR as f64).unwrap_or_else(|| secs_of(&k.track));
                    json!({
                        "track": k.track, "name": if k.track.is_empty() { String::new() } else { name_of(&k.track) },
                        "secs": secs, "pos_s": k.pos as f64 / SR as f64, "playing": k.playing, "loop": pl.loops[m][c],
                        "ready": k.pcm.is_some(), "error": k.error,
                    })
                })
                .collect();
            json!({"flow": flow_id(m), "offset": pl.offsets[m], "carts": carts})
        })
        .collect();
    json!({
        "running": STARTED.load(Ordering::Acquire),
        "dir": s.dir.to_string_lossy(),
        "library": s.library.iter().map(|i| json!({"path": i.path, "name": i.name, "secs": i.secs})).collect::<Vec<_>>(),
        "playlists": s.playlists.keys().collect::<Vec<_>>(),
        "current": s.current,
        "dirty": s.dirty,
        "tracks": pl.tracks,
        "modules": modules,
        "error": s.error,
    })
}

/// Gives the devices of the rack (GET /api/plugins): the library, then PL400 1 … 8.
///
/// Why: the Tap lists each device of each plugin. The call is fast: it reads the state as it is, under its lock.
/// Before the first read of the library, it does not scan; it lists each device as idle.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let running = STARTED.load(Ordering::Acquire);
    match STATE.get() {
        Some(m) => devices_of(&m.lock().unwrap_or_else(|e| e.into_inner()), running),
        None => devices_of(&State::empty(), false),
    }
}

/// Makes the devices list from state `s`. Why: `devices` and the test use it.
fn devices_of(s: &State, running: bool) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    let mut v = vec![Device {
        id: "library".into(),
        label: "M748L CART LIBRARY".into(),
        kind: "library".into(),
        on: running,
        endpoints: vec!["/api/carts".into()],
        extra: json!({"dir": s.dir.to_string_lossy(), "tracks": s.library.len(), "playlist": s.current, "playlists": s.playlists.len()}),
        ..Default::default()
    }];
    for m in 0..MODS {
        let carts = &s.carts[m];
        let loaded = carts.iter().filter(|c| !c.track.is_empty()).count();
        let playing: Vec<usize> = (0..CARTS).filter(|&c| carts[c].playing).map(|c| c + 1).collect();
        v.push(Device {
            id: format!("pl400-{}", m + 1),
            label: format!("PL400 {}", m + 1),
            kind: "player".into(),
            on: running && !playing.is_empty(),
            writes: vec![flow_id(m)],
            endpoints: vec![format!("/api/carts#pl400-{}", m + 1)],
            extra: json!({"loaded": loaded, "playing": playing, "tracks": carts.iter().map(|c| c.track.clone()).collect::<Vec<_>>()}),
            ..Default::default()
        });
    }
    v
}

/// Reads a `[module, cart]` pair and checks its range. Why: play, loop and assign name a cart this way.
fn mc(v: &Value) -> Result<(usize, usize), String> {
    let a = v.as_array().filter(|a| a.len() == 2).ok_or("[module, cart]")?;
    let m = a[0].as_u64().ok_or("module")? as usize;
    let c = a[1].as_u64().ok_or("cart")? as usize;
    if m >= MODS || c >= CARTS {
        return Err(format!("no cart [{m}, {c}]: modules 0-{}, carts 0-{}", MODS - 1, CARTS - 1));
    }
    Ok((m, c))
}

/// Gives a playlist name: trimmed, upper case, max. 16 characters. Why: the red screen shows 16 characters.
fn clean_name(v: &Value) -> Result<String, String> {
    let n = v.as_str().ok_or("a name")?.trim().to_uppercase();
    if n.is_empty() {
        return Err("a name".into());
    }
    Ok(n.chars().take(16).collect())
}

/// Does one POST /api/carts: each key of the body that it knows, in a fixed order. Gives the new state, or the
/// first error.
///
/// Why: each key and pick on the LIBRARY and PL400 faces comes here. A playlist pick, SAVE AS and DELETE save at once;
/// other edits wait for SAVE.
pub fn post(d: &Map<String, Value>) -> Result<Value, String> {
    {
        let mut s = state();
        if let Some(v) = d.get("play") {
            let (m, c) = mc(v)?;
            let k = &mut s.carts[m][c];
            if k.track.is_empty() {
                return Err("an empty cart: pick a track on its screen".into());
            }
            // The first push plays from the start. The next push stops.
            k.playing = !k.playing;
            k.pos = 0;
        }
        if let Some(v) = d.get("loop") {
            let (m, c) = mc(v)?;
            let l = &mut s.pl_mut().loops[m][c];
            *l = !*l;
        }
        if let Some(v) = d.get("screw") {
            let m = v.as_u64().ok_or("screw: a module")? as usize;
            if m >= MODS {
                return Err(format!("no PL400 {m}"));
            }
            let len = s.pl().tracks.len();
            let p = s.pl_mut();
            p.offsets[m] += CARTS;
            if p.offsets[m] >= len {
                p.offsets[m] = 0;
            }
            lay(&mut s);
        }
        if let Some(v) = d.get("assign") {
            let (m, c) = mc(v)?;
            let t = d.get("track").and_then(Value::as_str).ok_or("track: a library path (\"\" empties the cart)")?.to_string();
            if !t.is_empty() && !s.library.iter().any(|i| i.path == t) {
                return Err(format!("{t} is not in the library"));
            }
            let p = s.pl_mut();
            let i = p.offsets[m] + c;
            if p.tracks.len() <= i {
                p.tracks.resize(i + 1, String::new());
            }
            p.tracks[i] = t;
            while p.tracks.last().is_some_and(String::is_empty) {
                p.tracks.pop();
            }
            lay(&mut s);
        }
        if let Some(v) = d.get("add") {
            let t = v.as_str().ok_or("add: a library path")?.to_string();
            if !s.library.iter().any(|i| i.path == t) {
                return Err(format!("{t} is not in the library"));
            }
            s.pl_mut().tracks.push(t);
            lay(&mut s);
        }
        if let Some(v) = d.get("remove") {
            let i = v.as_u64().ok_or("remove: a place in the playlist")? as usize;
            if i >= s.pl().tracks.len() {
                return Err(format!("the playlist has no track {}", i + 1));
            }
            s.pl_mut().tracks.remove(i);
            lay(&mut s);
        }
        if let Some(v) = d.get("move") {
            let a = v.as_array().filter(|a| a.len() == 2).ok_or("move: [place, -1 | 1]")?;
            let i = a[0].as_u64().ok_or("move: place")? as usize;
            let j = i as i64 + a[1].as_i64().ok_or("move: -1 | 1")?.signum();
            let len = s.pl().tracks.len();
            if i < len && j >= 0 && (j as usize) < len {
                s.pl_mut().tracks.swap(i, j as usize);
                lay(&mut s);
            }
        }
        if let Some(v) = d.get("select") {
            let n = v.as_str().ok_or("select: a playlist")?;
            if !s.playlists.contains_key(n) {
                return Err(format!("no playlist {n}"));
            }
            s.current = n.to_string();
            s.carts.iter_mut().flatten().for_each(|c| c.playing = false);
            lay(&mut s);
            save(&mut s)?; // This keeps the pick. The edits of the playlists still wait for SAVE.
        }
        if let Some(v) = d.get("save_as") {
            let n = clean_name(v)?;
            let p = s.pl().clone();
            s.playlists.insert(n.clone(), p);
            s.current = n;
            save(&mut s)?;
        }
        if let Some(v) = d.get("delete") {
            let n = v.as_str().ok_or("delete: a playlist")?.to_string();
            if s.playlists.len() < 2 {
                return Err("the last playlist stays".into());
            }
            if s.playlists.remove(&n).is_none() {
                return Err(format!("no playlist {n}"));
            }
            if s.current == n {
                s.current = s.playlists.keys().next().cloned().unwrap_or_default();
                s.carts.iter_mut().flatten().for_each(|c| c.playing = false);
                lay(&mut s);
            }
            save(&mut s)?;
        }
        if d.get("save").and_then(Value::as_bool) == Some(true) {
            save(&mut s)?;
        }
        if d.get("rescan").and_then(Value::as_bool) == Some(true) {
            let dir = s.dir.clone();
            drop(s);
            let lib = scan(&dir); // Outside the lock, because it opens each file.
            let mut s = state();
            s.library = lib;
            lay(&mut s);
        }
    }
    Ok(status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_library_and_eight_players() {
        let d = devices_of(&State::empty(), false);
        let ids: Vec<&str> = d.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["library", "pl400-1", "pl400-2", "pl400-3", "pl400-4", "pl400-5", "pl400-6", "pl400-7", "pl400-8"]);
        assert_eq!(d[0].kind, "library");
        assert_eq!((d[8].kind.as_str(), d[8].writes.clone()), ("player", vec!["wbs-carts-pl400-8".to_string()]));
        assert_eq!(d[1].extra["loaded"], 0);
    }
}
