//! `ff export inflection --format yaml|json`.

mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const LANGUAGES: &str = "type: language\nitems:\n  - { code: deu, name: German }\n";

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

const BODY: &str = "\
=== gehen ===
// a comment
gehen {V} [ge:en] = iść; chodzić (verb)
## ind pres
ich gehe {1 sg}
du gehst {2 sg} [du ge:st] (informal; rare)
## ind past
ich ging {1 sg}
=== der Hund ===
der Hund {N m} = pies
## sg
der Hund {nom}
dem Hund {dat}
=== 犬 ===
犬 {N g?} = pies
## sg
犬 {nom}
犬 {zz}
=== Katze ===
Katze = kot
Katzen {pl}
";

const HEADER: &str =
    "document: verbs\ntype: inflection\ndata:\n  language: deu\n  script: latn\n\n";

const YAML: &str = r#"document: verbs
language: deu
script: latn
entries:
- id: gehen
  lemma: gehen
  class: V
  tag: V
  transcription: ge:en
  translation:
  - iść
  - chodzić
  notes:
  - verb
  forms:
  - form: ich gehe
    tag: V ind pres 1 sg
    values:
      mood: ind
      tense: pres
      p: '1'
      n: sg
    notes: []
  - form: du gehst
    tag: V ind pres 2 sg
    values:
      mood: ind
      tense: pres
      p: '2'
      n: sg
    transcription: du ge:st
    notes:
    - informal
    - rare
  - form: ich ging
    tag: V ind past 1 sg
    values:
      mood: ind
      tense: past
      p: '1'
      n: sg
    notes: []
- id: der Hund
  lemma: der Hund
  class: N
  tag: N m
  translation:
  - pies
  notes: []
  forms:
  - form: der Hund
    tag: N m sg nom
    values:
      g: m
      n: sg
      c: nom
    notes: []
  - form: dem Hund
    tag: N m sg dat
    values:
      g: m
      n: sg
      c: dat
    notes: []
- id: 犬
  lemma: 犬
  class: N
  tag: N g?
  translation:
  - pies
  notes: []
  forms:
  - form: 犬
    tag: N g? sg nom
    values:
      g: '?'
      n: sg
      c: nom
    notes: []
  - form: 犬
    tag: N g? sg zz
    notes: []
- id: Katze
  lemma: Katze
  translation:
  - kot
  notes: []
  forms:
  - form: Katzen
    tag: pl
    notes: []
"#;

/// The golden JSON of the entry `犬` (non-ASCII text stays UTF-8, two-space indent).
const JSON_INU: &str = r#"{
  "document": "verbs",
  "language": "deu",
  "script": "latn",
  "entries": [
    {
      "id": "犬",
      "lemma": "犬",
      "class": "N",
      "tag": "N g?",
      "translation": [
        "pies"
      ],
      "notes": [],
      "forms": [
        {
          "form": "犬",
          "tag": "N g? sg nom",
          "values": {
            "g": "?",
            "n": "sg",
            "c": "nom"
          },
          "notes": []
        },
        {
          "form": "犬",
          "tag": "N g? sg zz",
          "notes": []
        }
      ]
    }
  ]
}
"#;

