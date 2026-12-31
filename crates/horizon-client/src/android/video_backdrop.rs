//! Plays the bundled backdrop video while launcher screens are being drawn. The clip is a run of
//! JPEG frames (`u32` little-endian length, then the file) whose end is cross-faded into its
//! start, so it loops without a visible restart.

use horizon_client::gfx::video::{self, Frame};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CLIP: &[u8] = include_bytes!("autumn.cxv");
const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 24);

struct Player {
    last_draw: Instant,
    tint: [f32; 3],
}

static PLAYER: Mutex<Option<Player>> = Mutex::new(None);

fn frames() -> Vec<&'static [u8]> {
    let mut rest = CLIP;
    let mut out = Vec::new();
    while let Some((len, tail)) = rest.split_first_chunk::<4>() {
        let len = u32::from_le_bytes(*len) as usize;
        if len > tail.len() {
            break;
        }
        out.push(&tail[..len]);
        rest = &tail[len..];
    }
    out
}

/// Call on every launcher frame: `tint` for a video theme, `None` for any other background.
/// Playback stops by itself once these calls stop.
pub fn update(tint: Option<[f32; 3]>) {
    let mut player = PLAYER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(tint) = tint else {
        stop_locked(&mut player);
        return;
    };
    let running = player.is_some();
    *player = Some(Player {
        last_draw: Instant::now(),
        tint,
    });
    if !running {
        std::thread::spawn(play);
    }
}

pub fn stop() {
    stop_locked(&mut PLAYER.lock().unwrap_or_else(|e| e.into_inner()));
}

fn stop_locked(player: &mut Option<Player>) {
    if player.take().is_some() {
        video::set(None);
    }
}

fn play() {
    let frames = frames();
    let start = Instant::now();
    let mut shown = usize::MAX;
    loop {
        let tick = Instant::now();
        let index = (start.elapsed().as_nanos() / FRAME_TIME.as_nanos()) as usize
            % frames.len().max(1);
        let decoded = frames
            .get(index)
            .filter(|_| index != shown)
            .and_then(|f| image::load_from_memory_with_format(f, image::ImageFormat::Jpeg).ok())
            .map(|i| i.into_rgba8());
        {
            // Held across `set`, so a stop cannot be overtaken by a late frame.
            let mut player = PLAYER.lock().unwrap_or_else(|e| e.into_inner());
            let Some(p) = player.as_ref() else { return };
            if p.last_draw.elapsed() > Duration::from_secs(1) {
                stop_locked(&mut player);
                return;
            }
            if let Some(picture) = decoded {
                let (width, height) = picture.dimensions();
                video::set(Some(Frame {
                    width,
                    height,
                    rgba: Arc::new(picture.into_raw()),
                    tint: p.tint,
                }));
                shown = index;
            }
        }
        std::thread::sleep(FRAME_TIME.saturating_sub(tick.elapsed()));
    }
}
