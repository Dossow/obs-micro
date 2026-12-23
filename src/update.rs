//! Detección de modo instalado vs. portable (100 % desconectado, sin red ni actualizaciones).

use std::path::Path;

/// Devuelve `true` si este ejecutable está ubicado en `%LOCALAPPDATA%\Programs\obs-micro`.
pub fn installed() -> bool {
    match (std::env::current_exe(), std::env::var_os("LOCALAPPDATA")) {
        (Ok(exe), Some(local)) => is_installed(&exe, Path::new(&local)),
        _ => false,
    }
}

fn is_installed(exe: &Path, local_app_data: &Path) -> bool {
    let folder = local_app_data.join("Programs").join("obs-micro");
    exe.parent().is_some_and(|dir| dir.as_os_str().eq_ignore_ascii_case(folder.as_os_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_copies_are_told_apart_from_portable_ones() {
        let local = Path::new("Users").join("Ana").join("AppData").join("Local");
        let under = |parts: &[&str]| parts.iter().fold(local.clone(), |path, part| path.join(part));
        assert!(is_installed(&under(&["Programs", "obs-micro", "obs-micro.exe"]), &local));
        assert!(is_installed(&under(&["programs", "OBS-MICRO", "obs-micro.exe"]), &local), "Windows paths ignore case");
        assert!(!is_installed(&under(&["Programs", "obs-micro", "sub", "obs-micro.exe"]), &local));
        assert!(!is_installed(&Path::new("Users").join("Ana").join("Downloads").join("obs-micro.exe"), &local));
    }
}
