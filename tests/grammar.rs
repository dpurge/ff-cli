//! `ff check` on grammar definition files (`type: grammar`).

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::process::Command;

const LANGUAGES: &str = "type: language\nitems:\n  - { code: deu, name: German }\n";

const GERMAN: &str = "\
type: grammar
language: deu
categories:
  - tag: g
    name: Gender
    tests: [ \"Check the article\" ]
    values:
      - { tag: m, name: masculine, tests: [ \"Takes *der*\" ] }
      - { tag: f, name: feminine, tests: [ \"Takes *die*\" ] }
classes:
  - tag: N
    name: Noun
    kind: word
    tests: [ \"Names a thing\" ]
    categories: [g]
";

/// Runs `ff check` on a scratch directory holding `files` and returns exit code and the lines of
/// stdout with the scratch directory removed from the paths.
fn check(files: &[(&str, &str)]) -> (Option<i32>, Vec<String>) {
    let dir = TempDir::new("grammar");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    let home = TempDir::new("grammar-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("check")
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    let output = command.output().expect("failed to run ff");
    let prefix = format!("{}", dir.path().display());
    let lines = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| line.replace(&prefix, "").replace('\\', "/"))
        .collect();
    (output.status.code(), lines)
}

fn problems_of(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .map(String::as_str)
        .filter(|line| {
            !line.contains("no-definition-files")
                && !line.contains(" errors, ")
                && !line.contains(" error, ")
        })
        .collect()
}

#[test]
fn a_valid_grammar_file_gives_no_problems() {
    let (code, lines) = check(&[("l.ff", LANGUAGES), ("deu.ff", GERMAN)]);

    assert_eq!(code, Some(0));
    assert_eq!(problems_of(&lines), Vec::<&str>::new());
}

#[test]
fn a_crlf_grammar_file_reports_real_lines() {
    let text = GERMAN
        .replace("kind: word", "kind: sentence")
        .replace('\n', "\r\n");
    let (code, lines) = check(&[("l.ff", LANGUAGES), ("deu.ff", &text)]);

    assert_eq!(code, Some(1));
    assert_eq!(
        problems_of(&lines),
        [
            "/deu.ff:11: error[grammar-unknown-kind]: class \"N\" has kind \"sentence\"; use word or phrase"
        ]
    );
}

#[test]
fn a_second_grammar_file_for_a_language_is_reported_at_the_second_file() {
    let (code, lines) = check(&[("l.ff", LANGUAGES), ("a.ff", GERMAN), ("b.ff", GERMAN)]);

    assert_eq!(code, Some(1));
    assert_eq!(
        problems_of(&lines),
        [
            "/b.ff:2: error[grammar-duplicate-file]: language \"deu\" already has a grammar file at /a.ff:2"
        ]
    );
}

#[test]
fn a_grammar_for_an_undeclared_language_is_an_error_only_when_languages_are_defined() {
    let other = GERMAN.replace("language: deu", "language: fra");

    let (code, lines) = check(&[("l.ff", LANGUAGES), ("fra.ff", &other)]);
    assert_eq!(code, Some(1));
    assert_eq!(
        problems_of(&lines),
        [
            "/fra.ff:2: error[undefined-language]: language \"fra\" is not defined in any language file"
        ]
    );

    let (code, lines) = check(&[("fra.ff", &other)]);
    assert_eq!(code, Some(0));
    assert_eq!(problems_of(&lines), Vec::<&str>::new());
}

#[test]
fn a_broken_grammar_file_is_a_definition_error_with_its_line() {
    let (code, lines) = check(&[("deu.ff", "type: grammar\nlanguage: [\n")]);

    assert_eq!(code, Some(1));
    assert!(problems_of(&lines)[0].contains("deu.ff:"));
    assert!(
        problems_of(&lines)[0].contains("error[definition-invalid]"),
        "{lines:?}"
    );
}
