//! Desktop entries (`.desktop` and `.directory`).

use super::Pairs;

/// Keys whose values are shown on screen.
const KEYS: [&str; 3] = ["Name", "GenericName", "Comment"];

/// Reads the labels translated to `language`, each with its text in `target`,
/// or in English if there is none.
pub fn parse(text: &str, language: &str, target: &str) -> Pairs {
    let mut pairs = Vec::new();
    // The same key can appear in every group, so each group is read alone.
    for group in text.split("\n[") {
        let mut labels = [const { (None, None, None) }; KEYS.len()];
        for line in group.lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let name = name.trim();
            for (key, (original, translation, meaning)) in KEYS.iter().zip(&mut labels) {
                match name.strip_prefix(key) {
                    Some("") => *original = Some(value),
                    Some(suffix) if is_language(suffix, language) => *translation = Some(value),
                    Some(suffix) if is_language(suffix, target) => *meaning = Some(value),
                    _ => {}
                }
            }
        }
        pairs.extend(
            labels
                .into_iter()
                .filter_map(|(original, translation, meaning)| {
                    Some((
                        unescape(meaning.or(original)?.trim()),
                        unescape(translation?.trim()),
                    ))
                }),
        );
    }
    pairs
}

/// Recognises the end of a key such as `Name[ko]`.
fn is_language(suffix: &str, language: &str) -> bool {
    let inside = suffix.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    inside == Some(language)
}

fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') => text.push('\\'),
            // Unknown escapes are kept as written.
            other => text.extend(['\\'].into_iter().chain(other)),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::parse;

    const K3B: &str = "\
[Desktop Entry]
Type=Service
Actions=CreateK3bDataProject;

[Desktop Action CreateK3bDataProject]
Exec=k3b --data %F
Name=Create data project with K3b
Name[ka]=მონაცემების პროექტის შექმნა K3b-ით
Name[ko]=K3b로 데이터 프로젝트 만들기
";

    fn pair(original: &str, translation: &str) -> (String, String) {
        (original.to_owned(), translation.to_owned())
    }

    #[test]
    fn only_the_requested_language_is_read() {
        let expected = pair(
            "Create data project with K3b",
            "K3b로 데이터 프로젝트 만들기",
        );
        assert_eq!(parse(K3B, "ko", "en"), [expected]);
        assert!(parse(K3B, "k", "en").is_empty());
        assert!(parse(K3B, "fr", "en").is_empty());
    }

    #[test]
    fn meanings_use_the_target_language_or_english() {
        let text = "[Desktop Entry]\nName=Files\nName[ko]=파일\nName[fr]=Fichiers\n\
                    Comment=Browse\nComment[ko]=탐색\n";
        let expected = [pair("Fichiers", "파일"), pair("Browse", "탐색")];
        assert_eq!(parse(text, "ko", "fr"), expected);
    }

    #[test]
    fn each_group_keeps_its_own_labels() {
        let text = "\
[Desktop Entry]
Name[ko]=파일 관리자
Name = Files
GenericName=File Manager
Comment=Browse files
Comment[ko]=파일 탐색
[Desktop Action new]
Name[ko]=새 창
[Desktop Action other]
Name=Other
# Name[ko]=주석
";
        // The translation may come first; one without an original is dropped.
        let expected = [
            pair("Files", "파일 관리자"),
            pair("Browse files", "파일 탐색"),
        ];
        assert_eq!(parse(text, "ko", "en"), expected);
    }

    #[test]
    fn commands_and_search_words_are_not_labels() {
        let text = "[Desktop Entry]\nExec=a\nExec[ko]=b\nKeywords=c;d;\nKeywords[ko]=e;f;\n";
        assert!(parse(text, "ko", "en").is_empty());
    }

    #[test]
    fn escapes_are_decoded() {
        let text = "[Desktop Entry]\nName=a\\sb\\\\s\nName[ko]=가\\s나\\q\\";
        assert_eq!(parse(text, "ko", "en"), [pair("a b\\s", "가 나\\q\\")]);
    }
}
