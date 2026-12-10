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

/// Sets how fast time goes, from 0.1 to 50 times.
pub fn set_speed_value(value: f32) {
    SPEED.store((value.clamp(0.1, 50.0) * 100.0) as u32, Ordering::Relaxed);
}

/// Natively, `NOPLAY_SPEED` speeds time up as `?speed=` does on the web.
#[cfg(not(target_arch = "wasm32"))]
pub fn speed_from_env() {
    if let Some(value) = std::env::var("NOPLAY_SPEED")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        set_speed_value(value);
    }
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
        set_speed_value(value);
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

/// Where the organism of this pseudo is kept between visits.
fn organism_key() -> String {
    match pseudo() {
        Some(pseudo) if !pseudo.trim().is_empty() => format!("noplay.organism.{}", pseudo.trim()),
        _ => "noplay.organism".into(),
    }
}

/// The organism this pseudo left last time, as `save::Saved::encode` wrote it.
#[cfg(target_arch = "wasm32")]
pub fn load_organism() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item(&organism_key()).ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn store_organism(text: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        // A full storage only means it will not be kept: nothing to stop for.
        let _ = storage.set_item(&organism_key(), text);
    }
}

/// Natively, a file per pseudo in the system's folder for application data: %APPDATA%\noplay on
/// Windows, ~/Library/Application Support/noplay on macOS, $XDG_DATA_HOME (or ~/.local/share)/noplay
/// elsewhere; the temporary folder when none of these is known.
#[cfg(not(target_arch = "wasm32"))]
fn data_dir() -> std::path::PathBuf {
    use std::path::PathBuf;
    let env = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|home| home.join(".local/share")))
    };
    let dir = base.unwrap_or_else(std::env::temp_dir).join("noplay");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(not(target_arch = "wasm32"))]
fn organism_file() -> std::path::PathBuf {
    let name: String = organism_key()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    data_dir().join(format!("{name}.txt"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_organism() -> Option<String> {
    std::fs::read_to_string(organism_file()).ok()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn store_organism(text: &str) {
    let _ = std::fs::write(organism_file(), text);
}

#[cfg(target_arch = "wasm32")]
fn pseudo() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item("noplay.pseudo").ok()?
}

/// Natively: `--pseudo <name>`, else `NOPLAY_PSEUDO`, else the name of the system's session.
#[cfg(not(target_arch = "wasm32"))]
fn pseudo() -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == "--pseudo")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| std::env::var("NOPLAY_PSEUDO").ok())
        .or_else(|| std::env::var("USERNAME").ok())
        .or_else(|| std::env::var("USER").ok())
        .filter(|p| !p.trim().is_empty())
}

/// Milliseconds since 1970, from the wall clock.
#[cfg(target_arch = "wasm32")]
pub fn now_millis() -> u64 {
    js_sys_now() as u64
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Date, js_name = now)]
    fn js_sys_now() -> f64;
}

#[cfg(not(target_arch = "wasm32"))]
pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
