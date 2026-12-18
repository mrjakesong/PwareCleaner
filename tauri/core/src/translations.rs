//! Translations of an app no one here reads (port of `findAvailableLanguages` and
//! `pruneLanguages` of PwareCleaner/Logic/Logic.swift): the .lproj folders of languages that
//! are not among the user's preferred languages, which "Remove unused languages during lipo"
//! moves to the Trash.

use std::collections::BTreeMap;

/// The language code of a .lproj folder name: "fr", "pt_BR" as "pt-BR", the old names of
/// NeXT (English, French…) as their code. The Swift app compared the first two letters, so
/// "French.lproj" ("Fr") was never the French of a French user and was removed.
pub fn language_code(folder_name: &str) -> Option<String> {
    let name = folder_name.strip_suffix(".lproj")?;
    let legacy = match name {
        "English" => Some("en"),
        "French" => Some("fr"),
        "German" => Some("de"),
        "Japanese" => Some("ja"),
        "Spanish" => Some("es"),
        "Italian" => Some("it"),
        "Dutch" => Some("nl"),
        _ => None,
    };
    Some(legacy.map(str::to_string).unwrap_or_else(|| name.replace('_', "-")))
}

fn parts(code: &str) -> Vec<String> {
    code.split('-').map(str::to_lowercase).collect()
}

/// A language the user reads: one of the preferred ones, a shorter form of one ("zh-Hans" or
/// "zh" for "zh-Hans-CN", "fr" for "fr-FR"), the same language with the same region written
/// without its script ("zh-CN" for "zh-Hans-CN"), or any variant of a language preferred
/// without region ("en-GB" when "en" is preferred). The Swift app removed "zh-Hans",
/// "zh_CN" and "pt_BR" for the users of those languages.
pub fn is_preferred(code: &str, preferred: &[String]) -> bool {
    let language = parts(code);
    preferred.iter().any(|p| {
        let wanted = parts(p);
        if language.is_empty() || wanted.is_empty() || language[0] != wanted[0] {
            return false;
        }
        wanted.len() == 1 || wanted.starts_with(&language) || (language.len() == 2 && wanted.last() == language.last())
    })
}

/// A language of an app, for "Choose Languages..." (`LanguageInfo`): its code, whether the
/// user reads it, and its .lproj folders.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Language {
    pub code: String,
    pub preferred: bool,
    pub folders: Vec<String>,
}

/// The languages of an app from its .lproj folders (Base.lproj never), by code.
pub fn languages(folders: &[String], preferred: &[String]) -> Vec<Language> {
    let mut by_language: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for folder in folders {
        let name = folder.rsplit('/').next().unwrap_or(folder);
        if let Some(code) = language_code(name).filter(|c| c != "Base") {
            by_language.entry(code).or_default().push(folder.clone());
        }
    }
    by_language
        .into_iter()
        .map(|(code, mut folders)| {
            folders.sort();
            Language { preferred: is_preferred(&code, preferred), code, folders }
        })
        .collect()
}

/// The .lproj folders to remove, from all those of an app (Base.lproj never): those of
/// languages not read. When none is read, English is kept; never all of them.
pub fn folders_to_remove(folders: &[String], preferred: &[String]) -> Vec<String> {
    let mut by_language: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for folder in folders {
        let name = folder.rsplit('/').next().unwrap_or(folder);
        if let Some(code) = language_code(name).filter(|c| c != "Base") {
            by_language.entry(code).or_default().push(folder.clone());
        }
    }
    if by_language.is_empty() {
        return Vec::new();
    }
    let english = |code: &str| parts(code)[0] == "en";
    let any_read = by_language.keys().any(|c| is_preferred(c, preferred));
    let mut removed: Vec<&String> = by_language
        .keys()
        .filter(|c| if any_read { !is_preferred(c, preferred) } else { !english(c) })
        .collect();
    if removed.len() == by_language.len() {
        // Nothing read and no English: the first language is kept.
        removed.remove(0);
    }
    let mut paths: Vec<String> = removed.into_iter().flat_map(|c| by_language[c].clone()).collect();
    paths.sort();
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|i| i.to_string()).collect()
    }

    #[test]
    fn codes() {
        assert_eq!(language_code("French.lproj").as_deref(), Some("fr"));
        assert_eq!(language_code("pt_BR.lproj").as_deref(), Some("pt-BR"));
        assert_eq!(language_code("zh-Hans.lproj").as_deref(), Some("zh-Hans"));
        assert_eq!(language_code("Info.plist"), None);
    }

    #[test]
    fn preferred_languages() {
        let fr = s(&["fr-FR", "en-FR"]);
        assert!(is_preferred("fr", &fr) && is_preferred("fr-FR", &fr) && is_preferred("en", &fr));
        assert!(!is_preferred("fr-CA", &fr) && !is_preferred("de", &fr) && !is_preferred("en-GB", &fr));
        let zh = s(&["zh-Hans-CN"]);
        assert!(is_preferred("zh-Hans", &zh) && is_preferred("zh", &zh) && is_preferred("zh-CN", &zh));
        assert!(!is_preferred("zh-Hant", &zh) && !is_preferred("zh-TW", &zh));
        let en = s(&["en"]);
        assert!(is_preferred("en-GB", &en) && is_preferred("en-AU", &en));
        assert!(is_preferred("pt-BR", &s(&["pt-BR"])) && !is_preferred("pt-PT", &s(&["pt-BR"])));
    }

    #[test]
    fn folders() {
        let app = "/Applications/A.app/Contents";
        let folders: Vec<String> = ["Resources/Base.lproj", "Resources/French.lproj", "Resources/de.lproj", "Resources/en.lproj", "Frameworks/X.framework/Resources/de.lproj", "Resources/zh_CN.lproj"]
            .iter()
            .map(|f| format!("{app}/{f}"))
            .collect();
        assert_eq!(
            folders_to_remove(&folders, &s(&["fr-FR"])),
            s(&[
                "/Applications/A.app/Contents/Frameworks/X.framework/Resources/de.lproj",
                "/Applications/A.app/Contents/Resources/de.lproj",
                "/Applications/A.app/Contents/Resources/en.lproj",
                "/Applications/A.app/Contents/Resources/zh_CN.lproj",
            ])
        );
        // No preferred language there: English kept.
        let kept = folders_to_remove(&folders, &s(&["ko-KR"]));
        assert!(!kept.iter().any(|p| p.ends_with("/en.lproj")) && kept.iter().any(|p| p.ends_with("/French.lproj")));
        // Neither preferred nor English: one language stays.
        let only = s(&["/A.app/Contents/Resources/de.lproj", "/A.app/Contents/Resources/ja.lproj"]);
        assert_eq!(folders_to_remove(&only, &s(&["ko"])).len(), 1);
        assert!(folders_to_remove(&s(&["/A.app/Contents/Resources/Base.lproj"]), &s(&["fr"])).is_empty());
    }

    #[test]
    fn languages_are_grouped_by_code_without_base() {
        let found = languages(
            &s(&["/A.app/Contents/Resources/fr.lproj", "/A.app/Contents/Resources/Base.lproj", "/A.app/Contents/Frameworks/X/French.lproj", "/A.app/Contents/Resources/de.lproj"]),
            &s(&["fr-FR"]),
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].code, "de");
        assert!(!found[0].preferred);
        assert_eq!(found[1].code, "fr");
        assert!(found[1].preferred);
        assert_eq!(found[1].folders.len(), 2);
    }
}
