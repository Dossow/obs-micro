//! Idioma de la interfaz: únicamente inglés (predeterminado) y español.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

/// Idioma activo, almacenado como su discriminante.
static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);

/// Bloqueo para pruebas que cambian el idioma global.
#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Language {
    /// Idiomas disponibles en Ajustes.
    pub const ALL: [Self; 2] = [Self::English, Self::Spanish];

    /// Detecta el idioma desde un locale POSIX (por ejemplo, `es_ES.UTF-8`).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn from_locale(locale: &str) -> Self {
        Self::from_supported_locale(locale).unwrap_or(Self::English)
    }

    /// Devuelve el idioma soportado para un locale dado.
    pub fn from_supported_locale(locale: &str) -> Option<Self> {
        let locale = locale.split(['.', '@']).next().unwrap_or_default();
        let (language, _) = locale.split_once(['_', '-']).unwrap_or((locale, ""));
        match language {
            "en" | "C" | "POSIX" => Some(Self::English),
            "es" => Some(Self::Spanish),
            _ => None,
        }
    }

    /// Detecta el idioma desde un identificador de idioma de Windows.
    #[cfg(test)]
    pub fn from_lang_id(id: u16) -> Self {
        match id & 0x3FF {
            0x0A => Self::Spanish,
            _ => Self::English,
        }
    }

    /// Nombre nativo del idioma para mostrarlo en el selector de Ajustes.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
        }
    }
}

pub fn set(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn current() -> Language {
    let current = CURRENT.load(Ordering::Relaxed);
    Language::ALL.into_iter().find(|&l| l as u8 == current).unwrap_or(Language::English)
}

/// Devuelve el texto en el idioma activo.
pub fn pick(es: &'static str, en: &'static str) -> &'static str {
    match current() {
        Language::Spanish => es,
        Language::English => en,
    }
}

/// `tr!("es", "en")` elige una cadena; con argumentos formatea la elegida.
macro_rules! tr {
    ($es:literal, $en:literal $(,)?) => {
        $crate::i18n::pick($es, $en)
    };
    ($es:literal, $en:literal, $($arg:expr),+ $(,)?) => {
        match $crate::i18n::current() {
            $crate::i18n::Language::Spanish => format!($es, $($arg),+),
            $crate::i18n::Language::English => format!($en, $($arg),+),
        }
    };
}
pub(crate) use tr;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_language_is_english_and_switching_works() {
        let _language = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(Language::default(), Language::English);
        set(Language::English);
        assert_eq!(current(), Language::English);
        assert_eq!(tr!("Hola", "Hello"), "Hello");
        assert_eq!(tr!("Fotogramas {} ({:.1}%)", "Dropped frames {} ({:.1}%)", 12, 3.456), "Dropped frames 12 (3.5%)");
        set(Language::Spanish);
        assert_eq!(current(), Language::Spanish);
        assert_eq!(tr!("Hola", "Hello"), "Hola");
        assert_eq!(tr!("Fotogramas {} ({:.1}%)", "Dropped frames {} ({:.1}%)", 12, 3.456), "Fotogramas 12 (3.5%)");
        set(Language::English);
    }

    #[test]
    fn lang_id_and_locale_map_to_english_or_spanish() {
        assert_eq!(Language::from_lang_id(0x0C0A), Language::Spanish); // es-ES
        assert_eq!(Language::from_lang_id(0x080A), Language::Spanish); // es-MX
        assert_eq!(Language::from_lang_id(0x0409), Language::English); // en-US
        assert_eq!(Language::from_lang_id(0x040C), Language::English); // fr-FR -> English
        for locale in ["es_ES.UTF-8", "es_MX", "es", "es.UTF-8", "es_ES@euro"] {
            assert_eq!(Language::from_locale(locale), Language::Spanish, "{locale}");
        }
        for locale in ["en_US.UTF-8", "C", "POSIX", "", "de_DE.UTF-8", "fr_FR.UTF-8"] {
            assert_eq!(Language::from_locale(locale), Language::English, "{locale}");
        }
    }
}
