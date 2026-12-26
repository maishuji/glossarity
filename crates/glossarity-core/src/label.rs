//! Makes labels comparable.

/// Removes what differs between a catalog entry and the label on screen:
/// shortcut markers such as `(&F)`, `(F)`, `&` and `_`, and a final ellipsis.
pub fn clean(text: &str) -> String {
    let mut text = text.trim();
    text = text.trim_end_matches(['.', '…']).trim_end();
    if let Some(start) = text.strip_suffix(')').and_then(|t| t.rfind('(')) {
        let inside = text[start + 1..text.len() - 1].trim_start_matches(['&', '_']);
        if inside.len() == 1 && inside.chars().all(|c| c.is_ascii_alphanumeric()) {
            text = text[..start].trim_end();
        }
    }
    let mut text = text.replace("&&", "\0").replace('&', "").replace('\0', "&");
    // One underscore marks a GTK shortcut; several usually belong to an identifier.
    if text.matches('_').count() == 1 {
        text = text.replace('_', "");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn labels_match_with_and_without_shortcut_markers() {
        for text in [
            "새 창(&W)",
            "새 창(W)",
            "새 창(_W)...",
            "새 창(W)…",
            " 새 창 ",
        ] {
            assert_eq!(clean(text), "새 창");
        }
        assert_eq!(clean("&New Window"), "New Window");
        assert_eq!(clean("Cu_t"), "Cut");
        assert_eq!(clean("Copy && Paste"), "Copy & Paste");
        assert_eq!(clean("크기 (KB)"), "크기 (KB)");
        assert_eq!(clean("my_file_name"), "my_file_name");
    }
}
