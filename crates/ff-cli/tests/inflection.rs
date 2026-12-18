//! Inflection documents: `ff check` of their bodies and tags, `ff list documents`, `ff export`
//! and `ff edit`.

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::process::{Command, Output};

const LANGUAGES: &str =
    "type: language\nitems:\n  - { code: deu, name: German }\n  - { code: fra, name: French }\n";

const GRAMMAR: &str = "\
type: grammar
language: deu
categories:
  - { tag: mood, name: Mood, tests: [t], values: [ { tag: ind, name: i, tests: [t] }, { tag: sub, name: s, tests: [t] } ] }
  - { tag: tense, name: Tense, tests: [t], values: [ { tag: pres, name: p, tests: [t] }, { tag: past, name: q, tests: [t] } ] }
  - { tag: p, name: Person, tests: [t], values: [ { tag: \"1\", name: a, tests: [t] }, { tag: \"2\", name: b, tests: [t] } ] }
  - { tag: n, name: Number, tests: [t], values: [ { tag: sg, name: s, tests: [t] }, { tag: pl, name: p, tests: [t] } ] }
  - { tag: g, name: Gender, tests: [t], values: [ { tag: m, name: m, tests: [t] }, { tag: f, name: f, tests: [t] } ] }
  - { tag: c, name: Case, tests: [t], values: [ { tag: nom, name: n, tests: [t] }, { tag: dat, name: d, tests: [t] } ] }
classes:
  - { tag: V, name: Verb, kind: word, tests: [t], categories: [mood, tense, p, n] }
  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g, n, c] }
";

/// A document header of type inflection (6 lines, the body starts at line 7).
fn inflection(language: &str, body: &str) -> String {
    format!(
        "document: infl\ntype: inflection\ndata:\n  language: {language}\n  script: latn\n\n{body}"
    )
}

fn lines(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// Runs `ff <args> --path <scratch>` on a directory with the languages, the German grammar and
/// `files`.
fn run(files: &[(&str, String)], args: &[&str]) -> Output {
    let dir = TempDir::new("inflection");
    fs::write(dir.path().join("languages.ff"), LANGUAGES).unwrap();
    fs::write(dir.path().join("grammar.ff"), GRAMMAR).unwrap();
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    let home = TempDir::new("inflection-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    command.output().expect("failed to run ff")
}

/// Exit code and the diagnostics of the document (path reduced to `/i.ff`), without the summary.
fn check(body: &str) -> (Option<i32>, Vec<String>) {
    check_document(&inflection("deu", body))
}

fn check_document(text: &str) -> (Option<i32>, Vec<String>) {
    let output = run(&[("i.ff", text.to_string())], &["check"]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let diagnostics = stdout
        .lines()
        .filter_map(|line| {
            line.split_once("/i.ff")
                .map(|(_, rest)| format!("/i.ff{rest}"))
        })
        .collect();
    (output.status.code(), diagnostics)
}

/// The text after `severity[code]: ` of each diagnostic, with its line: `line code`.
fn short(diagnostics: &[String]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|line| {
            let (position, rest) = line.split_once(": ").unwrap();
            let line_number = position.trim_start_matches("/i.ff:");
            let code = rest.split(['[', ']']).nth(1).unwrap();
            format!("{line_number} {code}")
        })
        .collect()
}

const VALID: &[&str] = &[
    "=== gehen ===",
    "gehen {V} = iść",
    "## ind pres",
    "ich gehe {1 sg}",
    "du gehst {2 sg} [du ge:st] (informal)",
    "## ind past",
    "ich ging {1 sg}",
    "## sub",
    "ich ginge",
    "",
    "=== der Hund ===",
    "der Hund {N m} = pies",
    "## sg",
    "der Hund {nom}",
    "dem Hund {dat}",
    "## pl",
    "die Hunde {nom}",
    "##",
    "Hund {sg nom}",
    "",
    "=== Überraschung ===",
    "Überraschung {N f} = niespodzianka",
];

#[test]
fn a_valid_file_gives_no_diagnostics() {
    assert_eq!(check(&lines(VALID)), (Some(0), vec![]));
}

#[test]
fn free_text_ids_with_spaces_and_unicode_are_accepted() {
    let (code, diagnostics) = check(&lines(&["=== 犬 (der Hund) ===", "Hund {N m} = pies"]));

    assert_eq!((code, diagnostics), (Some(0), vec![]));
}

#[test]
fn an_optional_translation_in_the_header_is_accepted() {
    let text = "document: infl\ntype: inflection\ndata:\n  language: deu\n  script: latn\ntranslation:\n  language: fra\n  script: latn\n\n=== a ===\na {N m} = b\n";

    assert_eq!(check_document(text), (Some(0), vec![]));
}

#[test]
fn an_entry_without_a_lemma_line_is_an_error_at_its_fence() {
    let (code, diagnostics) = check(&lines(&[
        "=== a ===",
        "// only a comment",
        "",
        "=== b ===",
        "b {N} = x",
    ]));

    assert_eq!(code, Some(1));
    assert_eq!(
        diagnostics,
        [
            "/i.ff:7: error[inflection-no-lemma]: entry \"a\" has no lemma line; the first line of an entry is the word or phrase with its {class} tag"
        ]
    );
}

#[test]
fn a_duplicate_entry_id_is_the_generic_duplicate_section_error() {
    let (code, diagnostics) = check(&lines(&[
        "=== a ===",
        "a {N} = x",
        "=== a ===",
        "a {N} = y",
    ]));

    assert_eq!(code, Some(1));
    assert_eq!(
        diagnostics,
        ["/i.ff:9: error[duplicate-section]: section \"a\" appears more than once"]
    );
}

#[test]
fn an_invalid_lemma_tag_is_reported_once_at_the_lemma_line_without_cascade() {
    let (_, diagnostics) = check(&lines(&["=== a ===", "a {Q} = x", "## ind", "x {1}", "y"]));

    assert_eq!(short(&diagnostics), ["8 tag-unknown-class"]);
    assert_eq!(
        diagnostics[0],
        "/i.ff:8: error[tag-unknown-class]: entry \"a\", lemma \"a\": tag {Q} is not valid: \"Q\" is not a class tag; classes of deu: V N"
    );
}

#[test]
fn an_invalid_block_tag_is_reported_once_at_the_hash_line_and_not_in_its_forms() {
    let (_, diagnostics) = check(&lines(&[
        "=== a ===",
        "a {V} = x",
        "## ind zz",
        "ich {1 sg}",
        "du {2 sg}",
        "## ind pres",
        "er {1 sg}",
    ]));

    assert_eq!(short(&diagnostics), ["9 tag-unknown-value"]);
    assert!(
        diagnostics[0].contains("the tag {V ind zz} (lemma {V} + block \"## ind zz\")"),
        "{diagnostics:?}"
    );
}

#[test]
fn an_invalid_line_tag_is_reported_at_the_form_line_with_the_combined_tag() {
    let (_, diagnostics) = check(&lines(&[
        "=== a ===",
        "a {V} = x",
        "## ind pres",
        "ich {1 xx}",
    ]));

    assert_eq!(
        diagnostics,
        [
            "/i.ff:10: error[tag-unknown-value]: entry \"a\", form \"ich\": the tag {V ind pres 1 xx} (lemma {V} + block \"## ind pres\" + line {1 xx}) is not valid: \"xx\" is not a value tag of deu; class V takes: mood: ind sub; tense: pres past; p: 1 2; n: sg pl"
        ]
    );
}

#[test]
fn order_is_checked_across_lemma_block_and_line() {
    let (_, diagnostics) = check(&lines(&["=== a ===", "a {V sg} = x", "## ind", "ich {1}"]));

    // Lemma-level values must come first in the class's category order: `sg` before `ind` is wrong.
    assert_eq!(short(&diagnostics), ["9 tag-category-order"]);
    assert_eq!(
        diagnostics[0],
        "/i.ff:9: error[tag-category-order]: entry \"a\", line \"## ind\": the tag {V sg ind} (lemma {V sg} + block \"## ind\") is not valid: category mood (\"ind\") must come before n; order for class V: mood tense p n"
    );
}

#[test]
fn a_category_repeated_across_parts_is_reported_at_the_later_line() {
    let (_, diagnostics) = check(&lines(&[
        "=== a ===",
        "a {V ind} = x",
        "## sub pres",
        "ich {1}",
    ]));

    assert_eq!(short(&diagnostics), ["9 tag-category-repeated"]);
}

#[test]
fn a_class_token_in_a_block_line_or_a_form_line_is_an_error_without_cascade() {
    let (code, diagnostics) = check(&lines(&[
        "=== a ===",
        "a {V} = x",
        "## ind V",
        "ich {1}",
        "## ind",
        "du {V 2}",
        "er {N}",
    ]));

    assert_eq!(code, Some(1));
    assert_eq!(
        diagnostics,
        [
            "/i.ff:9: error[inflection-class-token]: entry \"a\", line \"## ind V\": class tag \"V\" is written in a ## line; only the lemma line carries the class (this entry's lemma tag is {V})",
            "/i.ff:12: error[inflection-class-token]: entry \"a\", form \"du\": class tag \"V\" is written in a form line; only the lemma line carries the class (this entry's lemma tag is {V})",
            "/i.ff:13: error[inflection-class-token]: entry \"a\", form \"er\": class tag \"N\" is written in a form line; only the lemma line carries the class (this entry's lemma tag is {V})",
        ]
    );
}

#[test]
fn a_lemma_line_without_a_tag_makes_the_first_value_token_an_unknown_class() {
    let (_, diagnostics) = check(&lines(&[
        "=== a ===",
        "a = x",
        "## ind pres",
        "ich {1}",
        "du {2}",
    ]));

    assert_eq!(short(&diagnostics), ["9 tag-unknown-class"]);
}

#[test]
fn a_form_line_with_a_translation_is_an_error_and_has_no_missing_translation_warning() {
    let (code, diagnostics) = check(&lines(&[
        "=== a ===",
        "a {V} = x",
        "ich {1 sg} = I",
        "du {2 sg}",
    ]));

    assert_eq!(code, Some(1));
    assert_eq!(short(&diagnostics), ["9 inflection-form-translation"]);
}

#[test]
fn an_unbalanced_bracket_in_the_lemma_line_is_reported() {
    let (_, diagnostics) = check(&lines(&["=== a ===", "a {V = x"]));

    assert_eq!(
        diagnostics[0],
        "/i.ff:8: error[unbalanced-bracket]: unbalanced {} in \"a {V = x\""
    );
}

#[test]
fn a_language_without_a_grammar_file_gets_no_tag_diagnostics() {
    let text = inflection(
        "fra",
        &lines(&[
            "=== a ===",
            "a {Q ?? zz} = x",
            "## V N zz",
            "x {V ###}",
            "y {1}",
        ]),
    );

    assert_eq!(check_document(&text), (Some(0), vec![]));
}

#[test]
fn comments_are_skipped_everywhere_and_keep_real_line_numbers() {
    let (code, diagnostics) = check(&lines(&[
        "=== a ===",
        "// before the lemma {",
        "a {V} = x",
        "// before the block [",
        "## ind pres",
        "// before a form",
        "//=== b ===",
        "ich {1 zz}",
    ]));

    assert_eq!(code, Some(1));
    assert_eq!(short(&diagnostics), ["14 tag-unknown-value"]);
}

#[test]
fn a_crlf_file_reports_the_same_lines() {
    let text =
        inflection("deu", &lines(&["=== a ===", "a {V} = x", "ich {zz}"])).replace('\n', "\r\n");

    assert_eq!(short(&check_document(&text).1), ["9 tag-unknown-value"]);
}

#[test]
fn tag_errors_exit_with_code_1() {
    assert_eq!(check(&lines(&["=== a ===", "a {Q} = x"])).0, Some(1));
}

#[test]
fn list_documents_counts_entries_as_sections_and_forms_as_items() {
    let output = run(
        &[("i.ff", inflection("deu", &lines(VALID)))],
        &["list", "documents"],
    );

    let text = String::from_utf8(output.stdout).unwrap();
    let row = text.lines().nth(1).unwrap();
    let cells: Vec<&str> = row.split_whitespace().collect();
    assert_eq!(
        &cells[..6],
        ["infl", "inflection", "deu-latn", "-", "3", "8"],
        "{text}"
    );
}

// The editor `true` is a Unix program; on Windows it may not exist.
#[cfg(unix)]
#[test]
fn edit_inflection_opens_the_document_in_the_editor() {
    let output = run(
        &[("i.ff", inflection("deu", &lines(VALID)))],
        &["edit", "inflection", "infl", "--editor", "true"],
    );

    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.starts_with("editing inflection infl (deu-latn -> -) "),
        "{stderr}"
    );
}

#[test]
fn a_lemma_line_without_a_translation_gives_no_warning_with_or_without_a_header_translation() {
    let body = lines(&["=== a ===", "a {N m}", "## sg", "a {nom}"]);
    let with_translation = format!(
        "document: infl\ntype: inflection\ndata:\n  language: deu\n  script: latn\ntranslation:\n  language: fra\n  script: latn\n\n{body}"
    );

    assert_eq!(check(&body), (Some(0), vec![]));
    assert_eq!(check_document(&with_translation), (Some(0), vec![]));
}
