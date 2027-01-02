//! Labels with a part that is only known when the application runs, such as
//! `Open with %s`.

/// Separates the plural forms of a text, as in gettext files.
pub const PLURAL: char = '\0';

/// With fewer fixed letters, a name such as "한국어 공부 노트" can match a text of
/// another application by chance.
const CERTAIN_LETTERS: usize = 3;

/// Ends of printf placeholders for numbers.
const NUMBERS: [char; 6] = ['d', 'i', 'u', 'n', 'f', 'g'];

#[derive(Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Value { key: String, number: bool },
}

/// A label on screen and its original text, both with placeholders.
#[derive(Debug)]
pub struct Template {
    label: Vec<Part>,
    /// Used when the value is 1.
    one: Vec<Part>,
    other: Vec<Part>,
    fixed_letters: usize,
}

impl Template {
    /// Returns nothing if the label has no placeholder, or too little fixed
    /// text to recognise it.
    pub fn new(label: &str, original: &str) -> Option<Self> {
        let label = split(label);
        let is_value = |part: &Part| matches!(part, Part::Value { .. });
        // Nothing says where one of two adjacent values ends.
        let adjacent = label.windows(2).any(|pair| pair.iter().all(is_value));
        if adjacent || !label.iter().any(is_value) {
            return None;
        }
        let fixed_letters = label.iter().map(letters).sum();
        let only_numbers = label
            .iter()
            .all(|part| !matches!(part, Part::Value { number: false, .. }));
        if fixed_letters < if only_numbers { 1 } else { 2 } {
            return None;
        }
        let one = split(original.split(PLURAL).next()?);
        let other = split(original.rsplit(PLURAL).next()?);
        let has = |wanted: &str| {
            let mut keys = label.iter().filter_map(key);
            keys.any(|key| key == wanted)
        };
        let known = one.iter().chain(&other).filter_map(key).all(has);
        known.then_some(Self {
            label,
            one,
            other,
            fixed_letters,
        })
    }

    /// Number of letters outside the values. The more there are, the less a
    /// match can be a coincidence.
    pub fn fixed_letters(&self) -> usize {
        self.fixed_letters
    }

    /// Returns the original text with the values of `label`, if it matches.
    /// `own` tells that the template belongs to the application on screen. The
    /// others need more fixed text if a value may be in the label's language.
    pub fn fill(&self, label: &str, own: bool) -> Option<String> {
        let values = self.values(label)?;
        let foreign_letter = |c: char| c.is_alphabetic() && !c.is_ascii();
        if !own
            && self.fixed_letters < CERTAIN_LETTERS
            && values
                .iter()
                .any(|(_, value)| value.contains(foreign_letter))
        {
            return None;
        }
        let singular = values.iter().any(|&(_, value)| value == "1");
        let original = if singular { &self.one } else { &self.other };
        let text = original.iter().map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Value { key, .. } => {
                let mut values = values.iter();
                values
                    .find(|(name, _)| name == key)
                    .map(|(_, value)| *value)
            }
        });
        text.collect()
    }

    fn values<'a>(&self, label: &'a str) -> Option<Vec<(&str, &'a str)>> {
        let mut values = Vec::new();
        let mut rest = label;
        for (i, part) in self.label.iter().enumerate() {
            let (key, number) = match part {
                Part::Text(text) => {
                    rest = rest.strip_prefix(text.as_str())?;
                    continue;
                }
                Part::Value { key, number } => (key, *number),
            };
            let end = match self.label.get(i + 1) {
                // The last text must be at the end, even if it occurs earlier.
                Some(Part::Text(text)) if i + 2 == self.label.len() => {
                    rest.strip_suffix(text.as_str())?.len()
                }
                Some(Part::Text(text)) => rest.find(text.as_str())?,
                _ => rest.len(),
            };
            let (value, after) = rest.split_at(end);
            if value.trim().is_empty() || (number && !is_number(value)) {
                return None;
            }
            values.push((key.as_str(), value.trim()));
            rest = after;
        }
        rest.is_empty().then_some(values)
    }
}

fn key(part: &Part) -> Option<&str> {
    match part {
        Part::Value { key, .. } => Some(key),
        Part::Text(_) => None,
    }
}

fn letters(part: &Part) -> usize {
    match part {
        Part::Text(text) => text.chars().filter(|c| c.is_alphabetic()).count(),
        Part::Value { .. } => 0,
    }
}

/// Accepts separators and signs: `1,234`, `-2.5`.
fn is_number(text: &str) -> bool {
    let allowed = |c: char| c.is_ascii_digit() || ".,'-\u{a0}\u{202f}".contains(c);
    text.chars().all(allowed) && text.contains(|c: char| c.is_ascii_digit())
}

/// Separates the fixed texts from the placeholders.
fn split(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let (mut fixed, mut rest, mut unnamed) = (String::new(), text, 0);
    while let Some(first) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("%%") {
            fixed.push('%');
            rest = after;
        } else if let Some((name, number, after)) = placeholder(rest) {
            let key = if name.is_empty() {
                // `%s` and `{}` are numbered in order, like `%1$s`.
                unnamed += 1;
                unnamed.to_string()
            } else {
                name.to_owned()
            };
            if !fixed.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut fixed)));
            }
            parts.push(Part::Value { key, number });
            rest = after;
        } else {
            fixed.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    if !fixed.is_empty() {
        parts.push(Part::Text(fixed));
    }
    parts
}

