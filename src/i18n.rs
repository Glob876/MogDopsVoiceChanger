use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Ru,
    En,
}

impl Language {
    pub fn short_label(self) -> &'static str {
        match self {
            Language::Ru => "RU",
            Language::En => "EN",
        }
    }
}

#[inline]
pub fn tr<'a>(lang: Language, ru: &'a str, en: &'a str) -> &'a str {
    match lang {
        Language::Ru => ru,
        Language::En => en,
    }
}

/// Возвращает отображаемое имя встроенного пресета на выбранном языке.
/// Для пользовательских пресетов возвращает исходное имя без изменений.
pub fn preset_display_name(lang: Language, internal_name: &str, builtin: bool) -> String {
    if !builtin || lang == Language::Ru {
        return internal_name.to_string();
    }

    let translated = match internal_name {
        "Чистый" => "Clean",
        "Низкий / Бас" => "Deep / Bass",
        "Демон" => "Demon",
        "Бурундук" => "Chipmunk",
        "Робот" => "Robot",
        "Рация" => "Radio",
        "Мегафон" => "Megaphone",
        "Телефон" => "Telephone",
        "Пещера" => "Cave",
        "Киборг" => "Cyborg",
        other => other,
    };
    translated.to_string()
}
