//! `ff list inflections`.

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::process::{Command, Output};

const INFLECTIONS: &str = "\
document: verbs
type: inflection
data:
  language: deu
  script: latn

=== gehen ===
// not listed
gehen {V} = iść
## ind pres
ich gehe {1 sg}
du gehst {2 sg}
=== der Hund ===
der Hund
## sg
der Hund {nom}
=== 犬 ===
犬 {N m} [inu] = pies
=== sein ===
sein {V} = być
";

const OTHER: &str = "\
document: more
type: inflection
data:
  language: fra
  script: latn

=== être ===
être {V} = być
## ind
je suis {1}
";

const VOCABULARY: &str = "document: vocab\ntype: vocabulary\ndata:\n  language: deu\n  script: latn\n\n=== a01 ===\nHaus {n = dom\n";

/// Runs `ff list inflections <args> --path <scratch>` and returns the output and the scratch path.
fn list(files: &[(&str, String)], args: &[&str]) -> (Output, String) {
    let dir = TempDir::new("list-inflections");
    for (name, content) in files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    let home = TempDir::new("list-inflections-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["list", "inflections"])
        .args(args)
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    let output = command.output().expect("failed to run ff");
    (output, dir.path().display().to_string())
}

fn files() -> Vec<(&'static str, String)> {
    vec![
        ("a-verbs.ff", INFLECTIONS.to_string()),
        ("b-more.ff", OTHER.to_string()),
        ("c-vocab.ff", VOCABULARY.to_string()),
    ]
}

/// Stdout with the scratch directory removed from the paths.
fn stdout_of(output: &Output, scratch: &str) -> String {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .replace(scratch, "")
        .replace('\\', "/")
}

const ALL: &str = "\
DOCUMENT  ID        LEMMA     TAG  FORMS  PATH
verbs     gehen     gehen     V    2      /a-verbs.ff
verbs     der Hund  der Hund       1      /a-verbs.ff
verbs     犬         犬         N m  0      /a-verbs.ff
verbs     sein      sein      V    0      /a-verbs.ff
more      être      être      V    1      /b-more.ff
";

#[test]
fn lists_one_row_per_entry_in_path_then_file_order_without_comments_or_other_types() {
    let (output, scratch) = list(&files(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output, &scratch), ALL);
    assert!(!stdout_of(&output, &scratch).contains("comment"));
    assert!(!stdout_of(&output, &scratch).contains("Haus"));
}

#[test]
fn the_stderr_hint_counts_the_problems_like_the_other_lists() {
    let (output, _) = list(&files(), &[]);

    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "1 error, 1 warning; run ff check\n"
    );
}

#[test]
fn language_and_document_filters_narrow_the_rows() {
    let (by_language, scratch) = list(&files(), &["-l", "fra"]);
    assert!(stdout_of(&by_language, &scratch).contains("être"));
    assert_eq!(stdout_of(&by_language, &scratch).lines().count(), 2);

    let (by_flag, scratch) = list(&files(), &["-d", "verbs"]);
    assert_eq!(stdout_of(&by_flag, &scratch).lines().count(), 5);
    let (positional, scratch) = list(&files(), &["more"]);
    assert_eq!(stdout_of(&positional, &scratch).lines().count(), 2);
}

#[test]
fn the_section_option_selects_entries_by_exact_id() {
    let (output, scratch) = list(&files(), &["-s", "sein,der Hund"]);

    assert_eq!(
        stdout_of(&output, &scratch),
        "\
DOCUMENT  ID        LEMMA     TAG  FORMS  PATH
verbs     der Hund  der Hund       1      /a-verbs.ff
verbs     sein      sein      V    0      /a-verbs.ff
"
    );
}

#[test]
fn an_unknown_entry_id_is_a_usage_error() {
    let (output, _) = list(&files(), &["-s", "nope"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn zero_matches_print_nothing_and_exit_0() {
    let (output, _) = list(&files(), &["-l", "xxx"]);

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
}

#[test]
fn a_crlf_file_lists_the_same_rows() {
    let crlf = vec![("a-verbs.ff", INFLECTIONS.replace('\n', "\r\n"))];
    let (output, scratch) = list(&crlf, &[]);

    let text = stdout_of(&output, &scratch);
    assert_eq!(text.lines().count(), 5);
    assert!(text.contains("gehen     gehen     V    2"), "{text}");
}
