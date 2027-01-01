//! Español e inglés. Cada texto lleva los dos juntos, donde se usa: `tr("sí", "yes")`, o
//! `t!("{n} equipos", "{n} devices")` si lleva datos. Así no puede faltar una traducción.

use std::sync::atomic::{AtomicBool, Ordering};

/// Sin elegir, español: es lo que esperan las pruebas.
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn tr(es: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { es }
}

/// Como `format!`, con el texto en español y en inglés.
#[macro_export]
macro_rules! t {
    ($es:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::idioma::english() { format!($en $(, $($arg)*)?) } else { format!($es $(, $($arg)*)?) }
    };
}

/// El del sistema: en español para quien lo tiene en español o en otra lengua de España; para los demás, inglés.
pub fn system_is_english() -> bool {
    let var = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
    let locale = var("LC_ALL").or_else(|| var("LC_MESSAGES")).or_else(|| var("LANG")).unwrap_or_default();
    is_english(&locale, &var("LANGUAGE").unwrap_or_default())
}

/// Como gettext: `LANGUAGE` manda, salvo con la configuración «C».
fn is_english(locale: &str, language: &str) -> bool {
    let plain = ["", "C", "POSIX"].contains(&locale.split('.').next().unwrap_or_default());
    let first = language.split(':').next().filter(|l| !plain && !l.is_empty()).unwrap_or(locale);
    let code = first.split(['_', '.', '@', '-']).next().unwrap_or_default();
    !["es", "ca", "gl", "eu", "ast", "an"].contains(&code)
}

#[cfg(test)]
mod tests {
    use super::is_english;

    #[test]
    fn language_follows_the_system() {
        for (locale, language) in [("es_ES.UTF-8", ""), ("es_MX.UTF-8", ""), ("ca_ES.UTF-8", ""), ("en_US.UTF-8", "es:en"), ("es", "")] {
            assert!(!is_english(locale, language), "{locale} {language}");
        }
        for (locale, language) in [("en_US.UTF-8", ""), ("de_DE.UTF-8", ""), ("es_ES.UTF-8", "en_GB:es"), ("C.UTF-8", "es"), ("", "")] {
            assert!(is_english(locale, language), "{locale} {language}");
        }
    }
}
