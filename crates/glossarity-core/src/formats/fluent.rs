//! Fluent translation files (`.ftl`), used by Anki and Firefox.
//! <https://projectfluent.org>

use fluent_syntax::ast::{
    Entry, Expression, InlineExpression, Pattern, PatternElement, Variant, VariantKey,
};
use fluent_syntax::parser;

use crate::template::PLURAL;

/// Reads the messages as (identifier, text) pairs. Variables stay in the text as
/// `{$name}`. A text that depends on a number has its singular and its plural,
/// separated by [`PLURAL`]. Messages that need other data are skipped.
pub fn parse(text: &str) -> Vec<(String, String)> {
    // After an error, the parser still returns the messages it understood.
    let resource = parser::parse_runtime(text).unwrap_or_else(|(resource, _)| resource);
    let mut messages = Vec::new();
    for entry in resource.body {
        let Entry::Message(message) = entry else {
            continue;
        };
        let id = message.id.name;
        if let Some(text) = message.value.as_ref().and_then(forms) {
            messages.push((id.to_owned(), text));
        }
        for attribute in &message.attributes {
            if let Some(text) = forms(&attribute.value) {
                messages.push((format!("{id}.{}", attribute.id.name), text));
            }
        }
    }
    messages
}

fn forms(pattern: &Pattern<&str>) -> Option<String> {
    let other = text(pattern, "other")?;
    match text(pattern, "one") {
        Some(one) if one != other => Some(format!("{one}{PLURAL}{other}")),
        _ => Some(other),
    }
}

/// Writes a message with the given plural form, where there is a choice.
fn text(pattern: &Pattern<&str>, form: &str) -> Option<String> {
    let parts = pattern.elements.iter().map(|element| match element {
        PatternElement::TextElement { value } => Some((*value).to_owned()),
        PatternElement::Placeable { expression } => match expression {
            Expression::Inline(InlineExpression::StringLiteral { value }) => {
                Some((*value).to_owned())
            }
            Expression::Inline(InlineExpression::VariableReference { id }) => {
                Some(format!("{{${}}}", id.name))
            }
            Expression::Inline(_) => None,
            Expression::Select { variants, .. } => text(&choose(variants, form)?.value, form),
        },
    });
    parts.collect()
}

fn choose<'a, 'b>(variants: &'a [Variant<&'b str>], form: &str) -> Option<&'a Variant<&'b str>> {
    let named = |variant: &&Variant<&str>| matches!(&variant.key, VariantKey::Identifier { name } if *name == form);
    let mut all = variants.iter();
    all.clone()
        .find(named)
        .or_else(|| all.find(|variant| variant.default))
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
    fn variables_and_plural_forms_are_kept() {
        let text = "\
link = { $name } 보기
cards = { $count ->
    [one] { $count } card
   *[other] { $count } cards
} due
size = { NUMBER($size) } MB
next = 다음
";
        let expected = [
            message("link", "{$name} 보기"),
            message("cards", "{$count} card due\0{$count} cards due"),
            message("next", "다음"),
        ];
        assert_eq!(parse(text), expected);
    }

    #[test]
    fn a_broken_message_does_not_hide_the_others() {
        let text = "a = 하나\nbroken = { $\nb = 둘\n";
        assert_eq!(parse(text), [message("a", "하나"), message("b", "둘")]);
    }
}
