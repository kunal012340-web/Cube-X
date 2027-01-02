<<<<<<< HEAD
//! Android renderer and platform policy.
#[path = "graphics_startup.rs"]
pub mod graphics_startup;
use crate::android_gamepad::{Devices, InputMode};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "android")]
static CACHE_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
#[cfg(target_os = "android")]
pub fn configure_cache_dir(path: std::path::PathBuf) {
    let _ = CACHE_DIR.set(path);
}
#[cfg(target_os = "android")]
pub(crate) fn cache_dir() -> Option<&'static std::path::Path> {
    CACHE_DIR.get().map(std::path::PathBuf::as_path)
}
static INPUT_MODE: std::sync::Mutex<(InputMode, InputMode)> =
    std::sync::Mutex::new((InputMode::Auto, InputMode::Touch));
static GAMEPADS: std::sync::LazyLock<std::sync::Mutex<Devices>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(Devices::default()));
pub fn input_mode() -> InputMode {
    INPUT_MODE.lock().unwrap().0
}
pub fn active_input() -> InputMode {
    INPUT_MODE.lock().unwrap().1
}
pub fn configure_input(mode: InputMode) {
    let mut input = INPUT_MODE.lock().unwrap();
    if input.0 != mode {
        *input = (
            mode,
            if mode == InputMode::Auto {
                InputMode::Touch
            } else {
                mode
            },
        );
=======
// Adapted from Starling (https://github.com/starling-client/starling, `android` branch at
// 150a414b09a1, the input part of `crates/horizon-client-render/src/android_runtime.rs`), written
// by Vasysik and the Starling contributors. Copyright (c) 2026 Ludovic Marie and the Horizon
// contributors, under the same MIT license as Horizon (LICENSE at the repository root).

//! The Android input runtime: which input device is in charge, the connected
//! controllers and the keypad profile, held once for the whole process. The
//! Android event backend, the options screen and the game all reach the same
//! state through these functions, from whichever thread delivers the event.
//!
//! Pure state over [`android_gamepad`](crate::android_gamepad) and
//! [`keypad`](crate::keypad): nothing here talks to the OS, so it builds and is
//! tested on every platform; only the Android build feeds it.
use crate::android_gamepad::{Devices, InputMode, Selection};
use crate::gamepad::PadState;
use crate::keypad::{Keypad, Settings};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use winit::event::{DeviceEvent, ElementState};
use winit::keyboard::KeyCode;

static SELECTION: LazyLock<Mutex<Selection>> = LazyLock::new(Mutex::default);
static GAMEPADS: LazyLock<Mutex<Devices>> = LazyLock::new(Mutex::default);
static KEYPAD: LazyLock<Mutex<Keypad>> = LazyLock::new(Mutex::default);
static KEYPAD_ENABLED: AtomicBool = AtomicBool::new(false);

/// A lock that a panic elsewhere never makes unusable: the state stays
/// consistent between calls, so input keeps working.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The input mode picked in the options.
pub fn input_mode() -> InputMode {
    lock(&SELECTION).mode()
}

/// The device in charge now (never `Auto`).
pub fn active_input() -> InputMode {
    lock(&SELECTION).active()
}

/// Pick an input mode. A change lets go of every held controller and keypad
/// input, so nothing stays pressed across the switch.
pub fn configure_input(mode: InputMode) {
    let changed = lock(&SELECTION).configure(mode);
    if changed {
>>>>>>> c666da0c
        clear_gamepads();
        clear_keypad();
    }
}
<<<<<<< HEAD
pub fn note_input(kind: InputMode) -> bool {
    let mut input = INPUT_MODE.lock().unwrap();
    if input.0 != InputMode::Auto && input.0 != kind {
        return false;
    }
    if input.1 == InputMode::Controller && kind != InputMode::Controller {
        clear_gamepads();
    }
    input.1 = kind;
    true
}
pub fn gamepad_event(id: i32, event: &winit::event::DeviceEvent) -> bool {
    use winit::event::{DeviceEvent, ElementState};
    let activity = {
        let mut devices = GAMEPADS.lock().unwrap();
=======

/// A device of `kind` was used: in `Auto` it takes over. Returns whether it
/// may act (false when the player picked another mode). Leaving the
/// controller lets go of its held buttons.
pub fn note_input(kind: InputMode) -> bool {
    let (accepted, left_controller) = {
        let mut selection = lock(&SELECTION);
        let was = selection.active();
        let accepted = selection.note(kind);
        (
            accepted,
            accepted && was == InputMode::Controller && kind != InputMode::Controller,
        )
    };
    if left_controller {
        clear_gamepads();
    }
    accepted
}

/// A raw event of the controller with Android device id `id`: motion axes
/// and buttons by Android code. Returns whether the event was a controller's
/// (the caller then keeps it from other handlers); a meaningful one also
/// notes the controller as used. A removed device forgets every controller,
/// the platform then lists those still there ([`retain_gamepads`]).
pub fn gamepad_event(id: i32, event: &DeviceEvent) -> bool {
    let activity = {
        let mut devices = lock(&GAMEPADS);
>>>>>>> c666da0c
        match *event {
            DeviceEvent::Motion { axis, value } => devices.axis(id, axis, value),
            DeviceEvent::Button { button, state } => {
                devices.key(id, button, state == ElementState::Pressed)
            }
            DeviceEvent::Removed => {
                devices.clear();
                false
            }
            _ => return false,
        }
    };
    if activity {
        note_input(InputMode::Controller);
    }
    true
}
<<<<<<< HEAD
pub fn retain_gamepads(ids: &[i32]) {
    GAMEPADS.lock().unwrap().retain(ids);
}
pub fn clear_gamepads() {
    GAMEPADS.lock().unwrap().clear();
}
pub fn active_gamepad_id() -> Option<i32> {
    (active_input() == InputMode::Controller)
        .then(|| GAMEPADS.lock().unwrap().active_id())
        .flatten()
}
pub fn gamepad_state() -> crate::gamepad::PadState {
    if active_input() == InputMode::Controller {
        GAMEPADS.lock().unwrap().poll()
    } else {
        crate::gamepad::PadState::default()
    }
}
static ATLAS_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(16384);
/// The launcher opens the adapter before the resource worker builds the game atlas.
pub fn configure_atlas_limit(limit: u32) {
    ATLAS_LIMIT.store(limit, Ordering::Relaxed);
}
pub fn atlas_limit() -> u32 {
    ATLAS_LIMIT.load(Ordering::Relaxed)
}
// Zero preserves the engine's automatic/manual worker selection.
static WORKER_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn configure_worker_limit(limit: u32) {
    WORKER_LIMIT.store(limit.min(64), Ordering::Relaxed);
}
pub fn limit_workers(requested: usize) -> usize {
    worker_limit(requested, WORKER_LIMIT.load(Ordering::Relaxed))
}
fn worker_limit(requested: usize, limit: u32) -> usize {
    if limit == 0 {
        requested.max(1)
    } else {
        requested.max(1).min(limit as usize)
    }
}
#[cfg(test)]
mod worker_limit_tests {
    #[test]
    fn ceiling_never_increases_the_existing_pool() {
        assert_eq!(super::worker_limit(6, 0), 6);
        assert_eq!(super::worker_limit(6, 2), 2);
        assert_eq!(super::worker_limit(2, 6), 2);
        assert_eq!(super::worker_limit(0, 0), 1);
    }
}
static GPU_BATCHING: AtomicBool = AtomicBool::new(false);
static KEYPAD_ENABLED: AtomicBool = AtomicBool::new(false);
static KEYPAD: std::sync::LazyLock<std::sync::Mutex<crate::keypad::Keypad>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(crate::keypad::Keypad::default()));
pub fn configure_keypad_settings(settings: &crate::keypad::Settings) {
    KEYPAD.lock().unwrap().configure(settings);
    KEYPAD_ENABLED.store(settings.enabled, Ordering::Relaxed);
}
=======

/// Forget the controllers that are no longer connected.
pub fn retain_gamepads(ids: &[i32]) {
    lock(&GAMEPADS).retain(ids);
}

/// Let go of every controller's held input.
pub fn clear_gamepads() {
    lock(&GAMEPADS).clear();
}

/// The Android device id of the controller in charge (for its rumble), if a
/// controller is the active input.
pub fn active_gamepad_id() -> Option<i32> {
    if active_input() != InputMode::Controller {
        return None;
    }
    lock(&GAMEPADS).active_id()
}

/// The controller in charge as a pad, once per frame; nothing while another
/// device is the active input.
pub fn gamepad_state() -> PadState {
    if active_input() != InputMode::Controller {
        return PadState::default();
    }
    lock(&GAMEPADS).poll()
}

/// Use this keypad profile, on or off as it says.
pub fn configure_keypad_settings(settings: &Settings) {
    lock(&KEYPAD).configure(settings);
    KEYPAD_ENABLED.store(settings.enabled, Ordering::Relaxed);
}

/// Turn the keypad profile on or off, letting go of its held keys.
>>>>>>> c666da0c
pub fn configure_keypad(enabled: bool) {
    KEYPAD_ENABLED.store(enabled, Ordering::Relaxed);
    clear_keypad();
}
<<<<<<< HEAD
pub fn keypad_enabled() -> bool {
    KEYPAD_ENABLED.load(Ordering::Relaxed)
}
pub fn keypad_key(key: winit::keyboard::KeyCode, down: bool) -> bool {
    keypad_enabled()
        && KEYPAD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .key(key, down)
}
pub fn clear_keypad() {
    KEYPAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}
pub fn keypad_state() -> crate::gamepad::PadState {
    KEYPAD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .poll()
}
static OPEN_GL: AtomicBool = AtomicBool::new(false);
static PREFER_VULKAN: AtomicBool = AtomicBool::new(false);
pub fn configure_graphics(open_gl: bool) {
    OPEN_GL.store(open_gl, Ordering::Relaxed);
    PREFER_VULKAN.store(!open_gl, Ordering::Relaxed);
}
pub fn set_prefer_vulkan(prefer: bool) {
    PREFER_VULKAN.store(prefer, Ordering::Relaxed);
    if prefer {
        OPEN_GL.store(false, Ordering::Relaxed);
    }
}
pub fn graphics_api() -> crate::graphics::GraphicsApi {
    if OPEN_GL.load(Ordering::Relaxed) {
        crate::graphics::GraphicsApi::OpenGl
    } else if PREFER_VULKAN.load(Ordering::Relaxed) {
        crate::graphics::GraphicsApi::Vulkan
    } else {
        // Prefer Vulkan, but preserve the same GLES fallback as the launcher
        // when the device has no Vulkan adapter (notably older ARMv7 GPUs).
        crate::graphics::GraphicsApi::Auto
    }
}
pub fn configure_gpu(batching: bool) {
    GPU_BATCHING.store(batching, Ordering::Relaxed);
}
pub fn gpu_batching() -> bool {
    GPU_BATCHING.load(Ordering::Relaxed)
}
pub fn compatibility() -> bool {
    cfg!(target_os = "android") && !GPU_BATCHING.load(Ordering::Relaxed)
}

pub use crate::clipboard::{ClipboardHooks, clipboard_get, clipboard_set, install_clipboard};

static RETURN_TO_LAUNCHER: AtomicBool = AtomicBool::new(false);
pub fn return_to_launcher() {
    RETURN_TO_LAUNCHER.store(true, Ordering::Release);
}
pub fn take_launcher_return() -> bool {
    RETURN_TO_LAUNCHER.swap(false, Ordering::AcqRel)
}

#[cfg(test)]
mod input_tests {
    use super::*;
    #[test]
    fn explicit_modes_reject_other_devices_and_auto_follows_activity() {
        configure_input(InputMode::Touch);
        assert!(!note_input(InputMode::Controller));
        assert_eq!(active_input(), InputMode::Touch);
        gamepad_event(
            2,
            &winit::event::DeviceEvent::Button {
                button: 96,
                state: winit::event::ElementState::Pressed,
            },
        );
        assert_eq!(gamepad_state(), crate::gamepad::PadState::default());
        configure_input(InputMode::Controller);
        assert!(!note_input(InputMode::Touch));
        configure_input(InputMode::Auto);
        assert!(note_input(InputMode::KeyboardMouse));
        assert_eq!(active_input(), InputMode::KeyboardMouse);
        gamepad_event(
            2,
            &winit::event::DeviceEvent::Motion {
                axis: 0,
                value: 0.05,
            },
        );
        assert_eq!(active_input(), InputMode::KeyboardMouse);
        gamepad_event(
            2,
            &winit::event::DeviceEvent::Motion {
                axis: 0,
                value: 1.0,
            },
        );
        assert_eq!(active_input(), InputMode::Controller);
        assert!(note_input(InputMode::Touch));
        assert_eq!(gamepad_state(), crate::gamepad::PadState::default());
        clear_gamepads();
        configure_input(InputMode::Auto);
    }
}

// Disposable decoded-audio and empty mesh buffers only, not total RAM/VRAM.
static CACHE_BUDGET_MIB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DEVICE_MEMORY_MIB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Default disposable cache budget (MiB) when neither an override nor device RAM is known.
pub const DEFAULT_CACHE_BUDGET_MIB: u32 = 80;
/// Absolute upper bound on disposable cache memory (MiB).
pub const MAX_CACHE_BUDGET_MIB: u32 = 1024;
/// Upper bound on retained empty chunk-section mesh staging buffers (MiB).
/// `MeshPool` retains at most 128 recycled `SectionMesh` buffers (~192–384 KiB each),
/// so capping the mesh share at 48 MiB prevents allocator thrashing during walking
/// without starving decoded audio on larger explicit overrides.
pub const MAX_MESH_CACHE_BUDGET_MIB: u32 = 48;
/// 4 GB class RAM threshold (e.g. 4096 MiB / Helio G85) for automatic cache budgeting.
const LOW_RAM_THRESHOLD_MIB: u32 = 4608;

pub fn configure_device_memory_mib(mib: u32) {
    DEVICE_MEMORY_MIB.store(mib, Ordering::Relaxed);
}
pub fn device_memory_mib() -> u32 {
    DEVICE_MEMORY_MIB.load(Ordering::Relaxed)
}
/// Parses `MemTotal:` from `/proc/meminfo` text and returns physical RAM in MiB.
pub fn parse_meminfo_total_mib(meminfo: &str) -> Option<u32> {
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kib: u64 = rest.split_whitespace().next()?.parse().ok()?;
            if kib == 0 {
                return None;
            }
            return Some((kib / 1024).min(u64::from(u32::MAX)) as u32);
        }
    }
    None
}
/// Detects physical device RAM from `/proc/meminfo` when not already configured
/// and records it for memory-class cache budgeting.
pub fn detect_and_configure_device_memory_mib() -> u32 {
    let current = DEVICE_MEMORY_MIB.load(Ordering::Relaxed);
    if current != 0 {
        return current;
    }
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo")
        && let Some(mib) = parse_meminfo_total_mib(&meminfo)
    {
        DEVICE_MEMORY_MIB.store(mib, Ordering::Relaxed);
        return mib;
    }
    0
}
/// Recommends a safe disposable cache ceiling based on physical device RAM.
pub fn recommended_cache_budget_mib(total_ram_mib: u32) -> u32 {
    if total_ram_mib == 0 {
        DEFAULT_CACHE_BUDGET_MIB
    } else if total_ram_mib <= 3072 {
        32
    } else if total_ram_mib <= LOW_RAM_THRESHOLD_MIB {
        48
    } else if total_ram_mib <= 6656 {
        64
    } else {
        DEFAULT_CACHE_BUDGET_MIB
    }
}
/// Hard safety ceiling for explicit cache-budget overrides based on physical RAM,
/// preventing an over-provisioned config from triggering Android LMK kills.
pub fn max_safe_cache_budget_mib(total_ram_mib: u32) -> u32 {
    if total_ram_mib == 0 {
        MAX_CACHE_BUDGET_MIB
    } else {
        (total_ram_mib / 8).clamp(32, MAX_CACHE_BUDGET_MIB)
    }
}
/// Resolves the effective disposable cache budget (MiB) from an optional user override
/// (`0` = automatic) and detected physical device RAM (`0` = unknown).
pub fn effective_cache_budget_mib(configured_mib: u32, device_ram_mib: u32) -> u32 {
    if configured_mib == 0 {
        recommended_cache_budget_mib(device_ram_mib)
    } else {
        configured_mib.min(max_safe_cache_budget_mib(device_ram_mib))
    }
}
pub fn configure_cache_budget(mib: u32) {
    CACHE_BUDGET_MIB.store(mib.min(MAX_CACHE_BUDGET_MIB), Ordering::Relaxed);
}
pub fn cache_budget_overridden() -> bool {
    // Only true when the user explicitly configured a manual cache budget override.
    // Automatic low-RAM budgeting still enforces `sound_cache_budget()` via LRU eviction
    // without triggering strict single-entry drops that cause synchronous OGG re-decodes.
    CACHE_BUDGET_MIB.load(Ordering::Relaxed) != 0
}
pub fn mesh_cache_budget() -> usize {
    cache_budgets_for_device(
        CACHE_BUDGET_MIB.load(Ordering::Relaxed),
        DEVICE_MEMORY_MIB.load(Ordering::Relaxed),
    )
    .0
}
pub fn sound_cache_budget() -> usize {
    cache_budgets_for_device(
        CACHE_BUDGET_MIB.load(Ordering::Relaxed),
        DEVICE_MEMORY_MIB.load(Ordering::Relaxed),
    )
    .1
}
fn cache_budgets_for_device(configured_mib: u32, device_ram_mib: u32) -> (usize, usize) {
    let effective = effective_cache_budget_mib(configured_mib, device_ram_mib);
    let bytes = effective as usize * (1 << 20);
    // Keep the chunk-section mesh staging pool generous (50% of budget up to 48 MiB)
    // so walking across chunk borders never evicts and re-allocates active SectionMesh
    // buffers on the Android heap (e.g. 24 MiB mesh + 24 MiB sound on 4 GB devices),
    // while trimming decoded audio separately without starving active terrain meshes.
    let max_mesh = MAX_MESH_CACHE_BUDGET_MIB as usize * (1 << 20);
    let mesh = (bytes / 2).min(max_mesh);
    (mesh, bytes - mesh)
}
#[cfg(test)]
fn cache_budgets(mib: u32) -> (usize, usize) {
    cache_budgets_for_device(mib, 0)
}
#[cfg(test)]
mod cache_budget_tests {
    use super::*;
    use std::sync::Mutex;

    static BUDGET_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn default_preserves_existing_sizes_and_custom_total_is_bounded() {
        assert_eq!(cache_budgets(0), (40 << 20, 40 << 20));
        assert_eq!(recommended_cache_budget_mib(2048), 32);
        assert_eq!(recommended_cache_budget_mib(4096), 48);
        assert_eq!(recommended_cache_budget_mib(6144), 64);
        assert_eq!(recommended_cache_budget_mib(8192), 80);
        for mib in [1, 16, 32, 64, 128, 1024] {
            let (mesh, sound) = cache_budgets(mib);
            assert_eq!(mesh + sound, mib as usize * (1 << 20));
            assert!(mesh <= (MAX_MESH_CACHE_BUDGET_MIB as usize) << 20);
        }
    }

    #[test]
    fn auto_budget_scales_by_device_memory_class_and_caps_oversized_overrides() {
        // Automatic mode (configured = 0) scales down for low-RAM classes while
        // protecting terrain mesh staging capacity (16–40 MiB).
        assert_eq!(effective_cache_budget_mib(0, 0), 80);
        assert_eq!(effective_cache_budget_mib(0, 2048), 32);
        assert_eq!(effective_cache_budget_mib(0, 3072), 32);
        assert_eq!(effective_cache_budget_mib(0, 4096), 48);
        assert_eq!(effective_cache_budget_mib(0, 6144), 64);
        assert_eq!(effective_cache_budget_mib(0, 8192), 80);

        // Explicit overrides respect per-device safety ceiling (1/8th RAM, clamped [32, 1024]).
        assert_eq!(effective_cache_budget_mib(1024, 2048), 256);
        assert_eq!(effective_cache_budget_mib(1024, 3072), 384);
        assert_eq!(effective_cache_budget_mib(1024, 4096), 512);
        assert_eq!(effective_cache_budget_mib(1024, 8192), 1024);
        assert_eq!(effective_cache_budget_mib(64, 4096), 64);

        // 4 GB (Helio G85): 24 MiB mesh + 24 MiB sound prevents mesh pool thrashing.
        let (mesh_4g, sound_4g) = cache_budgets_for_device(0, 4096);
        assert_eq!(mesh_4g, 24 << 20);
        assert_eq!(sound_4g, 24 << 20);
        assert_eq!(mesh_4g + sound_4g, 48 << 20);

        // 3 GB: 16 MiB mesh + 16 MiB sound keeps v1.0.1 mesh capacity intact.
        assert_eq!(cache_budgets_for_device(0, 3072), (16 << 20, 16 << 20));
        // 6 GB: 32 MiB mesh + 32 MiB sound.
        assert_eq!(cache_budgets_for_device(0, 6144), (32 << 20, 32 << 20));
        // 8 GB+: 40 MiB mesh + 40 MiB sound.
        assert_eq!(cache_budgets_for_device(0, 8192), (40 << 20, 40 << 20));
        // Large override caps mesh share at 48 MiB and gives remaining headroom to sound.
        assert_eq!(cache_budgets_for_device(128, 8192), (48 << 20, 80 << 20));
    }

    #[test]
    fn meminfo_parser_extracts_total_mib_safely() {
        let sample = "MemTotal:        3891200 kB\nMemFree:          123456 kB\n";
        assert_eq!(parse_meminfo_total_mib(sample), Some(3800));
        assert_eq!(parse_meminfo_total_mib("MemTotal: 0 kB\n"), None);
        assert_eq!(parse_meminfo_total_mib("MemFree: 1024 kB\n"), None);
        assert_eq!(parse_meminfo_total_mib(""), None);
    }

    #[test]
    fn runtime_atomics_apply_device_memory_tier_without_forced_audio_strict_eviction() {
        let _guard = BUDGET_TEST_LOCK.lock().unwrap();
        configure_cache_budget(0);
        configure_device_memory_mib(0);
        assert!(!cache_budget_overridden());
        assert_eq!(mesh_cache_budget(), 40 << 20);
        assert_eq!(sound_cache_budget(), 40 << 20);

        // 4 GB class device under automatic mode uses 24 MiB mesh + 24 MiB sound
        // without forcing strict single-entry audio eviction.
        configure_device_memory_mib(4096);
        assert!(!cache_budget_overridden());
        assert_eq!(mesh_cache_budget(), 24 << 20);
        assert_eq!(sound_cache_budget(), 24 << 20);

        // 8 GB class device under automatic mode uses 40 MiB mesh + 40 MiB sound.
        configure_device_memory_mib(8192);
        assert!(!cache_budget_overridden());
        assert_eq!(mesh_cache_budget(), 40 << 20);
        assert_eq!(sound_cache_budget(), 40 << 20);

        // Explicit override sets overridden flag and obeys device ceiling.
        configure_device_memory_mib(3072);
        configure_cache_budget(1024);
        assert!(cache_budget_overridden());
        assert_eq!(mesh_cache_budget(), 48 << 20);
        assert_eq!(sound_cache_budget(), 336 << 20);
        assert_eq!(mesh_cache_budget() + sound_cache_budget(), 384 << 20);

        // Restore clean defaults for any subsequent tests.
        configure_cache_budget(0);
        configure_device_memory_mib(0);
    }
}
=======

pub fn keypad_enabled() -> bool {
    KEYPAD_ENABLED.load(Ordering::Relaxed)
}

/// A key event for the keypad profile. Returns true when the profile is on
/// and the key is one of its own (the caller keeps it from the game's
/// keyboard input).
pub fn keypad_key(key: KeyCode, down: bool) -> bool {
    keypad_enabled() && lock(&KEYPAD).key(key, down)
}

/// Let go of every key the keypad profile holds.
pub fn clear_keypad() {
    lock(&KEYPAD).clear();
}

/// The keypad profile's held actions as a pad, once per frame.
pub fn keypad_state() -> PadState {
    lock(&KEYPAD).poll()
}

/// The keypad profile and the controller in charge together, once per frame:
/// what the game's controller path reads on Android.
pub fn pad_state() -> PadState {
    keypad_state().merge(&gamepad_state())
}

#[cfg(test)]
mod tests;
>>>>>>> c666da0c
