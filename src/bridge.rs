//! What the page and the game say to each other. On the web the page's HUD switches noplay on and
//! off and reads how many organisms were assimilated; natively the keyboard does the same (Space).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static NOPLAY: AtomicBool = AtomicBool::new(true);
static ASSIMILATED: AtomicU32 = AtomicU32::new(0);
/// How fast time goes, in hundredths: only for watching it grow in tests.
static SPEED: AtomicU32 = AtomicU32::new(100);

pub fn speed() -> f32 {
    SPEED.load(Ordering::Relaxed) as f32 / 100.0
}

pub fn noplay() -> bool {
    NOPLAY.load(Ordering::Relaxed)
}

pub fn set_noplay_state(value: bool) {
    NOPLAY.store(value, Ordering::Relaxed);
}

pub fn set_assimilated(count: u32) {
    ASSIMILATED.store(count, Ordering::Relaxed);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Called by the page's play / noplay switch.
    #[wasm_bindgen]
    pub fn set_noplay(value: bool) {
        set_noplay_state(value);
    }

    #[wasm_bindgen]
    pub fn is_noplay() -> bool {
        noplay()
    }

    /// Speeds time up (`?speed=8` in the page's address), to watch an organism grow in tests.
    #[wasm_bindgen]
    pub fn set_speed(value: f32) {
        SPEED.store((value.clamp(0.1, 50.0) * 100.0) as u32, Ordering::Relaxed);
    }

    #[wasm_bindgen]
    pub fn assimilated() -> u32 {
        ASSIMILATED.load(Ordering::Relaxed)
    }
}

/// The seed of everything random: the player's pseudo, so that a pseudo always gives the same
/// first colors, mixed with the time so that two visits do not meet the same creatures.
pub fn seed() -> u64 {
    let pseudo = pseudo().unwrap_or_default();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in pseudo.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash ^ (now_millis() << 20)
}

/// The hue the organism starts with, in degrees, from its pseudo alone.
pub fn pseudo_hue() -> f32 {
    let pseudo = pseudo().unwrap_or_else(|| "noplay".into());
    let mut hash: u32 = 2_166_136_261;
    for byte in pseudo.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    (hash % 360) as f32
}

#[cfg(target_arch = "wasm32")]
fn pseudo() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item("noplay.pseudo").ok()?
}

#[cfg(not(target_arch = "wasm32"))]
fn pseudo() -> Option<String> {
    std::env::var("NOPLAY_PSEUDO").ok()
}

#[cfg(target_arch = "wasm32")]
fn now_millis() -> u64 {
    js_sys_now() as u64
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Date, js_name = now)]
    fn js_sys_now() -> f64;
}

#[cfg(not(target_arch = "wasm32"))]
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
