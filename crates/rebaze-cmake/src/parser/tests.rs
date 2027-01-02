use super::limits::MAX_SOURCE_BYTES;
use super::{ParseLimits, parse, parse_with_limits};
use crate::ast::{Argument, ArgumentPart};

/// The arguments of `f(...)`: kind, then text with references as written.
fn arguments(written: &str) -> Vec<String> {
    let file = parse(&format!("f({written})")).unwrap();
    assert_eq!(file.commands.len(), 1, "{written}");
    file.commands[0]
        .arguments
        .iter()
        .map(|argument| {
            let kind = match argument {
                Argument::Unquoted(_) => "u",
                Argument::Quoted(_) => "q",
                Argument::Bracket(_) => "b",
            };
            format!("{kind}:{}", argument.to_string_with_vars())
        })
        .collect()
}

/// Expected lists were read from CMake 4.5.2, by printing `ARGV` in a function.
#[test]
fn arguments_match_cmake() {
    for (written, expected) in [
        ("", &[][..]),
        ("a b\n\tc", &["u:a", "u:b", "u:c"]),
        ("a # no\n #[[ no ]] b", &["u:a", "u:b"]),
        // Each inner parenthesis is an argument.
        ("NOT(A)", &["u:NOT", "u:(", "u:A", "u:)"]),
        ("(a \"b\")", &["u:(", "u:a", "q:b", "u:)"]),
        // Legacy unquoted forms stay whole.
        ("$(MAKE)", &["u:$(MAKE)"]),
        ("-I$(Y)/inc", &["u:-I$(Y)/inc"]),
        (r#"-DX="a b""#, &[r#"u:-DX="a b""#]),
        // `;` splits unquoted arguments only, and not inside square brackets.
        ("a;b;;c", &["u:a", "u:b", "u:c"]),
        (";", &[]),
        (r#"-DX="a;b""#, &[r#"u:-DX="a"#, r#"u:b""#]),
        ("\"a;b\"", &["q:a;b"]),
        ("[a;b]", &["u:[a;b]"]),
        ("a];b", &["u:a];b"]),
        // An escaped `;` does not split. Quotes keep its backslash.
        (r"a\;b", &["u:a;b"]),
        (r"a\\;b", &["u:a;b"]),
        (r#""a\;b""#, &[r"q:a\;b"]),
        (r"path\\to a\ b \#", &[r"u:path\to", "u:a b", "u:#"]),
        (r#""\t\n\"\$""#, &["q:\t\n\"$"]),
        ("\"a\\\nb\"", &["q:ab"]),
        // Brackets drop their first newline and decode nothing.
        ("[=[\n${a}\\n]=]", &[r"b:${a}\n"]),
        // A generator expression is text, split like other text.
        ("$<A:a b>", &["u:$<A:a", "u:b>"]),
    ] {
        assert_eq!(arguments(written), expected, "{written}");
    }
}

fn parts(written: &str) -> Vec<ArgumentPart> {
    let file = parse(&format!("f({written})")).unwrap();
    match &file.commands[0].arguments[..] {
        [Argument::Unquoted(value) | Argument::Quoted(value)] => value.parts.clone(),
        other => panic!("{written}: {other:?}"),
    }
}

#[test]
fn references_are_found_by_name() {
    let text = |s: &str| ArgumentPart::Text(s.into());
    let variable = |s: &str| ArgumentPart::Variable(s.into());
    for (written, expected) in [
        ("${A}", vec![variable("A")]),
        ("x${A}/y", vec![text("x"), variable("A"), text("/y")]),
        ("${LLVM-CONFIG}", vec![variable("LLVM-CONFIG")]),
        // Names from CMake's own FindGTK2 and FindPython modules.
        (
            "${GTK2_SIGC++CONFIG_INCLUDE_DIR}",
            vec![variable("GTK2_SIGC++CONFIG_INCLUDE_DIR")],
        ),
        (
            "${${_PYTHON_PREFIX}_Development.Module_FOUND}",
            vec![variable("${_PYTHON_PREFIX}_Development.Module_FOUND")],
        ),
        (
            r#""$ENV{ProgramFiles\(x86\)}/bin""#,
            vec![
                ArgumentPart::EnvVariable("ProgramFiles(x86)".into()),
                text("/bin"),
            ],
        ),
        ("$CACHE{A}", vec![ArgumentPart::CacheVariable("A".into())]),
        ("\"$CPACK_RPM $ENV $\"", vec![text("$CPACK_RPM $ENV $")]),
        (r#""\${A}""#, vec![text("${A}")]),
        ("\"}\"", vec![text("}")]),
        ("\"\"", vec![]),
    ] {
        assert_eq!(parts(written), expected, "{written}");
    }
}

/// CMake parses these, then stops when it runs the command.
#[test]
fn text_cmake_cannot_expand_is_marked() {
    for written in [
        r#""\d""#,
        "\"${A\"",
        "\"${A b}\"",
        "\"${A${B}\"",
        "$foo{A}",
        r"a;\d;b",
    ] {
        let raw = written.trim_matches('"');
        assert_eq!(
            parts(written),
            [ArgumentPart::Invalid(raw.into())],
            "{written}"
        );
    }
}

#[test]
fn source_cmake_refuses_is_an_error_with_its_position() {
    for (source, position) in [
        ("f(a) f(b)", 5),
        ("f\n(a)", 1),
        ("f([[a]]b)", 7),
        ("f(\"a\"\n", 6),
        ("f(\"a", 2),
        ("if(A)\n", 0),
    ] {
        let message = parse(source).unwrap_err().to_string();
        assert!(
            message.ends_with(&format!("byte {position}")),
            "{source:?}: {message}"
        );
    }
}

#[test]
fn positions_and_names_are_kept() {
    let source = "\u{feff}# x\r\nAdd_Library(a\r\n  b.c)\r\n";
    let file = parse(source).unwrap();
    let command = &file.commands[0];
    assert_eq!(command.name, "add_library");
    assert_eq!(command.name_original, "Add_Library");
    assert_eq!(&source[command.span.clone()], "Add_Library(a\r\n  b.c)");
    assert_eq!(command.args_literals(), ["a", "b.c"]);
}

#[test]
fn size_limit_counts_bytes_and_accepts_its_boundary() {
    let comment = |bytes: usize| format!("#{}", "x".repeat(bytes - 1));
    assert!(parse(&comment(MAX_SOURCE_BYTES)).is_ok());
    for source in [
        comment(MAX_SOURCE_BYTES + 1),
        format!("#{}", "é".repeat(MAX_SOURCE_BYTES / 2)),
    ] {
        let message = parse(&source).unwrap_err().to_string();
        assert!(message.contains("source byte budget"), "{message}");
    }
    let largest = ParseLimits::new(4 * MAX_SOURCE_BYTES).unwrap();
    assert!(parse_with_limits(&comment(4 * MAX_SOURCE_BYTES), largest).is_ok());
    for invalid in [0, 4 * MAX_SOURCE_BYTES + 1, usize::MAX] {
        assert!(ParseLimits::new(invalid).is_err());
    }
}

/// Runs on a small stack, so recursion would abort the test process. Each source
/// is near the size limit, so quadratic work would take minutes.
#[test]
fn deep_nesting_needs_neither_stack_nor_quadratic_time() {
    const DEPTH: usize = 200_000;
    let nested =
        |open: &str, close: &str| format!("f({}leaf{})", open.repeat(DEPTH), close.repeat(DEPTH));
    let sources = [
        nested("(", ")"),
        nested("${", "}"),
        nested("$<", ">"),
        nested("[x", "]"),
        nested("${", ""),
        nested("a$", ""),
        nested("a;", ""),
    ];
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            for source in &sources {
                let file = parse(source).unwrap();
                assert_eq!(file.commands.len(), 1);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
