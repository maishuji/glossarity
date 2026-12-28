//! Languages of Windows: the one it is displayed in, and those it can translate to.

use std::path::PathBuf;
use std::{env, fs};

use windows::Win32::Globalization::*;
use windows::core::{HSTRING, PWSTR, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// Code used by Windows, such as `fr-FR`.
    pub code: String,
    /// English name, such as `French (France)`.
    pub name: String,
}

/// Languages that Windows uses for its texts, best first. The display language can
/// be incomplete: British English takes most texts from American English.
pub fn displayed() -> Result<Vec<String>> {
    let flags = MUI_LANGUAGE_NAME | MUI_MERGE_SYSTEM_FALLBACK | MUI_MERGE_USER_FALLBACK;
    let (mut count, mut length) = (0, 0);
    let mut buffer;
    unsafe {
        GetThreadPreferredUILanguages(flags, &mut count, None, &mut length)?;
        buffer = vec![0_u16; length as usize];
        let start = Some(PWSTR(buffer.as_mut_ptr()));
        GetThreadPreferredUILanguages(flags, &mut count, start, &mut length)?;
    }
    // Each code ends with a zero, and the list with another one.
    let codes = buffer.split(|unit| *unit == 0).filter(|c| !c.is_empty());
    Ok(codes.map(String::from_utf16_lossy).collect())
}

/// Languages with the texts of Windows on this computer, sorted by name.
/// Every computer has a few files in many languages, so this looks for a main one.
pub fn installed() -> Vec<Language> {
    let entries = fs::read_dir(windows_directory().join("System32"));
    let directories = entries.into_iter().flatten().flatten();
    let complete = directories.filter(|entry| entry.path().join("shell32.dll.mui").exists());
    let codes = complete.map(|entry| entry.file_name().to_string_lossy().into_owned());
    let mut languages: Vec<_> = codes
        .map(|code| Language {
            name: name(&code),
            code,
        })
        .collect();
    languages.sort_by(|a, b| a.name.cmp(&b.name));
    languages
}

/// The installed language for a choice such as `fr-FR`, or only `fr`.
pub fn find<'a>(languages: &'a [Language], choice: &str) -> Option<&'a Language> {
    let same = |code: &str| languages.iter().find(|l| l.code.eq_ignore_ascii_case(code));
    // American English is the complete one.
    let main = (choice == "en").then(|| same("en-US")).flatten();
    let region = || languages.iter().find(|l| primary(&l.code) == choice);
    same(choice).or(main).or_else(region)
}

/// `fr` for `fr-FR`.
pub fn primary(code: &str) -> &str {
    code.split('-').next().unwrap_or(code)
}

pub fn name(code: &str) -> String {
    let mut buffer = [0_u16; 128];
    let kind = LOCALE_SENGLISHDISPLAYNAME;
    let length = unsafe { GetLocaleInfoEx(&HSTRING::from(code), kind, Some(&mut buffer)) };
    // The length includes the final zero. It is 0 for an unknown code.
    match length {
        1.. => String::from_utf16_lossy(&buffer[..length as usize - 1]),
        _ => code.to_owned(),
    }
}

pub fn windows_directory() -> PathBuf {
    env::var_os("SystemRoot")
        .unwrap_or("C:\\Windows".into())
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_finds_an_installed_language() {
        let languages = ["en-GB", "en-US", "fr-FR", "zh-TW"].map(|code| Language {
            code: code.to_owned(),
            name: name(code),
        });
        let code = |choice| find(&languages, choice).map(|l| l.code.as_str());
        assert_eq!(code("en"), Some("en-US"));
        assert_eq!(code("en-GB"), Some("en-GB"));
        assert_eq!(code("fr"), Some("fr-FR"));
        assert_eq!(code("ko-KR"), None);
        assert_eq!(languages[2].name, "French (France)");
    }

    #[test]
    fn windows_has_a_display_language() {
        assert!(!displayed().unwrap().is_empty());
        assert!(!installed().is_empty());
    }
}
