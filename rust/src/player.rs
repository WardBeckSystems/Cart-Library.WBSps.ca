// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The player side of the CARTS rack: loads the tracks into the carts and writes the four PL400 flows.
//!
//! Why a separate file: the audio (decode threads and the write loop) is one job, apart from the API and the disk.
//! Used by: lib.rs (`start`), api.rs (`lay`, `STARTED`).

use crate::{decode, flow_id, state, Cart, State, CARTS, MODS, SAMPLE_RATE, SR};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use wbs_mxl::{current_tai_ns, engine, MxlFlow};

/// The largest block that the write loop writes at one time: 100 ms of samples.
const MAX_BLOCK: u64 = SR / 10;
/// The length of the ring of each flow, in seconds.
const RING_S: usize = 2;

/// Gives the decoded files, by library path. It keeps only the files that a cart holds.
///
/// Why: two carts with the same track share one decoded copy, and a track that comes back does not decode again.
fn cache() -> MutexGuard<'static, HashMap<String, Arc<Vec<f32>>>> {
    static C: OnceLock<Mutex<HashMap<String, Arc<Vec<f32>>>>> = OnceLock::new();
    C.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// Gives the library paths that a thread decodes now. Why: a path is decoded only once at a time.
fn decoding() -> MutexGuard<'static, HashSet<String>> {
    static D: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    D.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// Gives each cart the track that its place in the playlist holds. A cart with a changed track stops and loads it.
/// A new thread decodes each file that is not in the cache, outside the state lock.
///
/// Why: each change of the playlist (screw, assign, add, remove, move, select, rescan) must reach the carts.
pub(crate) fn lay(s: &mut State) {
    let mut want: Vec<String> = Vec::new();
    for m in 0..MODS {
        for c in 0..CARTS {
            let t = s.pl().track(m, c).to_string();
            let cart = &mut s.carts[m][c];
            if cart.track != t {
                *cart = Cart { track: t.clone(), ..Default::default() };
            }
            if !t.is_empty() {
                if cart.pcm.is_none() {
                    cart.pcm = cache().get(&t).cloned();
                }
                want.push(t);
            }
        }
    }
    cache().retain(|k, _| want.contains(k));
    for t in want {
        if cache().contains_key(&t) || !decoding().insert(t.clone()) {
            continue;
        }
        let full = s.dir.join(&t);
        std::thread::Builder::new()
            .name("carts-decode".into())
            .spawn(move || {
                let r = decode::decode(&full, SAMPLE_RATE);
                decoding().remove(&t);
                let mut s = state();
                match r {
                    Ok(pcm) => {
                        let pcm = Arc::new(pcm);
                        cache().insert(t.clone(), pcm.clone());
                        s.carts.iter_mut().flatten().filter(|c| c.track == t).for_each(|c| c.pcm = Some(pcm.clone()));
                    }
                    Err(e) => {
                        wbs_log::warn("carts", &e);
                        s.carts.iter_mut().flatten().filter(|c| c.track == t).for_each(|c| c.error = e.clone());
                    }
                }
            })
            .ok();
    }
}

/// True after `start` ran. Why: the API reports `running`, and the devices are on only while the rack runs.
pub(crate) static STARTED: AtomicBool = AtomicBool::new(false);

/// Loads the carts and starts the write loop of the four PL400 flows. A second call does nothing.
///
/// Why: plugin.rs calls it 3 s after the Tap starts, when the MXL engine is up.
pub fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    lay(&mut state());
    std::thread::Builder::new().name("carts".into()).spawn(write_loop).ok();
}

/// Gives the TAI clock as a sample count at SAMPLE_RATE. Why: the flows are written at TAI sample positions.
fn now_sample() -> u64 {
    (current_tai_ns() as u128 * SR as u128 / 1_000_000_000) as u64
}

/// Opens the four PL400 flows and writes them forever: each pass adds the playing carts of each PL400 into one
/// stereo block, then writes it at the TAI position.
///
/// Why: the PL400s are MXL transmitters. The router, the meters and AES67 take their audio from these flows.
fn write_loop() {
    let e = engine();
    let flows: Vec<Arc<MxlFlow>> = (0..MODS)
        .map(|m| {
            let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &flow_id(m), &format!("PL400 {}", m + 1), SAMPLE_RATE, 2, SR as usize * RING_S, 256, "generator"));
            f.ensure_open();
            wbs_mxl::register_flow(f.clone());
            f
        })
        .collect();
    wbs_log::info("carts", &format!("{MODS} PL400 cart players ready (library {})", crate::library_dir().display()));
    let mut cursor = now_sample().saturating_sub(SR / 100);
    // The pace: 5 ms while a player sounds (above -100 dBFS), 20 ms once all were silent for 4 s
    // (Ward-Beck-Audio-Tap#38). Why: the PL400s wrote silence 200 times a second with nothing playing. A cart that
    // starts at rest sounds at most one rest (20 ms) late.
    let mut sound = Instant::now();
    loop {
        let now = now_sample();
        if now <= cursor || now - cursor > MAX_BLOCK * 4 {
            if now.abs_diff(cursor) > MAX_BLOCK * 4 {
                cursor = now.saturating_sub(SR / 100);
            }
            std::thread::sleep(Duration::from_millis(2));
            continue;
        }
        let n = (now - cursor).min(MAX_BLOCK) as usize;
        let mut outs: Vec<[Vec<f64>; 2]> = (0..MODS).map(|_| [vec![0.0; n], vec![0.0; n]]).collect();
        {
            let mut s = state();
            let loops = s.pl().loops;
            for (m, out) in outs.iter_mut().enumerate() {
                for c in 0..CARTS {
                    let lp = loops[m][c];
                    let cart = &mut s.carts[m][c];
                    if !cart.playing {
                        continue;
                    }
                    let Some(pcm) = cart.pcm.clone() else { continue };
                    let frames = pcm.len() / 2;
                    if frames == 0 {
                        cart.playing = false;
                        continue;
                    }
                    for k in 0..n {
                        if cart.pos >= frames {
                            if lp {
                                cart.pos = 0;
                            } else {
                                cart.playing = false;
                                cart.pos = 0;
                                break;
                            }
                        }
                        out[0][k] += pcm[cart.pos * 2] as f64;
                        out[1][k] += pcm[cart.pos * 2 + 1] as f64;
                        cart.pos += 1;
                    }
                }
            }
        }
        let heard = outs.iter().any(|o| o.iter().any(|c| c.iter().any(|v| v.abs() > 1e-5)));
        for (f, out) in flows.iter().zip(outs) {
            wbs_mxl::write_planar_at(f, cursor, &out);
        }
        cursor += n as u64;
        if heard {
            sound = Instant::now();
        }
        std::thread::sleep(if sound.elapsed() >= Duration::from_secs(4) { Duration::from_millis(20) } else { Duration::from_millis(5) });
    }
}
