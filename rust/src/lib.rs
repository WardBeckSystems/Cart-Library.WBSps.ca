// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The CARTS rack of the Tap: the cart library, its playlists and four PL400 cart players (the XTM's PLAYOUT ▸ CARTS).
//!
//! The user asked for it (user, 2026-12-06: "a module called PL400 … 4 buttons with a red selector box for playing
//! files. playing the button starts it … then stops it. there is a loop button beside it. and it blinks when 10%
//! left", "clicking the screw at the top changes the audio tracks it is playing back", "a rack under tones that plays
//! these carts", "a library module manager … handles the save and the playlists").
//!
//! - The LIBRARY is a folder of audio files (`~/Music/Carts`, or WBS_CARTS_DIR). The Tap reads it at the start and on
//!   RESCAN.
//! - A PLAYLIST is an ordered list of library tracks. The rack puts it on its carts in order: PL400 #1 plays tracks
//!   1-4, #2 plays tracks 5-8 … Each PL400 has an offset into the playlist. Its top screw moves it on by four tracks.
//!   After the last track, it goes back to the start.
//! - A pick of a track on the red screen of a cart writes the track into the playlist at the place of that cart.
//! - SAVE keeps the playlists, their offsets and the LOOP keys in carts.json. Until then, the state is "dirty".
//! - Each PL400 is one stereo 48 kHz MXL flow `wbs-carts-pl400-<n>` (its four carts added together), with its own
//!   AES67 transmitter (aes67 on_demand).
//! - A push of a cart key plays the cart from the start. A second push stops it. At its end, the cart stops, or starts
//!   again while its LOOP is latched.
//! - When a cart takes a file, a thread decodes the whole file into memory (decode.rs), outside the write loop.
//!
//! ```text
//! GET  /api/carts  {dir, library: [{path, name, secs}], playlists: [name], current, dirty, tracks: [path],
//!                   modules: [{flow, offset, carts: [{track, name, secs, pos_s, playing, loop, ready, error}]}], error}
//! POST /api/carts  {"play": [m, c]} (start / stop)   {"loop": [m, c]}   {"screw": m}   {"assign": [m, c], "track": p}
//!                  {"select": name}  {"save": true}  {"save_as": name}  {"delete": name}  {"rescan": true}
//!                  {"add": path}  {"remove": i}  {"move": [i, -1 | 1]}
//! ```
//!
//! Files: this file holds the shared state. store.rs reads the library and keeps the playlists. player.rs loads the
//! carts and writes the flows. api.rs answers /api/carts and lists the devices. plugin.rs plugs it all into the Tap.

mod api;
mod decode;
mod player;
mod plugin;
mod store;
pub use api::{devices, post, status};
pub use player::start;
pub use plugin::plug;
pub use store::library_dir;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// The sample rate of the PL400 flows, Hz. Why: the decoder resamples each file to this rate.
pub const SAMPLE_RATE: u32 = 48_000;
/// SAMPLE_RATE as u64. Why: the sample clock of the write loop counts in u64.
const SR: u64 = SAMPLE_RATE as u64;
/// The number of PL400s in the rack: four, beside the two PL800s of CARTS bucket 1 (user, 2026-12-17: "the last 4
/// modules to become PL800").
pub const MODS: usize = 4;
/// The number of carts on each PL400.
pub const CARTS: usize = 4;

/// Gives the MXL flow id of PL400 `m` (0-based): `wbs-carts-pl400-<m + 1>`.
///
/// Why: the write loop, the API, the devices list and the signal path must use the same id.
pub fn flow_id(m: usize) -> String {
    format!("wbs-carts-pl400-{}", m + 1)
}

/// One playlist: its tracks (library paths), the offset of each PL400, and the LOOP key of each cart.
///
/// Why: SAVE keeps the offsets and the LOOP keys with the playlist, so that each playlist comes back as it was.
#[derive(Clone, Default)]
struct Playlist {
    tracks: Vec<String>,
    offsets: [usize; MODS],
    loops: [[bool; CARTS]; MODS],
}

impl Playlist {
    /// Makes a playlist with the start offsets: PL400 #1 at track 1, #2 at track 5 …
    ///
    /// Why: a new or loaded playlist puts its tracks on the carts in order.
    fn laid(tracks: Vec<String>) -> Playlist {
        Playlist { tracks, offsets: std::array::from_fn(|m| m * CARTS), loops: Default::default() }
    }
    /// Gives the track of cart `c` of PL400 `m`, or "" when the playlist has no track there.
    ///
    /// Why: `lay` and the API find the track of each cart with it.
    fn track(&self, m: usize, c: usize) -> &str {
        self.tracks.get(self.offsets[m] + c).map(String::as_str).unwrap_or("")
    }
}

/// One cart: its track, its decoded audio (when ready), its play position, its state and its last error.
///
/// Why: the write loop plays each cart from this state.
#[derive(Default)]
struct Cart {
    track: String,
    /// The decoded audio, interleaved stereo f32 at SAMPLE_RATE. None until the decoder is done.
    pcm: Option<Arc<Vec<f32>>>,
    /// The play position, in frames.
    pos: usize,
    playing: bool,
    error: String,
}

/// One file of the library: its path (relative to the library folder), its name and its length in s.
struct LibItem {
    path: String,
    name: String,
    secs: f64,
}

/// The whole state of the rack: the library, the playlists, the current playlist and the carts.
///
/// Why: the API, the player and the store share this one state under one lock.
struct State {
    dir: PathBuf,
    library: Vec<LibItem>,
    playlists: BTreeMap<String, Playlist>,
    current: String,
    /// True when the playlists have changes that SAVE did not keep.
    dirty: bool,
    carts: [[Cart; CARTS]; MODS],
    error: String,
}

impl State {
    /// Gives the current playlist. Why: most calls work on it. `load` and `delete` make sure that it exists.
    fn pl(&self) -> &Playlist {
        &self.playlists[&self.current]
    }
    /// Gives the current playlist for a change, and marks the state dirty. Why: each edit must wait for SAVE.
    fn pl_mut(&mut self) -> &mut Playlist {
        self.dirty = true;
        self.playlists.get_mut(&self.current).expect("current playlist")
    }
}

/// The state of the rack. The first call reads the library and carts.json (store::load).
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

/// Locks the state, and reads it from the disk on the first call.
///
/// Why: the API and the write loop must see the same state. A poisoned lock still gives the state, so that one panic
/// does not stop the rack.
fn state() -> MutexGuard<'static, State> {
    STATE.get_or_init(|| Mutex::new(store::load())).lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_laid_four_a_module() {
        let p = Playlist::laid((1..=10).map(|i| format!("t{i}.wav")).collect());
        assert_eq!(p.track(0, 0), "t1.wav");
        assert_eq!(p.track(1, 3), "t8.wav");
        assert_eq!(p.track(2, 1), "t10.wav");
        assert_eq!(p.track(2, 2), "");
        assert_eq!(flow_id(7), "wbs-carts-pl400-8");
    }
}
