//! Languages of the interface and of the translations.

use std::fs;
use std::path::PathBuf;

/// Code and English name.
pub type Language = (&'static str, &'static str);

const ENGLISH: Language = ("en", "English");
const OTHERS: [Language; 25] = [
    ("ar", "Arabic"),
    ("pt_BR", "Brazilian Portuguese"),
    ("ca", "Catalan"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("de", "German"),
    ("el", "Greek"),
    ("hu", "Hungarian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("nb", "Norwegian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("zh_CN", "Simplified Chinese"),
    ("es", "Spanish"),
    ("sv", "Swedish"),
    ("zh_TW", "Traditional Chinese"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
];

/// Languages that translations can be shown in: English, then the languages
/// with catalogs on this computer.
pub fn targets(data_directories: &[PathBuf]) -> Vec<Language> {
    let others = sources(data_directories);
    std::iter::once(ENGLISH).chain(others).collect()
}

/// Languages that labels can be translated from: those with catalogs on this
/// computer. English is not one, since catalogs translate from it.
pub fn sources(data_directories: &[PathBuf]) -> Vec<Language> {
    let installed = |code: &str| {
        data_directories.iter().any(|directory| {
            let catalogs = directory.join("locale").join(code).join("LC_MESSAGES");
            let files = fs::read_dir(catalogs).into_iter().flatten().flatten();
            files
                .map(|file| file.path())
                .any(|path| path.extension().is_some_and(|extension| extension == "mo"))
        })
    };
    let languages = OTHERS.into_iter();
    languages.filter(|(code, _)| installed(code)).collect()
}

#[cfg(test)]
mod tests {
    use super::{sources, targets};

    #[test]
    fn only_installed_languages_are_offered() {
        let data = tempfile::tempdir().unwrap();
        let french = data.path().join("locale/fr/LC_MESSAGES");
        std::fs::create_dir_all(&french).unwrap();
        std::fs::create_dir_all(data.path().join("locale/de/LC_MESSAGES")).unwrap();
        std::fs::write(french.join("a.mo"), "").unwrap();
        let directories = [data.path().into()];
        assert_eq!(sources(&directories), [("fr", "French")]);
        let expected = [("en", "English"), ("fr", "French")];
        assert_eq!(targets(&directories), expected);
    }
}
