//! Fluent translation files (`.ftl`), used by Anki and Firefox.
//! <https://projectfluent.org>

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use fluent_syntax::parser;

/// Reads the messages as (identifier, text) pairs. Messages with variables are
/// skipped: their text on screen differs from the one in the file.
pub fn parse(text: &str) -> Vec<(String, String)> {
    // After an error, the parser still returns the messages it understood.
    let resource = parser::parse_runtime(text).unwrap_or_else(|(resource, _)| resource);
    let mut messages = Vec::new();
    for entry in resource.body {
        let Entry::Message(message) = entry else {
            continue;
        };
        let id = message.id.name;
        if let Some(text) = message.value.as_ref().and_then(plain_text) {
            messages.push((id.to_owned(), text));
        }
        for attribute in &message.attributes {
            if let Some(text) = plain_text(&attribute.value) {
                messages.push((format!("{id}.{}", attribute.id.name), text));
            }
        }
    }
    messages
}

/// Returns nothing if a part is only known when the application runs.
fn plain_text(pattern: &Pattern<&str>) -> Option<String> {
    let parts = pattern.elements.iter().map(|element| match element {
        PatternElement::TextElement { value }
        | PatternElement::Placeable {
            expression: Expression::Inline(InlineExpression::StringLiteral { value }),
        } => Some(*value),
        PatternElement::Placeable { .. } => None,
    });
    parts.collect()
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn message(id: &str, text: &str) -> (String, String) {
        (id.to_owned(), text.to_owned())
    }

    #[test]
    fn plain_messages_and_attributes_are_read() {
        let text = "\
### Resource comment
# Comment = no message
actions-add = 추가
-brand = Anki
help =
    .label = 도움말
two-lines =
    첫 줄
    둘째 줄
quoted = { \"{\" }괄호
";
        let expected = [
            message("actions-add", "추가"),
            message("help.label", "도움말"),
            message("two-lines", "첫 줄\n둘째 줄"),
            message("quoted", "{괄호"),
        ];
        assert_eq!(parse(text), expected);
    }

    #[test]
    fn messages_with_variables_are_skipped() {
        let text = "\
link = { $name } 보기
cards = { $count ->
    [one] 카드 1개
   *[other] 카드 { $count }개
}
next = 다음
";
        assert_eq!(parse(text), [message("next", "다음")]);
    }

    #[test]
    fn a_broken_message_does_not_hide_the_others() {
        let text = "a = 하나\nbroken = { $\nb = 둘\n";
        assert_eq!(parse(text), [message("a", "하나"), message("b", "둘")]);
    }
}