/// Runs `ff export inflection <args> --path <scratch>` on a directory holding the languages, the
/// German grammar (unless `grammar` is false) and `verbs.ff` with `text`; `after` runs on the
/// scratch directory when the command is done.
fn export_in<T>(
    text: &str,
    grammar: bool,
    args: &[&str],
    after: impl FnOnce(&Path, &Output) -> T,
) -> T {
    let dir = TempDir::new("export-inflection");
    fs::write(dir.path().join("languages.ff"), LANGUAGES).unwrap();
    if grammar {
        fs::write(dir.path().join("grammar.ff"), GRAMMAR).unwrap();
    }
    fs::write(dir.path().join("verbs.ff"), text).unwrap();
    let home = TempDir::new("export-inflection-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("export")
        .args(args)
        .arg("--path")
        .arg(dir.path());
    isolate_environment(&mut command, home.path());
    let output = command.output().expect("failed to run ff");
    after(dir.path(), &output)
}

fn export(args: &[&str]) -> Output {
    export_in(&format!("{HEADER}{BODY}"), true, args, |_, output| {
        output.clone()
    })
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn yaml_golden_output_for_the_whole_document() {
    let output = export(&["inflection", "verbs", "--format", "yaml"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output), YAML);
    assert!(stderr_of(&output).starts_with("exporting inflection verbs (deu-latn -> -) "));
}

#[test]
fn json_golden_output_for_one_entry_selected_by_id() {
    let output = export(&["inflection", "verbs", "--format", "json", "-s", "犬"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output), JSON_INU);
}

#[test]
fn yaml_and_json_carry_the_same_data() {
    let yaml = stdout_of(&export(&["inflection", "verbs", "--format", "yaml"]));
    let json = stdout_of(&export(&["inflection", "verbs", "--format", "json"]));

    let from_yaml: serde_json::Value = serde_norway::from_str(&yaml).unwrap();
    let from_json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(from_yaml, from_json);
    assert!(json.ends_with("}\n") && !json.ends_with("\n\n"));
    assert!(!json.contains("\\u"), "no unicode escapes");
    assert!(
        !yaml.contains("null"),
        "absent values are omitted, never null"
    );
}

#[test]
fn several_ids_keep_file_order_and_comments_never_appear() {
    let output = export(&[
        "inflection",
        "verbs",
        "--format",
        "json",
        "-s",
        "Katze,gehen",
    ]);

    let json: serde_json::Value = serde_json::from_str(&stdout_of(&output)).unwrap();
    let ids: Vec<&str> = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["gehen", "Katze"]);
    assert!(!stdout_of(&output).contains("comment"));
}

#[test]
fn an_unknown_entry_id_is_a_usage_error() {
    let output = export(&["inflection", "verbs", "--format", "json", "-s", "nope"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
/// The fixture has two tag errors: `{zz}` in the entry 犬 and a form tag on a lemma without a class.
fn a_form_with_an_invalid_tag_has_no_values_and_the_hint_counts_the_errors() {
    let output = export(&["inflection", "verbs", "--format", "json", "-s", "犬"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stderr_of(&output).lines().last(),
        Some("2 errors, 0 warnings; run ff check")
    );
}

#[test]
fn without_a_grammar_file_the_values_are_left_out() {
    let text = format!("{HEADER}{BODY}");
    export_in(
        &text,
        false,
        &["inflection", "verbs", "--format", "json"],
        |_, output| {
            assert_eq!(output.status.code(), Some(0));
            let json: serde_json::Value = serde_json::from_str(&stdout_of(output)).unwrap();
            let first_form = &json["entries"][0]["forms"][0];
            assert_eq!(first_form["tag"], "V ind pres 1 sg");
            assert!(first_form.get("values").is_none());
        },
    );
}

#[test]
fn a_crlf_source_exports_the_same_text() {
    let text = format!("{HEADER}{BODY}").replace('\n', "\r\n");
    export_in(
        &text,
        true,
        &["inflection", "verbs", "--format", "yaml"],
        |_, output| {
            assert_eq!(stdout_of(output), YAML);
            assert!(!stdout_of(output).contains('\r'));
        },
    );
}

#[test]
fn the_format_is_required_for_inflection_documents() {
    let output = export(&["inflection", "verbs"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        stderr_of(&output).contains("--format"),
        "{}",
        stderr_of(&output)
    );
}

#[test]
fn an_unknown_format_is_a_usage_error_that_lists_yaml_and_json() {
    let output = export(&["inflection", "verbs", "--format", "csv"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr_of(&output).contains("[possible values: yaml, json]"),
        "{}",
        stderr_of(&output)
    );
}

#[test]
fn the_format_is_not_allowed_for_vocabulary_and_model_documents() {
    for doc_type in ["vocabulary", "model"] {
        let output = export(&[doc_type, "verbs", "--format", "json"]);

        assert_eq!(output.status.code(), Some(2), "{doc_type}");
        assert!(
            stderr_of(&output).contains("--format is only for inflection"),
            "{}",
            stderr_of(&output)
        );
    }
}

#[test]
fn output_to_a_file_a_directory_and_force() {
    let dir = TempDir::new("export-inflection-out");
    let file = dir.path().join("out.yaml");
    let file_arg = file.to_str().unwrap().to_string();

    let written = export(&["inflection", "verbs", "--format", "yaml", "-o", &file_arg]);
    assert_eq!(written.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&file).unwrap(), YAML);

    let refused = export(&["inflection", "verbs", "--format", "json", "-o", &file_arg]);
    assert_eq!(refused.status.code(), Some(4));
    assert_eq!(fs::read_to_string(&file).unwrap(), YAML);

    let forced = export(&[
        "inflection",
        "verbs",
        "--format",
        "json",
        "-o",
        &file_arg,
        "--force",
    ]);
    assert_eq!(forced.status.code(), Some(0));
    assert!(fs::read_to_string(&file).unwrap().starts_with('{'));

    let directory = format!("{}{}", dir.path().display(), std::path::MAIN_SEPARATOR);
    for (format, name) in [("yaml", "verbs.yaml"), ("json", "verbs.json")] {
        let output = export(&["inflection", "--format", format, "-o", &directory]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr_of(&output));
        assert!(dir.path().join(name).is_file(), "{name}");
    }
}

#[test]
fn export_all_needs_a_directory() {
    let output = export(&["inflection", "--format", "json"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}
