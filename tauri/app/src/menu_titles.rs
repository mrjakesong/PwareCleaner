//! The titles of the system's menu items in the language of the window: macOS translates the
//! menus SwiftUI builds (Edit, Window, Cut, Hide PwareCleaner…) from its MainMenu.loctable,
//! one dictionary per language. The menu bar of this app is built in the window, so it takes
//! them from the same table.

use std::collections::HashMap;

const TABLE: &str = "/System/Library/Frameworks/SwiftUI.framework/Resources/MainMenu.loctable";

/// The key of `languages` for a language of the window ("fr", "pt-PT", "zh-Hans"…):
/// the same name ("-" or "_"), then the Chinese scripts by region, then the base language.
fn pick<'a>(language: &str, languages: &'a [String]) -> Option<&'a String> {
    let wanted = language.replace('-', "_").to_lowercase();
    let find = |name: &str| languages.iter().find(|l| l.to_lowercase() == name);
    let script = match wanted.as_str() {
        "zh_hans" => Some("zh_cn"),
        "zh_hant" => Some("zh_tw"),
        _ => None,
    };
    let base = wanted.split('_').next().unwrap_or_default().to_string();
    find(&wanted)
        .or_else(|| script.and_then(find))
        .or_else(|| find(&base))
        .or_else(|| languages.iter().find(|l| l.to_lowercase().starts_with(&format!("{base}_"))))
}

fn titles_from(table: &plist::Dictionary, language: &str) -> HashMap<String, String> {
    let languages: Vec<String> = table.keys().cloned().collect();
    let Some(chosen) = pick(language, &languages) else { return HashMap::new() };
    table
        .get(chosen)
        .and_then(plist::Value::as_dictionary)
        .map(|titles| titles.iter().filter_map(|(k, v)| v.as_string().map(|v| (k.clone(), v.to_string()))).collect())
        .unwrap_or_default()
}

/// English title → title in `language`; empty when the table cannot be read.
#[tauri::command]
pub fn system_menu_titles(language: String) -> HashMap<String, String> {
    match plist::Value::from_file(TABLE) {
        Ok(plist::Value::Dictionary(table)) => titles_from(&table, &language),
        _ => HashMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_language_finds_its_table() {
        let languages = names(&["en", "en_GB", "fr", "fr_CA", "pt_BR", "pt_PT", "zh_CN", "zh_TW", "zh_HK"]);
        assert_eq!(pick("fr", &languages).unwrap(), "fr");
        assert_eq!(pick("pt-PT", &languages).unwrap(), "pt_PT");
        assert_eq!(pick("zh-Hans", &languages).unwrap(), "zh_CN");
        assert_eq!(pick("zh-Hant", &languages).unwrap(), "zh_TW");
        assert_eq!(pick("en", &languages).unwrap(), "en");
        assert!(pick("xx", &languages).is_none());
        assert_eq!(pick("pt", &names(&["pt_BR"])).unwrap(), "pt_BR");
    }

    #[test]
    fn titles_come_from_the_dictionary_of_the_language() {
        let mut fr = plist::Dictionary::new();
        fr.insert("Edit".into(), plist::Value::String("Édition".into()));
        let mut table = plist::Dictionary::new();
        table.insert("fr".into(), plist::Value::Dictionary(fr));
        assert_eq!(titles_from(&table, "fr").get("Edit").map(String::as_str), Some("Édition"));
        assert!(titles_from(&table, "de").is_empty());
    }
}
