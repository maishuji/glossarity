//! Languages that translations can be shown in.

use std::fs;
use std::path::PathBuf;

/// Code and English name.
pub type Language = (&'static str, &'static str);

const ENGLISH: Language = ("en", "English");
const OTHERS: [Language; 24] = [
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

/// Returns English, then the languages with catalogs on this computer.
pub fn available(data_directories: &[PathBuf]) -> Vec<Language> {
    let installed = |code: &str| {
        data_directories.iter().any(|directory| {
            let catalogs = directory.join("locale").join(code).join("LC_MESSAGES");
            let files = fs::read_dir(catalogs).into_iter().flatten().flatten();
            files
                .map(|file| file.path())
                .any(|path| path.extension().is_some_and(|extension| extension == "mo"))
        })
    };
    let others = OTHERS.into_iter().filter(|(code, _)| installed(code));
    std::iter::once(ENGLISH).chain(others).collect()
}

#[cfg(test)]
mod tests {
    use super::available;

    #[test]
    fn only_installed_languages_are_offered() {
        let data = tempfile::tempdir().unwrap();
        let french = data.path().join("locale/fr/LC_MESSAGES");
        std::fs::create_dir_all(&french).unwrap();
        std::fs::create_dir_all(data.path().join("locale/de/LC_MESSAGES")).unwrap();
        std::fs::write(french.join("a.mo"), "").unwrap();
        let expected = [("en", "English"), ("fr", "French")];
        assert_eq!(available(&[data.path().into()]), expected);
    }
}