/// Reads a placeholder at the start of `text`. Returns its name, which may be
/// empty, whether it stands for a number, and the text after it.
fn placeholder(text: &str) -> Option<(&str, bool, &str)> {
    let Some(text) = text.strip_prefix('%') else {
        // `{name}`, `{0:.2f}`, `${name}`, and `{$name}` from Fluent files
        let (inside, after) = text
            .trim_start_matches('$')
            .strip_prefix('{')?
            .split_once('}')?;
        let inside = inside.strip_prefix('$').unwrap_or(inside);
        let name = inside.split([':', '!']).next()?;
        let named = name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-.".contains(c));
        return named.then_some((name, false, after));
    };
    // `%(name)s`
    if let Some((name, after)) = text.strip_prefix('(').and_then(|t| t.split_once(')')) {
        let (number, after) = conversion(after)?;
        return Some((name, number, after));
    }
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    // `%1$s`, then `%1` from Qt and KDE, which is not the width in `%02d`
    let (position, after) = text.split_at(digits(text));
    if !position.is_empty() {
        if let Some(after) = after.strip_prefix('$') {
            let (number, after) = conversion(after)?;
            return Some((position, number, after));
        }
        if !position.starts_with('0') && !after.starts_with('.') {
            return Some((position, false, after));
        }
    }
    let (number, after) = conversion(text)?;
    Some(("", number, after))
}

/// Reads the end of a printf placeholder, such as `s`, `.1f` or `lu`.
fn conversion(text: &str) -> Option<(bool, &str)> {
    let text = text.trim_start_matches(|c: char| c.is_ascii_digit() || "+-#'.".contains(c));
    let text = text.trim_start_matches(['h', 'l', 'z']);
    let kind = text.chars().next()?;
    let number = NUMBERS.contains(&kind);
    (number || kind == 's').then(|| (number, &text[1..]))
}

#[cfg(test)]
mod tests {
    use super::Template;

    fn fill(label: &str, original: &str, shown: &str) -> Option<String> {
        Template::new(label, original)?.fill(shown, true)
    }

    #[test]
    fn values_are_put_into_the_original() {
        for (label, original, shown, expected) in [
            (
                "%s(으)로 열기",
                "Open With %s",
                "Zed(으)로 열기",
                "Open With Zed",
            ),
            (
                "파일 %1개 선택됨",
                "%1 files selected",
                "파일 3개 선택됨",
                "3 files selected",
            ),
            ("%2$s 안의 %1$s", "%s of %s", "Zed 안의 창", "창 of Zed"),
            (
                "%(n)d분 남음",
                "%(n)d minutes left",
                "5분 남음",
                "5 minutes left",
            ),
            ("{name} 삭제", "Delete {name}", "a 삭제", "Delete a"),
            (
                "{ 삭제 {$name}",
                "{ Delete {$name}",
                "{ 삭제 a",
                "{ Delete a",
            ),
            ("%d%% 완료", "%d%% done", "40% 완료", "40% done"),
            ("트랙 %02d", "Track %02d", "트랙 07", "Track 07"),
            ("%.1f초", "%.1f seconds", "2.5초", "2.5 seconds"),
            ("%1 열기", "Open %1", "새로 열기 열기", "Open 새로 열기"),
        ] {
            assert_eq!(fill(label, original, shown).as_deref(), Some(expected));
        }
    }

    #[test]
    fn the_plural_form_follows_the_value() {
        let fill = |shown| fill("항목 %d개", "%d item\0%d items", shown);
        assert_eq!(fill("항목 1개").unwrap(), "1 item");
        assert_eq!(fill("항목 1,200개").unwrap(), "1,200 items");
    }

    #[test]
    fn other_labels_do_not_match() {
        assert_eq!(fill("%d개 선택", "%d selected", "두개 선택"), None);
        assert_eq!(fill("%s 열기", "Open %s", " 열기"), None);
        assert_eq!(fill("%s 열기", "Open %s", "열기"), None);
        assert_eq!(fill("%s 열기", "Open %s", "Zed 닫기"), None);
        assert_eq!(fill("열기 %1 안 %2 밖", "%1 %2", "열기 a"), None);
    }

    #[test]
    fn short_texts_of_other_applications_are_not_trusted_with_words() {
        let knots = Template::new("%d %s 노트", "%d %s knots").unwrap();
        assert!(knots.fill("3 공부 노트", false).is_none());
        assert!(knots.fill("3 공부 노트", true).is_some());
        assert!(knots.fill("3 GPS 노트", false).is_some());
        let open = Template::new("%s로 열기", "Open with %s").unwrap();
        assert!(open.fill("카테로 열기", false).is_some());
    }

    #[test]
    fn unusable_templates_are_refused() {
        for (label, original) in [
            ("열기", "Open"),
            ("100% 크기", "100% size"),
            ("%1: %2", "%1: %2"),
            ("%1%2 열기", "Open %1%2"),
            ("%1 열기", "Open %1 in %2"),
        ] {
            assert!(Template::new(label, original).is_none(), "{label}");
        }
    }
}
