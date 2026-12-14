//! Start with Windows: a per-user "Run" entry, and a Startup-folder backup
//! for the times Windows skips the Run entry, or runs it before the desktop
//! is there. The backup is what Komet does, and why: a `.cmd` in the Startup
//! folder waits a few seconds, then starts a `.lnk` beside it. A second copy
//! of the app would find the first one running and leave quietly, so having
//! both costs nothing.

use std::fs;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegDeleteValueW,
    RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{FOLDERID_Startup, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE: PCWSTR = w!("PixelPerch");
/// The argument the backup starts it with: a copy that finds the app running
/// goes away without showing the island.
pub const STARTUP_ARG: &str = "--startup";
/// The backup waits this long before trying: the Run entry usually came
/// first, and a second copy would leave at once anyway. The program's path
/// is in a comment: it is how `Backup::matches` notices the app has moved,
/// and the `.cmd` then gets written again with the link beside it.
fn backup_script(exe: &Path) -> String {
    format!(
        "@echo off\r\n\
         rem PixelPerch sign-in backup. Give the Run entry time to start the app.\r\n\
         rem started: {}\r\n\
         \"%SystemRoot%\\System32\\timeout.exe\" /t 6 /nobreak >nul\r\n\
         if exist \"%~dp0PixelPerch.lnk\" start \"\" \"%~dp0PixelPerch.lnk\"\r\n",
        exe.display()
    )
}

/// The Run value for `exe`: the quoted path (spaces are fine).
pub fn run_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Whether the Run entry must change to match `want` (None = no entry).
pub fn needs_update(current: &Option<String>, want: &Option<String>) -> bool {
    current != want
}

/// Adds or removes the Run entry and the Startup-folder backup, so Windows
/// starts this exe at sign-in. Writes only when they differ, so moving the
/// exe re-points them.
pub fn apply(enabled: bool) -> Result<()> {
    if crate::store::STORE {
        crate::store::start_with_windows(enabled);
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| windows::core::Error::new(windows::core::HRESULT(-1), e.to_string()))?;
    let backup = Backup::new(&crate::config::data_dir());
    // Both ways in, always: a Run entry Windows skipped, or a Startup folder
    // entry the app was too slow for, each covers the other.
    let run = set_run(enabled, &exe);
    let folder = if enabled { backup.install(&exe) } else { backup.remove() };
    match (run, folder) {
        (Err(e), _) | (_, Err(e)) => Err(e),
        _ => Ok(()),
    }
}

/// When the app is removed from this PC.
pub fn remove() -> Result<()> {
    let backup = Backup::new(&crate::config::data_dir());
    let folder = backup.remove();
    let run = if read().is_none() { Ok(()) } else { unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE) }.ok() };
    run.and(folder)
}

fn set_run(enabled: bool, exe: &Path) -> Result<()> {
    let want = enabled.then(|| run_command(exe));
    if !needs_update(&read(), &want) {
        return Ok(());
    }
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, KEY_SET_VALUE | KEY_QUERY_VALUE, &mut key).ok()?;
        let res = match &want {
            Some(cmd) => {
                let wide: Vec<u8> = cmd.encode_utf16().chain([0]).flat_map(|u| u.to_le_bytes()).collect();
                RegSetValueExW(key, VALUE, None, REG_SZ, Some(&wide)).ok()
            }
            None => RegDeleteValueW(key, VALUE).ok(),
        };
        let _ = RegCloseKey(key);
        res
    }
}

