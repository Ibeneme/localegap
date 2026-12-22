//! Compares two languages key by key.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// Full key, such as `cart.total`, to its text.
pub type Messages = BTreeMap<String, String>;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Gaps {
    pub missing: Vec<String>,
    pub empty: Vec<String>,
    pub placeholders: Vec<String>,
    pub extra: Vec<String>,
}

pub fn flatten(value: &Value, key: &str, messages: &mut Messages) {
    let child = |name: &str| {
        let joined = key.is_empty() || key.ends_with(':');
        format!("{key}{}{name}", if joined { "" } else { "." })
    };
    match value {
        Value::Object(map) => map.iter().for_each(|(name, value)| flatten(value, &child(name), messages)),
        Value::Array(list) => list
            .iter()
            .enumerate()
            .for_each(|(index, value)| flatten(value, &child(&index.to_string()), messages)),
        Value::String(text) => {
            messages.insert(key.to_string(), text.clone());
        }
        Value::Null => {
            messages.insert(key.to_string(), String::new());
        }
        other => {
            messages.insert(key.to_string(), other.to_string());
        }
    }
}

pub fn compare(base: &Messages, other: &Messages) -> Gaps {
    let mut gaps = Gaps::default();
    let base_plurals: BTreeSet<&str> = base.keys().filter_map(|key| plural_stem(key)).collect();
    let other_plurals: BTreeSet<&str> = other.keys().filter_map(|key| plural_stem(key)).collect();

    for (key, text) in base {
        let Some(translated) = other.get(key) else {
            // Languages need different plural forms, so one form is enough.
            if !plural_stem(key).is_some_and(|stem| other_plurals.contains(stem)) {
                gaps.missing.push(key.clone());
            }
            continue;
        };
        if translated.trim().is_empty() {
            if !text.trim().is_empty() {
                gaps.empty.push(key.clone());
            }
            continue;
        }
        let (wanted, found) = (placeholders(text), placeholders(translated));
        // A plural form may leave the number out, as in "one item".
        if wanted != found && plural_stem(key).is_none() {
            gaps.placeholders.push(format!("{key}: expected {}, found {}", list(&wanted), list(&found)));
        }
    }
    gaps.extra = other
        .keys()
        .filter(|key| !base.contains_key(*key))
        .filter(|key| !plural_stem(key).is_some_and(|stem| base_plurals.contains(stem)))
        .cloned()
        .collect();
    gaps
}

/// Rounds down, so 100% always means finished.
pub fn percent_done(total: usize, gaps: usize) -> usize {
    (total.saturating_sub(gaps) * 100).checked_div(total).unwrap_or(100)
}

fn list(names: &BTreeSet<String>) -> String {
    if names.is_empty() {
        return "none".into();
    }
    names.iter().cloned().collect::<Vec<_>>().join(" ")
}

/// `items_one` and `items_other` are forms of `items`, as i18next writes them.
fn plural_stem(key: &str) -> Option<&str> {
    ["_zero", "_one", "_two", "_few", "_many", "_other"].iter().find_map(|suffix| key.strip_suffix(suffix))
}

/// Finds `{name}`, `{{name}}`, `%{name}`, `${name}`, `%s`, `%d` and `%1$s`.
/// For ICU text such as `{count, plural, one {...}}` only `count` is returned.
fn placeholders(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut depth = 0usize;
    let mut inside_icu = false;
    let mut name = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                if !inside_icu {
                    name.clear();
                }
                depth += 1;
            }
            '}' => {
                if !inside_icu {
                    add(&mut found, &name);
                    name.clear();
                }
                depth = depth.saturating_sub(1);
                inside_icu &= depth > 0;
            }
            ',' if depth == 1 && !inside_icu => {
                add(&mut found, &name);
                name.clear();
                inside_icu = true;
            }
            '%' if depth == 0 => {
                let mut code = String::from("%");
                while let Some(digit) = chars.next_if(|c| c.is_ascii_digit() || *c == '$') {
                    code.push(digit);
                }
                // Must touch the letter and end there, so "50% sure" is not a placeholder.
                if let Some(kind) = chars.next_if(|c| matches!(c, 's' | 'd' | '@')) {
                    if !chars.peek().is_some_and(|c| c.is_alphanumeric()) {
                        code.push(kind);
                        found.insert(code);
                    }
                }
            }
            c if depth > 0 && !inside_icu => name.push(c),
            _ => {}
        }
    }
    found
}

fn add(found: &mut BTreeSet<String>, name: &str) {
    // i18next allows a format after the name: `{{price, currency}}`.
    let name = name.split(',').next().unwrap_or("").trim();
    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-')) {
        found.insert(format!("{{{name}}}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages(json: &str) -> Messages {
        let mut messages = Messages::new();
        flatten(&serde_json::from_str(json).unwrap(), "", &mut messages);
        messages
    }

    fn names(text: &str) -> Vec<String> {
        placeholders(text).into_iter().collect()
    }

    #[test]
    fn finds_placeholders() {
        assert_eq!(names("Hi {name}, {{ count }} new"), ["{count}", "{name}"]);
        assert_eq!(names("Hi %{name} and ${other}"), ["{name}", "{other}"]);
        assert_eq!(names("%s sent %2$d"), ["%2$d", "%s"]);
        assert_eq!(names("{{price, currency}}"), ["{price}"]);
        assert_eq!(names("{count, plural, one {# item} other {{count} items}}"), ["{count}"]);
        assert_eq!(names("{n, plural, other {x}} for {name}"), ["{name}", "{n}"]);
        assert!(names("50% sure, 100%, 5%d1 } {").is_empty());
    }

    #[test]
    fn finds_every_kind_of_gap() {
        let base = messages(r#"{"a":{"b":"Hi {name}","c":"Bye"},"d":["x","y"],"e":"E"}"#);
        let other = messages(r#"{"a":{"b":"Salut {nom}","c":""},"d":["x"],"e":"E","f":"F"}"#);
        let gaps = compare(&base, &other);
        assert_eq!(gaps.missing, ["d.1"]);
        assert_eq!(gaps.empty, ["a.c"]);
        assert_eq!(gaps.placeholders, ["a.b: expected {name}, found {nom}"]);
        assert_eq!(gaps.extra, ["f"]);
    }

    #[test]
    fn plural_forms_may_differ() {
        let base = messages(r#"{"n_one":"{{count}} item","n_other":"{{count}} items"}"#);
        let polish = messages(r#"{"n_one":"jeden","n_few":"{{count}} a","n_many":"{{count}} b"}"#);
        assert_eq!(compare(&base, &polish), Gaps::default());
        assert_eq!(compare(&base, &messages("{}")).missing.len(), 2);
    }

    #[test]
    fn percent_never_rounds_up_to_done() {
        assert_eq!(percent_done(1000, 1), 99);
        assert_eq!(percent_done(0, 0), 100);
    }
}
