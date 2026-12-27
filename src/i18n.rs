use crate::prefs::Language;

/// Bilingual string helper mirroring TypeDown's `t(zh, en)`.
#[inline]
pub fn t(lang: Language, zh: &'static str, en: &'static str) -> &'static str {
    match lang {
        Language::Zh => zh,
        Language::En => en,
    }
}
