//! Small system calls the rest of the app needs, on macOS.

use std::path::{Path, PathBuf};
use std::process::Command;


/// No native handle is needed on macOS.
pub fn window_handle(_cc: &eframe::CreationContext<'_>) -> Option<isize> {
    None
}

pub fn set_taskbar_button(_window: isize, _visible: bool) {}

pub fn exclude_from_capture(_window: isize, _exclude: bool) {}

/// CPU time used by this process so far, in 100 ns units.
pub fn process_cpu_time() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
        return None;
    }
    let usage = unsafe { usage.assume_init() };
    let micros = |t: libc::timeval| t.tv_sec as u64 * 1_000_000 + t.tv_usec as u64;
    Some((micros(usage.ru_utime) + micros(usage.ru_stime)) * 10)
}

/// The space free for OBS Micro on the disk of `dir`, a folder that exists, in bytes. None where
/// the system does not tell, as a portal's folder may not.
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut info = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(c_path.as_ptr(), info.as_mut_ptr()) } != 0 {
        return None;
    }
    let info = unsafe { info.assume_init() };
    // The field types differ between systems.
    #[allow(clippy::unnecessary_cast)]
    (info.f_blocks > 0).then(|| info.f_bavail as u64 * info.f_frsize as u64)
}

/// The local date and time: year, month, day, hour, minute, second.
pub fn local_time() -> [u32; 6] {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut t = std::mem::MaybeUninit::<libc::tm>::zeroed();
    if unsafe { libc::localtime_r(&now, t.as_mut_ptr()) }.is_null() {
        return [1970, 1, 1, 0, 0, 0];
    }
    let t = unsafe { t.assume_init() };
    [t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec].map(|v| v.max(0) as u32)
}

/// The interface keeps its bundled font.
pub fn ui_fonts() -> Option<[(eframe::egui::epaint::text::Blob, u32); 2]> {
    None
}

/// Files are written where the user chose: nothing is lost when OBS Micro closes.
pub fn volatile(_path: &Path) -> bool {
    false
}

/// On Windows, a notice kept out of captures. Nothing here: a notification would end up in the
/// recording.
pub fn flash(_text: &str, _on: bool) {}

/// Shows `text` in a notification, on its own thread.
pub fn notify(text: &str) {
    if cfg!(test) {
        return;
    }
    let script = format!("display notification {} with title \"OBS Micro\"", applescript_text(text));
    std::thread::spawn(move || {
        let _ = Command::new("osascript").arg("-e").arg(script).output();
    });
}

/// `text` as an AppleScript string.
fn applescript_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Opens `dir` in the Finder.
pub fn open_folder(dir: &Path) {
    let _ = Command::new("open").arg(dir).spawn().map(reap);
}

/// Opens the folder that holds `file` in the Finder, with the file selected.
pub fn show_in_folder(file: &Path) {
    let _ = Command::new("open").arg("-R").arg(file).spawn().map(reap);
}

/// Opens a web page in the default browser.
pub fn open_url(url: &str) {
    let _ = Command::new("open").arg(url).spawn().map(reap);
}

/// The macOS version, the Mac's model and its chip, for a bug report, such as
/// "macOS 26.1, Mac16,12, Apple M4".
pub fn system_name() -> String {
    let read = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).output().ok()?;
        Some(String::from_utf8(out.stdout).ok()?.trim().to_owned()).filter(|text| !text.is_empty())
    };
    let mut parts = vec![read("/usr/bin/sw_vers", &["-productVersion"]).map_or_else(|| "macOS".to_owned(), |v| format!("macOS {v}"))];
    parts.extend(read("/usr/sbin/sysctl", &["-n", "hw.model"]));
    parts.extend(read("/usr/sbin/sysctl", &["-n", "machdep.cpu.brand_string"]));
    parts.join(", ")
}

/// Waits for a helper on a thread of its own, so it does not stay a zombie.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || child.wait());
}

/// Paths are shown as they are.
pub fn display_path(path: &Path) -> PathBuf {
    path.to_owned()
}

/// macOS programs keep their terminal; nothing to do.
pub fn attach_console() {}

pub fn http_get(_url: &str) -> Result<String, String> {
    Err(super::not_yet())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_text_cannot_end_the_script_string() {
        assert_eq!(applescript_text(r#"say "hi" \ bye"#), r#""say \"hi\" \\ bye""#);
    }

    #[test]
    fn the_local_time_is_a_date() {
        let [year, month, day, hour, minute, second] = local_time();
        assert!(year >= 2024 && (1..=12).contains(&month) && (1..=31).contains(&day));
        assert!(hour < 24 && minute < 60 && second < 61);
    }
}
