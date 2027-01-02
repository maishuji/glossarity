//! Scripted translations in KDE catalogs, such as
//! `%1(으)로 열기|/|%1$[으 %1]로 열기`.

/// Separates the plain translation from the scripted one.
const SCRIPT: &str = "|/|";

/// Korean particles that depend on the word before them, by function name:
/// after a consonant, and after a vowel.
const PARTICLES: [(&str, [&str; 2]); 6] = [
    ("이가", ["이", "가"]),
    ("을를", ["을", "를"]),
    ("은는", ["은", "는"]),
    ("와과", ["과", "와"]),
    ("으", ["으", ""]),
    ("이", ["이", ""]),
];

/// Returns the texts that a translation can have on screen, the plain one
/// first. Scripts that do more than choose a particle are left out.
pub fn variants(translation: &str) -> Vec<String> {
    let Some((plain, script)) = translation.split_once(SCRIPT) else {
        return vec![translation.to_owned()];
    };
    let mut variants = vec![plain.to_owned()];
    variants.extend([0, 1].into_iter().filter_map(|ending| run(script, ending)));
    variants
}

/// Replaces every `$[function %1]` by its particle.
fn run(script: &str, ending: usize) -> Option<String> {
    let mut parts = script.split("$[");
    let mut text = parts.next()?.to_owned();
    for part in parts {
        let (call, after) = part.split_once(']')?;
        let function = call.split(' ').next()?;
        let (_, forms) = PARTICLES.iter().find(|(name, _)| *name == function)?;
        text.push_str(forms[ending]);
        text.push_str(after);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::variants;

    #[test]
    fn particles_give_one_text_for_each_ending() {
        let translation = "%1(으)로 열기|/|%1$[으 %1]로 열기";
        let expected = ["%1(으)로 열기", "%1으로 열기", "%1로 열기"];
        assert_eq!(variants(translation), expected);
    }

    #[test]
    fn other_scripts_leave_the_plain_text() {
        let translation = "取得(&F)|/|$[~setProps ~label '取得']";
        assert_eq!(variants(translation), ["取得(&F)"]);
        assert_eq!(variants("열기"), ["열기"]);
    }
}
