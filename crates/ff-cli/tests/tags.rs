//! `ff check` on the `{...}` tags of vocabulary lines.

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::process::Command;

const LANGUAGES: &str =
    "type: language\nitems:\n  - { code: deu, name: German }\n  - { code: fra, name: French }\n";

const GRAMMAR: &str = "\
type: grammar
language: deu
categories:
  - { tag: g, name: Gender, tests: [t], values: [ { tag: m, name: m, tests: [t] }, { tag: f, name: f, tests: [t] } ] }
  - { tag: n, name: Number, tests: [t], values: [ { tag: sg, name: s, tests: [t] }, { tag: pl, name: p, tests: [t] } ] }
  - { tag: irr, name: Irregular, tests: [t], values: [ { tag: irr_v, name: i, tests: [t] } ] }
classes:
  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g, n] }
  - { tag: NP, name: Noun phrase, kind: phrase, tests: [t], categories: [g, n] }
  - { tag: V, name: Verb, kind: word, tests: [t], categories: [irr] }
";

fn document(name: &str, language: &str, doc_type: &str, body: &str) -> String {
    format!(
        "document: {name}\ntype: {doc_type}\ndata:\n  language: {language}\n  script: latn\n\n=== a01 ===\n{body}"
    )
}

/// Runs `ff check <extra args>` on a scratch directory with the languages, the German grammar and
/// `files`. Returns the exit code and the diagnostics of the `.ff` files (path reduced to its
/// file name) without the summary line.
fn check(files: &[(&str, String)], extra: &[&str]) -> (Option<i32>, Vec<String>) {
    let dir = TempDir::new("tags");
    fs::write(dir.path().join("languages.ff"), LANGUAGES).unwrap();
    fs::write(dir.path().join("grammar.ff"), GRAMMAR).unwrap();
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    let home = TempDir::new("tags-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("check")
        .args(extra)
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    let output = command.output().expect("failed to run ff");
    let prefix = format!("{}", dir.path().display());
    let lines = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| line.replace(&prefix, "").replace('\\', "/"))
        .filter(|line| line.contains(": error[") || line.contains(": warning[tag"))
        .collect();
    (output.status.code(), lines)
}

fn german(body: &str) -> Vec<(&'static str, String)> {
    vec![("v.ff", document("v", "deu", "vocabulary", body))]
}

#[test]
fn valid_tags_give_no_diagnostics() {
    let body = "a {N} = b\nc {N m sg} = d\ne {N sg} = f\ng {N g? sg} = h\ni {NP} = j\nk {V irr_v} = l\nm {V irr?} = n\nplain = x\n";

    assert_eq!(check(&german(body), &[]), (Some(0), vec![]));
}

#[test]
fn each_error_kind_has_its_code_message_and_line() {
    let body = "\
a {f} = x
b {N zz} = x
c {N irr_v} = x
d {N sg m} = x
e {N m f} = x
";
    let (code, lines) = check(&german(body), &[]);

    assert_eq!(code, Some(1));
    assert_eq!(
        lines,
        [
            "/v.ff:8: error[tag-unknown-class]: tag {f} (deu): \"f\" is not a class tag (it is a category or value tag; the tag must start with a class tag); classes of deu: N NP V",
            "/v.ff:9: error[tag-unknown-value]: tag {N zz} (deu): \"zz\" is not a value tag of deu; class N takes: g: m f; n: sg pl",
            "/v.ff:10: error[tag-category-not-applicable]: tag {N irr_v} (deu): \"irr_v\" belongs to category irr, which class N does not use; categories of N in order: g n",
            "/v.ff:11: error[tag-category-order]: tag {N sg m} (deu): category g (\"m\") must come before n; order for class N: g n",
            "/v.ff:12: error[tag-category-repeated]: tag {N m f} (deu): \"f\" gives category g a second time; each category may appear once (order for class N: g n)",
        ]
    );
}

#[test]
fn a_tag_with_several_problems_gives_one_diagnostic_for_the_first() {
    let (_, lines) = check(&german("a {Q zz m m} = x\n"), &[]);

    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("tag-unknown-class"), "{lines:?}");
}

#[test]
fn tags_are_case_sensitive() {
    let (_, lines) = check(&german("a {n} = x\nb {N M} = x\n"), &[]);

    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("tag-unknown-class"));
    assert!(lines[1].contains("tag-unknown-value"));
}

#[test]
fn a_language_without_a_grammar_file_is_not_checked_at_all() {
    let files = vec![(
        "v.ff",
        document("v", "fra", "vocabulary", "a {zz ?? m} = x\n"),
    )];

    assert_eq!(check(&files, &[]), (Some(0), vec![]));
}

#[test]
fn only_the_documents_of_a_language_with_a_grammar_are_checked() {
    let files = vec![
        ("v.ff", document("v", "deu", "vocabulary", "a {zz} = x\n")),
        ("w.ff", document("w", "fra", "vocabulary", "a {zz} = x\n")),
    ];
    let (code, lines) = check(&files, &[]);

    assert_eq!(code, Some(1));
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with("/v.ff:8: error[tag-unknown-class]"),
        "{lines:?}"
    );
}

#[test]
fn comment_lines_do_not_shift_the_line_of_a_bad_tag() {
    let (_, lines) = check(&german("// a comment {\n\n// another\na {zz} = x\n"), &[]);

    assert!(
        lines[0].starts_with("/v.ff:11: error[tag-unknown-class]"),
        "{lines:?}"
    );
}

#[test]
fn a_crlf_file_reports_the_same_line() {
    let text = document("v", "deu", "vocabulary", "a = x\nb {zz} = x\n").replace('\n', "\r\n");
    let (_, lines) = check(&[("v.ff", text)], &[]);

    assert!(
        lines[0].starts_with("/v.ff:9: error[tag-unknown-class]"),
        "{lines:?}"
    );
}

#[test]
fn model_bodies_are_not_tag_checked() {
    let files = vec![("m.ff", document("m", "deu", "model", "a {zz} = x\nb = y\n"))];
    let (code, lines) = check(&files, &[]);

    assert_eq!(code, Some(0), "{lines:?}");
    assert!(lines.iter().all(|line| !line.contains("tag-")), "{lines:?}");
}

#[test]
fn a_selection_that_excludes_the_bad_document_prints_no_tag_error() {
    let files = vec![
        ("v.ff", document("v", "deu", "vocabulary", "a {zz} = x\n")),
        ("w.ff", document("w", "deu", "vocabulary", "a {N} = x\n")),
    ];

    assert_eq!(check(&files, &["w"]), (Some(0), vec![]));
    assert_eq!(check(&files, &["v"]).0, Some(1));
}
