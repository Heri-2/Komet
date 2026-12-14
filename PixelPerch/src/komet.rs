//! Komet, the Start menu: a program of its own, in its own window and with
//! its own settings. PixelPerch starts it when `komet.enabled` is on, opens
//! it from the dock's Start button, and lets it go when the option goes off
//! or the app ends.
//!
//! The two talk over registered window messages, which every process knows
//! by name: `PixelPerchKometOpen` asks for the launcher, and
//! `PixelPerchKometTaskbar` says the launcher opened, so the dock comes out
//! with it as it does with Windows' own Start menu.

use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, PostMessageW, RegisterWindowMessageW};
use windows::core::{PCWSTR, w};

use crate::config::KometCfg;
use crate::log;

/// Asks Komet's launcher to show (Komet's own name for it).
const OPEN: PCWSTR = w!("PixelPerchKometOpen");
/// What Komet sends when its launcher opened.
const OPENED: PCWSTR = w!("PixelPerchKometTaskbar");
/// Its program, beside PixelPerch's own.
pub const EXE: &str = "komet.exe";
/// The program the build found and carried (`build.rs`); empty when it found
/// none, and then the option waits for a `komet.exe` put beside the app.
pub const EMBEDDED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/komet.exe"));

/// The copy PixelPerch started, while it runs.
static CHILD: Mutex<Option<Child>> = Mutex::new(None);
/// Its program: `komet.path`, or none for the one beside PixelPerch.
static PROGRAM: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Whether `komet.enabled` is on, for the dock's Start button.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// A lock that doesn't mind a panic having poisoned it: what these hold is
/// only a handle or a path.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts or stops Komet to match the config. Called at the start and
/// whenever config.toml changes.
pub fn apply(cfg: &KometCfg) {
    ENABLED.store(cfg.enabled, Ordering::Relaxed);
    let path = cfg.path.trim();
    *lock(&PROGRAM) = (!path.is_empty()).then(|| PathBuf::from(path));
    if cfg.enabled {
        if !running() {
            start(false);
        }
    } else {
        stop();
    }
}

/// Whether the dock's Start button opens Komet.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The Start button: Komet's launcher when it is on, Windows' menu when not.
pub fn open() {
    if running() {
        // Already there: only its launcher is missing.
        if !broadcast(OPEN) {
            log::debug("komet: the message to open it could not be sent");
        }
    } else {
        start(true);
    }
}

/// The message Komet sends when its launcher opened; 0 when Windows has
/// none (never, in practice).
pub fn opened_message() -> u32 {
    unsafe { RegisterWindowMessageW(OPENED) }
}

/// Ends it with the app: the Start button belongs to a dock that is going.
pub fn stop() {
    let Some(mut child) = lock(&CHILD).take() else { return };
    let _ = child.kill();
    let _ = child.wait();
}

fn running() -> bool {
    let mut child = lock(&CHILD);
    let alive = matches!(child.as_mut().map(Child::try_wait), Some(Ok(None)));
    if !alive {
        *child = None;
    }
    alive
}

/// Where its program is: as `komet.path` says, else beside PixelPerch.
fn program() -> Option<PathBuf> {
    if let Some(path) = lock(&PROGRAM).clone() {
        return present(&path);
    }
    let path = std::env::current_exe().ok()?.parent()?.join(EXE);
    // The setup puts the carried copy there; a run from a download or an
    // unpacked zip has to do it itself.
    if !path.is_file() {
        put_beside(&path);
    }
    present(&path)
}

/// `path` when the program is there, and one line when it isn't.
fn present(path: &std::path::Path) -> Option<PathBuf> {
    if path.is_file() {
        Some(path.to_path_buf())
    } else {
        log::debug(&format!("komet: no program at {}", path.display()));
        None
    }
}

/// Writes the carried program beside the app, when the folder allows it (the
/// Store's copy is read-only).
fn put_beside(path: &std::path::Path) -> bool {
    if EMBEDDED.is_empty() {
        return false;
    }
    std::fs::write(path, EMBEDDED)
        .inspect_err(|e| log::debug(&format!("komet: could not put it at {}: {e}", path.display())))
        .is_ok()
}

/// Runs it, opening its launcher at once when `now` is set.
fn start(now: bool) {
    let Some(program) = program() else { return };
    let mut command = Command::new(&program);
    if now {
        command.arg("--open");
    }
    if let Some(dir) = program.parent() {
        command.current_dir(dir);
    }
    match command.spawn() {
        Ok(child) => {
            // It puts its launcher in front; Windows allows that to a program
            // only if the one that started it says so.
            let _ = unsafe { AllowSetForegroundWindow(child.id()) };
            *lock(&CHILD) = Some(child);
        }
        Err(e) => log::debug(&format!("komet: could not start {}: {e}", program.display())),
    }
}

/// Posts `message` to every window, as Komet listens for it.
fn broadcast(message: PCWSTR) -> bool {
    let id = unsafe { RegisterWindowMessageW(message) };
    if id == 0 {
        return false;
    }
    // HWND_BROADCAST: every top-level window, ours and Komet's alike.
    unsafe { PostMessageW(Some(HWND(0xffff as _)), id, WPARAM(0), LPARAM(0)) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_program_is_komet_beside_pixelperch() {
        let dir = PathBuf::from(r"E:\Apps\PixelPerch");
        assert_eq!(dir.join(EXE), PathBuf::from(r"E:\Apps\PixelPerch\komet.exe"));
        assert!(EXE.ends_with(".exe"));
    }

    #[test]
    fn the_button_follows_the_option() {
        ENABLED.store(true, Ordering::Relaxed);
        assert!(enabled());
        ENABLED.store(false, Ordering::Relaxed);
        assert!(!enabled());
    }

    #[test]
    fn a_program_that_is_not_there_is_never_started() {
        *lock(&PROGRAM) = Some(PathBuf::from(r"Z:\nowhere\komet.exe"));
        assert!(program().is_none());
        *lock(&PROGRAM) = None;
    }
}
