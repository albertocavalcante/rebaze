//! Turns one written argument into the arguments a command receives.
//!
//! CMake expands escapes and variable references first. It then splits unquoted
//! arguments at `;`. The order matters: `a\\;b` is one argument, `a;b`.
//!
//! References stay unexpanded here, so a bracket or `;` inside a variable's value
//! does not take part in the split. The source profile rejects values with `;`,
//! unpaired brackets or a `\` at the end.

use crate::ast::{Argument, ArgumentPart, ArgumentValue};

/// Expand and split an unquoted argument. The result can be empty, as for `;`.
pub(super) fn unquoted(text: &str) -> Vec<Argument> {
    split_list(expand(text))
        .into_iter()
        .map(|parts| Argument::Unquoted(ArgumentValue { parts }))
        .collect()
}

/// Expand a quoted argument. It is never split, and `\;` keeps its backslash.
pub(super) fn quoted(text: &str) -> Argument {
    Argument::Quoted(ArgumentValue {
        parts: expand(text),
    })
}

/// Text with its escapes decoded, and variable references by name.
fn expand(text: &str) -> Vec<ArgumentPart> {
    try_expand(text).unwrap_or_else(|| vec![ArgumentPart::Invalid(text.to_string())])
}

type Wrap = fn(String) -> ArgumentPart;

/// The outermost open reference. Inner ones stay in its name as written.
struct Reference {
    wrap: Wrap,
    name: String,
    depth: usize,
}

const REFERENCES: [(&str, Wrap); 3] = [
    ("${", ArgumentPart::Variable),
    ("$ENV{", ArgumentPart::EnvVariable),
    ("$CACHE{", ArgumentPart::CacheVariable),
];

/// Returns `None` where CMake stops with a syntax error.
fn try_expand(source: &str) -> Option<Vec<ArgumentPart>> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut open: Option<Reference> = None;
    let mut rest = source;

    while let Some(c) = rest.chars().next() {
        if let Some((prefix, wrap)) = REFERENCES.iter().find(|(p, _)| rest.starts_with(p)) {
            if let Some(reference) = &mut open {
                reference.name.push_str(prefix);
                reference.depth += 1;
            } else {
                push_text(&mut parts, &mut text);
                open = Some(Reference {
                    wrap: *wrap,
                    name: String::new(),
                    depth: 1,
                });
            }
            rest = &rest[prefix.len()..];
            continue;
        }
        rest = &rest[c.len_utf8()..];

        if c == '}'
            && let Some(mut reference) = open.take()
        {
            reference.depth -= 1;
            if reference.depth == 0 {
                parts.push((reference.wrap)(reference.name));
            } else {
                reference.name.push('}');
                open = Some(reference);
            }
            continue;
        }

        if open.is_some() && !is_name_char(c) && !matches!(c, '\\' | '$') {
            return None;
        }
        let target = open
            .as_mut()
            .map_or(&mut text, |reference| &mut reference.name);
        match c {
            '\\' => {
                let escaped = rest.chars().next()?;
                rest = &rest[escaped.len_utf8()..];
                match escaped {
                    // The list split, which comes later, reads this escape.
                    ';' => target.push_str("\\;"),
                    'n' => target.push('\n'),
                    'r' => target.push('\r'),
                    't' => target.push('\t'),
                    _ if escaped.is_ascii_alphanumeric() => return None,
                    _ => target.push(escaped),
                }
            }
            '$' if names_unknown_reference(rest) => return None,
            '$' => target.push('$'),
            _ => target.push(c),
        }
    }

    if open.is_some() {
        return None;
    }
    push_text(&mut parts, &mut text);
    Some(parts)
}

fn push_text(parts: &mut Vec<ArgumentPart>, text: &mut String) {
    if !text.is_empty() {
        parts.push(ArgumentPart::Text(std::mem::take(text)));
    }
}

const fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '.' | '+' | '-')
}

/// True for `NAME{` after a `$`, such as `$foo{X}`.
fn names_unknown_reference(after_dollar: &str) -> bool {
    let name = after_dollar.trim_start_matches(is_name_char);
    name.len() < after_dollar.len() && name.starts_with('{')
}

/// Split at `;`, except after `\` and between square brackets. Empty elements vanish.
fn split_list(parts: Vec<ArgumentPart>) -> Vec<Vec<ArgumentPart>> {
    let mut elements = Vec::new();
    let mut element = Vec::new();
    // Like CMake, this can go below zero: `a];b` is one element.
    let mut brackets = 0_i32;

    for part in parts {
        let ArgumentPart::Text(source) = part else {
            element.push(part);
            continue;
        };
        let mut text = String::new();
        let mut chars = source.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' if chars.peek() == Some(&';') => {
                    chars.next();
                    text.push(';');
                }
                ';' if brackets == 0 => {
                    push_text(&mut element, &mut text);
                    push_element(&mut elements, &mut element);
                }
                _ => {
                    match c {
                        '[' => brackets += 1,
                        ']' => brackets -= 1,
                        _ => {}
                    }
                    text.push(c);
                }
            }
        }
        push_text(&mut element, &mut text);
    }
    push_element(&mut elements, &mut element);
    elements
}

fn push_element(elements: &mut Vec<Vec<ArgumentPart>>, element: &mut Vec<ArgumentPart>) {
    if !element.is_empty() {
        elements.push(std::mem::take(element));
    }
}
