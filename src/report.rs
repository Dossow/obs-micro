//! Enlace a un nuevo informe de error en GitHub, con la versión, el tipo de instalación y el
//! sistema ya rellenados. No envía nada por red: solo abre el formulario en el navegador.

/// Genera la URL del informe de error para esta copia. Solo se invoca al pulsar el enlace.
pub fn bug_report_url() -> String {
    issue_url(env!("CARGO_PKG_VERSION"), install(), &crate::platform::sys::system_name())
}

/// Tipo de instalación indicado en el formulario de incidencias.
fn install() -> &'static str {
    if cfg!(windows) {
        if crate::update::installed() { "Windows installer (MSI)" } else { "Windows portable archive" }
    } else if cfg!(target_os = "linux") && std::path::Path::new("/.flatpak-info").exists() {
        "Linux Flatpak"
    } else {
        "Built from source"
    }
}

fn issue_url(version: &str, install: &str, system: &str) -> String {
    format!(
        "https://github.com/Dossow/obs-micro/issues/new?template=bug_report.yml&version={}&install={}&system={}",
        encode(version),
        encode(install),
        encode(system)
    )
}

/// Codifica `text` como parámetro de consulta URL (porcentaje UTF-8 salvo alfanuméricos y `-._~`).
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_fills_in_the_forms_fields() {
        let url = issue_url("1.0.0", "Windows portable archive", "Windows 11 24H2 (build 26100), Intel UHD + NVIDIA RTX 4060");
        assert_eq!(
            url,
            "https://github.com/Dossow/obs-micro/issues/new?template=bug_report.yml&version=1.0.0\
             &install=Windows%20portable%20archive\
             &system=Windows%2011%2024H2%20%28build%2026100%29%2C%20Intel%20UHD%20%2B%20NVIDIA%20RTX%204060"
        );
        assert_eq!(encode("Ubuntu 24.04 – Ä&="), "Ubuntu%2024.04%20%E2%80%93%20%C3%84%26%3D");
    }

    #[test]
    fn the_form_has_the_fields_and_names_every_install_kind() {
        let form = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/.github/ISSUE_TEMPLATE/bug_report.yml")).unwrap();
        for field in ["version", "install", "system"] {
            let at = form.find(&format!("id: {field}")).unwrap_or_else(|| panic!("{field}"));
            assert!(form[..at].trim_end().ends_with("- type: input"), "{field} is not a text field");
        }
        let names = form.lines().find(|line| line.trim_start().starts_with("description: \"One of:")).unwrap();
        for kind in ["Windows installer (MSI)", "Windows portable archive", "Linux Flatpak", "Built from source"] {
            assert!(names.contains(kind), "{kind}");
        }
        assert!(names.contains(install()));
    }
}