fn read() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) };
    if r.is_err() {
        return None;
    }
    let n = (len as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// The Startup-folder backup: a `.cmd` Windows starts at sign-in, and the
/// `.lnk` it starts in turn. Both live in `data\Startup`, so removing the
/// app's data takes them with it; only the one link in Windows' Startup
/// folder is left, and it points at nothing then.
struct Backup {
    /// Windows' own Startup folder entry.
    startup: PathBuf,
    script: PathBuf,
    target: PathBuf,
}

impl Backup {
    fn new(data: &Path) -> Backup {
        let dir = data.join("Startup");
        Backup {
            startup: startup_folder().map(|d| d.join("PixelPerch.cmd")).unwrap_or_default(),
            script: dir.join("PixelPerch.cmd"),
            target: dir.join("PixelPerch.lnk"),
        }
    }

    /// Whether the pieces are in place, ours, and still for `exe`. The
    /// `.cmd` goes by its own folder and names the program only in a
    /// comment, so its text says enough.
    fn matches(&self, exe: &Path) -> bool {
        !self.startup.as_os_str().is_empty()
            && fs::read_to_string(&self.script).is_ok_and(|text| text == backup_script(exe))
            && fs::metadata(&self.target).is_ok_and(|m| m.len() > 0)
            && fs::metadata(&self.startup).is_ok_and(|m| m.len() > 0)
    }

    fn install(&self, exe: &Path) -> Result<()> {
        if self.matches(exe) {
            return Ok(());
        }
        if self.startup.as_os_str().is_empty() {
            return Err(windows::core::Error::new(windows::core::HRESULT(-1), "no Startup folder"));
        }
        if let Some(parent) = self.script.parent() {
            fs::create_dir_all(parent).map_err(io_error)?;
        }
        write_link(&self.target, exe, None)?;
        fs::write(&self.script, backup_script(exe)).map_err(io_error)?;
        write_link(&self.startup, &self.script, Some(exe))
    }

    fn remove(&self) -> Result<()> {
        let target = clear_file(&self.target);
        let script = clear_file(&self.script);
        let startup = if self.startup.as_os_str().is_empty() { Ok(()) } else { clear_file(&self.startup) };
        startup.and(target).and(script)
    }
}

/// Windows' Startup folder for this account.
fn startup_folder() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        path
    }
}

/// A `.lnk` to `path`; `icon` gives it a picture and its description.
fn write_link(link_file: &Path, path: &Path, icon: Option<&Path>) -> Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(path))?;
        if let Some(icon) = icon {
            let _ = link.SetIconLocation(&HSTRING::from(icon), 0);
            let _ = link.SetDescription(&HSTRING::from("PixelPerch - Start with Windows"));
        } else {
            link.SetArguments(&HSTRING::from(STARTUP_ARG))?;
        }
        if let Some(parent) = path.parent() {
            let _ = link.SetWorkingDirectory(&HSTRING::from(parent));
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(link_file), true)
    }
}

fn clear_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other.map(|_| ()).map_err(io_error),
    }
}

fn io_error(error: std::io::Error) -> windows::core::Error {
    windows::core::Error::new(windows::core::HRESULT(-1), error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_command_quotes_the_exe_path() {
        assert_eq!(run_command(Path::new(r"E:\My Apps\pixelperch.exe")), r#""E:\My Apps\pixelperch.exe""#);
    }

    #[test]
    fn needs_update_only_when_entry_differs() {
        let want = Some("\"a\"".to_string());
        assert!(!needs_update(&want, &want));
        assert!(needs_update(&None, &want));
        assert!(needs_update(&Some("\"old\"".into()), &want));
        assert!(needs_update(&want, &None));
        assert!(!needs_update(&None, &None));
    }

    #[test]
    fn the_backup_starts_a_link_beside_it_after_a_wait() {
        let script = backup_script(Path::new(r"E:\Apps\PixelPerch\pixelperch.exe"));
        // By its own folder: the link is beside the script, not at a path.
        assert!(script.contains("%~dp0PixelPerch.lnk"));
        assert!(script.contains("timeout.exe"));
        assert!(script.starts_with("@echo off"));
        // The program's path is a comment, so a move rewrites the backup.
        assert!(script.contains(r"rem started: E:\Apps\PixelPerch\pixelperch.exe"));
        assert_ne!(script, backup_script(Path::new(r"D:\Elsewhere\pixelperch.exe")));
    }

    #[test]
    fn the_backup_lives_in_the_data_folder_and_windows_starts_the_script() {
        let backup = Backup::new(Path::new(r"E:\Apps\PixelPerch\data"));
        assert_eq!(backup.script, PathBuf::from(r"E:\Apps\PixelPerch\data\Startup\PixelPerch.cmd"));
        assert_eq!(backup.target, PathBuf::from(r"E:\Apps\PixelPerch\data\Startup\PixelPerch.lnk"));
        assert!(backup.startup.ends_with("PixelPerch.cmd"));
        // Nothing is in place in a folder that was never written.
        assert!(!backup.matches(Path::new(r"E:\Apps\PixelPerch\pixelperch.exe")));
    }
}
