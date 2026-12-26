//! Compiled gettext catalogs (`.mo`).

/// Separates a context from the original text in an identifier.
const CONTEXT_END: char = '\x04';

/// Reads a file as (identifier, translation) pairs. The identifier is the same
/// in every language; [`original`] gives its English text.
pub fn parse(data: &[u8]) -> Option<Vec<(String, String)>> {
    let bytes =
        |at: usize| -> Option<[u8; 4]> { data.get(at..at.checked_add(4)?)?.try_into().ok() };
    let read: fn([u8; 4]) -> u32 = match bytes(0)? {
        [0xde, 0x12, 0x04, 0x95] => u32::from_le_bytes,
        [0x95, 0x04, 0x12, 0xde] => u32::from_be_bytes,
        _ => return None,
    };
    let number = |at: usize| bytes(at).map(|b| read(b) as usize);
    let string = |table: usize, i: usize| {
        let entry = table.checked_add(i.checked_mul(8)?)?;
        let (length, start) = (number(entry)?, number(entry.checked_add(4)?)?);
        std::str::from_utf8(data.get(start..start.checked_add(length)?)?).ok()
    };
    let (count, originals, translations) = (number(8)?, number(12)?, number(16)?);
    let mut messages = Vec::new();
    for i in 0..count.min(data.len() / 16) {
        let (Some(original), Some(translation)) = (string(originals, i), string(translations, i))
        else {
            continue;
        };
        // Layout: context \x04 singular \0 plural
        let first = |text: &str| text.split('\0').next().unwrap_or_default().to_owned();
        let (original, translation) = (first(original), first(translation));
        // The entry without an original holds the file's metadata.
        if !original.is_empty() {
            messages.push((original, translation));
        }
    }
    Some(messages)
}

/// Returns the text of an identifier, without its context.
pub fn original(identifier: &str) -> &str {
    identifier.rsplit(CONTEXT_END).next().unwrap_or(identifier)
}

/// Builds a catalog for tests.
#[cfg(test)]
pub fn build(messages: &[(&str, &str)]) -> Vec<u8> {
    let count = messages.len() as u32;
    let (mut table, mut strings) = (Vec::new(), Vec::new());
    let start = 28 + 16 * count;
    let originals = messages.iter().map(|m| m.0);
    for text in originals.chain(messages.iter().map(|m| m.1)) {
        table.extend((text.len() as u32).to_le_bytes());
        table.extend((start + strings.len() as u32).to_le_bytes());
        strings.extend(text.bytes().chain([0]));
    }
    let header = [0x9504_12de, 0, count, 28, 28 + 8 * count, 0, 0];
    let mut data: Vec<u8> = header.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    data.extend(table);
    data.extend(strings);
    data
}

#[cfg(test)]
mod tests {
    use super::{build, original, parse};

    #[test]
    fn context_plural_and_metadata_are_handled() {
        let data = build(&[
            ("", "Language: ko\n"),
            ("@action\x04Cut", "잘라내기"),
            ("%1 file\0%1 files", "파일 %1개"),
        ]);
        let expected = [("@action\x04Cut", "잘라내기"), ("%1 file", "파일 %1개")];
        let messages = parse(&data).unwrap();
        assert!(
            messages
                .iter()
                .map(|(a, b)| (a.as_str(), b.as_str()))
                .eq(expected)
        );
    }

    #[test]
    fn the_context_is_not_part_of_the_original() {
        assert_eq!(original("@action\x04Cut"), "Cut");
        assert_eq!(original("Cut"), "Cut");
    }

    #[test]
    fn damaged_files_do_not_panic() {
        let data = build(&[("Cut", "잘라내기"), ("Copy", "복사")]);
        for length in 0..data.len() {
            let _ = parse(&data[..length]);
        }
        assert!(parse(b"not a catalog at all").is_none());
    }
}
