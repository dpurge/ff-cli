mod common;

use common::{TempDir, isolate_environment};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const DATA: &str = "tests/fixtures/data";
const HEADER_ROW: &str = "Phrase\tGrammar\tTranscription\tTranslation\tNotes\n";

/// Runs `ff export <args>` from the crate root with an isolated environment.
fn export(args: &[&str]) -> Output {
    let home = TempDir::new("export");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("export")
        .args(args);
    isolate_environment(&mut command, home.path());
    command.output().expect("failed to run ff")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_with_slashes(output: &Output) -> String {
    String::from_utf8(output.stderr.clone())
        .unwrap()
        .replace('\\', "/")
}

const HSK_ENG_PATH: &str = "tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff";
const NARROW_HINT: &str = "narrow with --language/--translation/--script";

#[test]
fn exports_the_selected_document_as_exact_bytes() {
    let output = export(&["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        format!(
            "{HEADER_ROW}\
             # === v01 ===\n\
             你好\tinterj\tnǐ hǎo\thello; hi\tgreeting\n\
             的\t\tde\tof; ~'s\tpossessive particle\n\
             们\t\t-men\t\t\n\
             # === v02 ===\n\
             谢谢\tv\t\tthank you; thanks\t\n\
             了\t\tle\t\tcompleted action marker\n"
        )
    );
}

#[test]
fn the_identification_line_comes_first_and_the_diagnostics_hint_after_it() {
    let output = export(&["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA]);

    assert_eq!(
        stderr_with_slashes(&output),
        format!(
            "exporting vocabulary demo-hsk (cmn-hans -> eng-latn) {HSK_ENG_PATH}\n\
             0 errors, 1 warning; run ff check\n"
        )
    );
}

#[test]
fn a_document_without_problems_prints_only_the_identification_line() {
    let output = export(&["vocabulary", "demo-heb", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stderr_with_slashes(&output),
        "exporting vocabulary demo-heb (heb-hebr -> eng-latn) tests/fixtures/data/heb-hebr/demo-vocabulary-eng-latn.ff\n"
    );
}

#[test]
fn a_crlf_source_exports_with_lf_only() {
    let output = export(&["vocabulary", "demo-heb", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert!(!output.stdout.contains(&b'\r'));
    assert_eq!(
        stdout_of(&output),
        format!(
            "{HEADER_ROW}\
             # === a01 ===\n\
             אוֹמֵר\t\t\tsays\t\n\
             מֵבִין\t\t\tunderstands\t\n\
             # === a02 ===\n\
             מִצְטַעֵר\t\t\tis sorry\t\n"
        )
    );
}

#[test]
fn a_tab_inside_a_field_becomes_a_space() {
    let output = export(&["vocabulary", "demo-tab", "-p", "tests/fixtures/export/tab"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        format!("{HEADER_ROW}# === t01 ===\nred car\tn\t\tczerwony samochod\tnote one\n")
    );
}

#[test]
fn several_matches_use_the_first_by_path_and_say_how_many_others_matched() {
    let output = export(&["vocabulary", "demo-hsk", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout_of(&output).contains("你好\tinterj\tnǐ hǎo\thello; hi\tgreeting\n"));
    assert_eq!(
        stderr_with_slashes(&output),
        format!(
            "exporting vocabulary demo-hsk (cmn-hans -> eng-latn) {HSK_ENG_PATH}; 1 more match, {NARROW_HINT}\n\
             0 errors, 1 warning; run ff check\n"
        )
    );
}

const MULTI: &str = "tests/fixtures/export/multi";

#[test]
fn the_extra_match_count_uses_the_plural_and_filters_pick_another_document() {
    let all = export(&["vocabulary", "demo-multi", "-p", MULTI]);
    assert_eq!(all.status.code(), Some(0));
    assert_eq!(
        stderr_with_slashes(&all),
        format!(
            "exporting vocabulary demo-multi (tur-cyrl -> eng-latn) {MULTI}/a-cyrl/demo-multi.ff; 2 more matches, {NARROW_HINT}\n"
        )
    );

    let latin = export(&["vocabulary", "demo-multi", "--script", "latn", "-p", MULTI]);
    assert_eq!(
        stderr_with_slashes(&latin),
        format!(
            "exporting vocabulary demo-multi (tur-latn -> eng-latn) {MULTI}/b-latn/demo-multi.ff; 1 more match, {NARROW_HINT}\n"
        )
    );

    let polish = export(&["vocabulary", "demo-multi", "-t", "pol", "-p", MULTI]);
    assert_eq!(
        stderr_with_slashes(&polish),
        format!(
            "exporting vocabulary demo-multi (tur-latn -> pol-latn) {MULTI}/c-latn/demo-multi.ff\n"
        )
    );
    assert_eq!(
        stdout_of(&polish),
        format!("{HEADER_ROW}# === s1 ===\nselam\t\t\tczesc\t\n")
    );
}

#[test]
fn no_match_exits_2_with_the_hint() {
    let output = export(&["vocabulary", "demo-hsk", "-l", "heb", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    assert_eq!(
        stderr_with_slashes(&output),
        "ff: error: no document matches 'demo-hsk' with --language heb; run `ff list documents` to see what is available\n"
    );
}

#[test]
fn only_documents_of_the_given_type_are_considered() {
    let output = export(&["model", "demo-hsk", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    assert_eq!(
        stderr_with_slashes(&output),
        "ff: error: no document matches 'demo-hsk'; run `ff list documents` to see what is available\n"
    );
}

#[test]
fn export_all_to_stdout_is_refused() {
    let output = export(&["vocabulary", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    assert_eq!(
        stderr_with_slashes(&output),
        "ff: error: exporting all vocabulary documents needs -o DIR/ (a directory); stdout is not supported\n"
    );
}

#[test]
fn a_missing_or_unknown_type_is_a_usage_error_listing_the_valid_types() {
    for args in [
        &["-p", DATA][..],
        &["demo-hsk", "-p", DATA][..],
        &["nonsense", "demo-hsk", "-p", DATA][..],
    ] {
        let output = export(args);
        let stderr = stderr_with_slashes(&output);

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(stdout_of(&output), "", "{args:?}");
        assert!(
            stderr.contains("vocabulary") && stderr.contains("dialog") && stderr.contains("model"),
            "{args:?}: {stderr}"
        );
    }
}

#[test]
fn document_and_the_option_together_is_a_usage_error() {
    let output = export(&["vocabulary", "demo-hsk", "-d", "demo-hsk", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
}

#[test]
fn a_model_exports_with_an_empty_grammar_column() {
    let output = export(&[
        "model",
        "demo-model-tab",
        "-p",
        "tests/fixtures/export/model",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        format!(
            "{HEADER_ROW}\
             # === m01 ===\n\
             red car\t\trd\tczerwony samochod; auto\tnote one; note two\n\
             bare\t\t\t\t\n\
             # === m02 ===\n\
             second\t\t\tdrugi\t\n"
        )
    );
    assert!(stderr_with_slashes(&output).starts_with(
        "exporting model demo-model-tab (eng-latn -> pol-latn) tests/fixtures/export/model/demo-model-tab.ff\n"
    ));
}

#[test]
fn a_model_from_the_shared_fixtures_exports_too() {
    let output = export(&["model", "demo-model", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        format!(
            "{HEADER_ROW}# === m01 ===\nשלום\t\tshalom\tpeace; hello\tgreeting\nתודה\t\t\tthanks\t\n"
        )
    );
}

#[test]
fn text_and_dialog_have_no_csv_format() {
    for (doc_type, id) in [("text", "demo-cmn"), ("dialog", "demo-isaenko")] {
        let output = export(&[doc_type, id, "-p", DATA]);

        assert_eq!(output.status.code(), Some(2), "{id}");
        assert_eq!(stdout_of(&output), "", "{id}");
        assert_eq!(
            stderr_with_slashes(&output),
            format!(
                "ff: error: export supports vocabulary and model documents only ({id} is a {doc_type}); text and dialog have no CSV format\n"
            ),
            "{id}"
        );
    }
}

const MIXED: &str = "tests/fixtures/export/mixed";

#[test]
fn the_type_picks_among_documents_with_the_same_id() {
    let output = export(&["vocabulary", "demo-mixed", "-p", MIXED]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        format!("{HEADER_ROW}# === v1 ===\nhalo\t\t\thello\t\n")
    );
    assert_eq!(
        stderr_with_slashes(&output),
        format!("exporting vocabulary demo-mixed (ind-latn -> -) {MIXED}/c-vocabulary.ff\n")
    );
}

#[test]
fn a_document_id_equal_to_a_type_name_works_after_the_type_and_with_the_option() {
    let typename = "tests/fixtures/export/typename";
    let expected = format!("{HEADER_ROW}# === s1 ===\nword\t\t\tslowo\t\n");

    for args in [
        &["vocabulary", "vocabulary", "-p", typename][..],
        &["vocabulary", "-d", "vocabulary", "-p", typename][..],
    ] {
        let output = export(args);

        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(stdout_of(&output), expected, "{args:?}");
    }
}

#[test]
fn a_single_word_after_export_is_the_type_never_the_document() {
    let output = export(&["vocabulary", "-p", "tests/fixtures/export/typename"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    assert!(stderr_with_slashes(&output).contains("exporting all vocabulary documents"));
}

const SECTIONS: &str = "tests/fixtures/export/sections";

/// The `# === id ===` comment rows of a CSV, in order.
fn section_rows(csv: &str) -> Vec<&str> {
    csv.lines()
        .filter(|line| line.starts_with("# === "))
        .collect()
}

#[test]
fn repeated_and_comma_separated_sections_are_written_in_file_order_without_duplicates() {
    let output = export(&[
        "vocabulary",
        "demo-sections",
        "-s",
        "s05,s03",
        "--section",
        "s05",
        "-s",
        "s01",
        "-p",
        SECTIONS,
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        section_rows(&stdout_of(&output)),
        ["# === s01 ===", "# === s03 ===", "# === s05 ==="]
    );
}

#[test]
fn a_selected_id_matches_every_section_with_that_id() {
    let output = export(&["vocabulary", "demo-sections", "-s", "s02", "-p", SECTIONS]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_of(&output),
        format!("{HEADER_ROW}# === s02 ===\nw02\t\t\tt02\t\n# === s02 ===\nagain\t\t\ttwice\t\n")
    );
}

#[test]
fn without_sections_every_section_is_written() {
    let output = export(&["vocabulary", "demo-sections", "-p", SECTIONS]);

    assert_eq!(section_rows(&stdout_of(&output)).len(), 26);
}

#[test]
fn an_unknown_section_lists_the_first_20_ids_and_the_total() {
    let output = export(&[
        "vocabulary",
        "demo-sections",
        "-s",
        "s01,nope",
        "-p",
        SECTIONS,
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout_of(&output), "");
    let ids: Vec<String> = (1..=20).map(|n| format!("s{n:02}")).collect();
    assert_eq!(
        stderr_with_slashes(&output),
        format!(
            "ff: error: section 'nope' not found in demo-sections \
             ({SECTIONS}/demo-sections.ff); section ids: {}, ... and 5 more (25 total)\n",
            ids.join(", ")
        )
    );
}

#[test]
fn an_unknown_section_of_a_small_document_lists_all_ids() {
    let output = export(&[
        "vocabulary",
        "demo-hsk",
        "-t",
        "eng",
        "-s",
        "v03",
        "-p",
        DATA,
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr_with_slashes(&output),
        format!(
            "ff: error: section 'v03' not found in demo-hsk ({HSK_ENG_PATH}); \
             section ids: v01, v02\n"
        )
    );
}

#[test]
fn sections_of_a_model_are_selected_too() {
    let output = export(&[
        "model",
        "demo-model-tab",
        "-s",
        "m02",
        "-p",
        "tests/fixtures/export/model",
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(section_rows(&stdout_of(&output)), ["# === m02 ==="]);
}

const ALL: &str = "tests/fixtures/export/all";
const HSK_ENG_CSV: &str = "demo-vocabulary-eng-latn.csv";
const HSK_POL_CSV: &str = "demo-vocabulary-pol-latn.csv";

fn text_of(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

/// The directory as an `-o DIR/` argument: absolute, with a trailing separator.
fn dir_argument(dir: &TempDir) -> String {
    format!("{}{}", dir.path().display(), std::path::MAIN_SEPARATOR)
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn output_file_gets_the_same_bytes_as_stdout() {
    let dir = TempDir::new("out-file");
    let target = dir.path().join("x.csv");
    let target_arg = target.to_str().unwrap();

    let output = export(&[
        "vocabulary",
        "demo-hsk",
        "-t",
        "eng",
        "-o",
        target_arg,
        "-p",
        DATA,
    ]);
    let to_stdout = export(&["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output), "");
    assert_eq!(text_of(&target), stdout_of(&to_stdout));
    assert_eq!(
        stderr_with_slashes(&output),
        stderr_with_slashes(&to_stdout)
    );
}

#[test]
fn output_directory_gets_the_file_stem_of_the_document_with_csv() {
    let dir = TempDir::new("out-dir");
    let with_separator = dir_argument(&dir);
    let without_separator = dir.path().to_str().unwrap().to_string();

    for argument in [&with_separator, &without_separator] {
        let output = export(&[
            "vocabulary",
            "demo-hsk",
            "-t",
            "eng",
            "-o",
            argument,
            "-p",
            DATA,
        ]);
        assert_eq!(output.status.code(), Some(0), "{argument}");
        assert_eq!(file_names(dir.path()), [HSK_ENG_CSV], "{argument}");
        fs::remove_file(dir.path().join(HSK_ENG_CSV)).unwrap();
    }
}

#[test]
fn an_existing_file_is_refused_unchanged_until_force_overwrites_it() {
    let dir = TempDir::new("out-force");
    let target = dir.path().join("x.csv");
    let target_arg = target.to_str().unwrap();
    fs::write(
        &target,
        "old content that is longer than the new header row of nothing",
    )
    .unwrap();
    let args = ["vocabulary", "demo-heb", "-o", target_arg, "-p", DATA];

    let refused = export(&args);

    assert_eq!(refused.status.code(), Some(4));
    assert_eq!(
        stderr_with_slashes(&refused),
        format!(
            "ff: error: {} already exists; use --force to overwrite\n",
            target_arg.replace('\\', "/")
        )
    );
    assert!(text_of(&target).starts_with("old content"));

    let forced = export(&[&args[..], &["--force"]].concat());

    assert_eq!(forced.status.code(), Some(0));
    let to_stdout = export(&["vocabulary", "demo-heb", "-p", DATA]);
    assert_eq!(text_of(&target), stdout_of(&to_stdout));
}

#[test]
fn force_without_output_is_ignored() {
    let output = export(&["vocabulary", "demo-heb", "--force", "-p", DATA]);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout_of(&output).starts_with(HEADER_ROW));
}

#[test]
fn a_missing_parent_or_output_directory_is_exit_4_and_nothing_is_created() {
    let dir = TempDir::new("out-missing");
    let missing = dir.path().join("missing");
    let file_in_missing = missing.join("x.csv");
    let directory_argument = format!("{}{}", missing.display(), std::path::MAIN_SEPARATOR);

    for (argument, expected) in [
        (
            file_in_missing.to_str().unwrap().to_string(),
            "cannot write",
        ),
        (directory_argument, "output directory"),
    ] {
        let output = export(&["vocabulary", "demo-heb", "-o", &argument, "-p", DATA]);
        assert_eq!(output.status.code(), Some(4), "{argument}");
        assert!(
            stderr_with_slashes(&output).contains(expected),
            "{argument}"
        );
        assert!(!missing.exists(), "{argument}");
    }
}

#[test]
fn a_failing_export_creates_no_file() {
    let dir = TempDir::new("out-nofile");
    let target = dir.path().join("x.csv");
    let target_arg = target.to_str().unwrap();

    for args in [
        &["text", "demo-cmn", "-o", target_arg, "-p", DATA][..],
        &[
            "vocabulary",
            "demo-hsk",
            "-s",
            "nope",
            "-o",
            target_arg,
            "-p",
            DATA,
        ][..],
    ] {
        assert_eq!(export(args).status.code(), Some(2), "{args:?}");
        assert!(!target.exists(), "{args:?}");
    }
}

#[test]
fn export_all_writes_one_file_per_document_with_one_line_each_and_a_summed_hint() {
    let dir = TempDir::new("all");
    let output = export(&[
        "vocabulary",
        "-l",
        "cmn",
        "-o",
        &dir_argument(&dir),
        "-p",
        DATA,
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output), "");
    assert_eq!(file_names(dir.path()), [HSK_ENG_CSV, HSK_POL_CSV]);
    assert_eq!(
        stderr_with_slashes(&output),
        "exporting vocabulary demo-hsk (cmn-hans -> eng-latn) tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff\n\
         exporting vocabulary demo-hsk (cmn-hans -> pol-latn) tests/fixtures/data/cmn-hans/demo-vocabulary-pol-latn.ff\n\
         0 errors, 1 warning; run ff check\n"
    );
    let single = export(&["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA]);
    assert_eq!(text_of(&dir.path().join(HSK_ENG_CSV)), stdout_of(&single));
}

#[test]
fn export_all_without_problems_prints_no_hint() {
    let dir = TempDir::new("all-clean");
    let output = export(&["vocabulary", "-o", &dir_argument(&dir), "-p", ALL]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(file_names(dir.path()), ["a-one.csv", "b-two.csv"]);
    assert_eq!(
        stderr_with_slashes(&output),
        format!(
            "exporting vocabulary demo-one (ind-latn -> eng-latn) {ALL}/a-one.ff\n\
             exporting vocabulary demo-two (ind-latn -> eng-latn) {ALL}/b-two.ff\n"
        )
    );
}

#[test]
fn export_all_needs_an_existing_directory() {
    let dir = TempDir::new("all-dir");
    let file = dir.path().join("plain.csv");
    fs::write(&file, "x").unwrap();
    let nope = dir.path().join("nope");
    let missing = format!("{}{}", nope.display(), std::path::MAIN_SEPARATOR);

    // Naming something that is not a directory is wrong usage (2); a directory that does not exist
    // is a runtime failure (4).
    for (argument, expected, code) in [
        (file.to_str().unwrap().to_string(), "is not a directory", 2),
        (nope.to_str().unwrap().to_string(), "is not a directory", 2),
        (missing, "output directory", 4),
    ] {
        let output = export(&["vocabulary", "-o", &argument, "-p", ALL]);
        assert_eq!(output.status.code(), Some(code), "{argument}");
        assert!(
            stderr_with_slashes(&output).contains(expected),
            "{argument}"
        );
    }
    assert_eq!(text_of(&file), "x");
    assert_eq!(file_names(dir.path()), ["plain.csv"]);
}

#[test]
fn export_all_of_a_type_without_csv_format_says_so_with_or_without_a_directory() {
    let dir = TempDir::new("all-text");
    for args in [
        &["text", "-p", ALL][..],
        &["text", "-o", &dir_argument(&dir), "-p", ALL][..],
    ] {
        let output = export(args);
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(
            stderr_with_slashes(&output),
            "ff: error: export supports vocabulary and model documents only (demo-prose is a text); text and dialog have no CSV format\n"
        );
    }
    assert!(file_names(dir.path()).is_empty());
}

#[test]
fn export_all_matching_nothing_is_exit_2() {
    let dir = TempDir::new("all-none");
    let output = export(&[
        "vocabulary",
        "-l",
        "xxx",
        "-o",
        &dir_argument(&dir),
        "-p",
        ALL,
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr_with_slashes(&output),
        "ff: error: no document matches --language xxx; run `ff list documents` to see what is available\n"
    );
    assert!(file_names(dir.path()).is_empty());
}

#[test]
fn export_all_refuses_existing_files_before_writing_anything_and_force_overwrites() {
    let dir = TempDir::new("all-exists");
    let existing = dir.path().join("b-two.csv");
    fs::write(&existing, "old").unwrap();
    let directory = dir_argument(&dir);
    let args = ["vocabulary", "-o", &directory, "-p", ALL];

    let refused = export(&args);

    assert_eq!(refused.status.code(), Some(4));
    assert!(
        stderr_with_slashes(&refused)
            .contains("b-two.csv already exists; use --force to overwrite")
    );
    assert_eq!(file_names(dir.path()), ["b-two.csv"]);
    assert_eq!(text_of(&existing), "old");

    let forced = export(&[&args[..], &["--force"]].concat());

    assert_eq!(forced.status.code(), Some(0));
    assert_eq!(file_names(dir.path()), ["a-one.csv", "b-two.csv"]);
    assert!(text_of(&existing).starts_with(HEADER_ROW));
}

#[test]
fn export_all_refuses_documents_with_the_same_file_name_before_writing_anything() {
    let dir = TempDir::new("all-collide");
    let output = export(&[
        "vocabulary",
        "-o",
        &dir_argument(&dir),
        "--force",
        "-p",
        MULTI,
    ]);

    assert_eq!(output.status.code(), Some(4));
    let stderr = stderr_with_slashes(&output);
    assert!(stderr.contains("would overwrite each other"), "{stderr}");
    for subdirectory in ["a-cyrl", "b-latn", "c-latn"] {
        assert!(
            stderr.contains(&format!("{MULTI}/{subdirectory}/demo-multi.ff")),
            "{stderr}"
        );
    }
    assert!(file_names(dir.path()).is_empty());
}

#[test]
fn export_all_applies_sections_to_each_document_and_skips_those_without_them() {
    let dir = TempDir::new("all-sections");
    let output = export(&[
        "vocabulary",
        "-s",
        "s1",
        "-o",
        &dir_argument(&dir),
        "-p",
        ALL,
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(file_names(dir.path()), ["a-one.csv"]);
    assert_eq!(
        text_of(&dir.path().join("a-one.csv")),
        format!("{HEADER_ROW}# === s1 ===\nhalo\t\t\thello\t\n")
    );
    assert_eq!(
        stderr_with_slashes(&output),
        format!(
            "skipping vocabulary demo-two ({ALL}/b-two.ff): none of the selected sections exist in it\n\
             exporting vocabulary demo-one (ind-latn -> eng-latn) {ALL}/a-one.ff\n"
        )
    );
}

#[test]
fn export_all_reports_a_section_that_no_document_has() {
    let dir = TempDir::new("all-unknown");
    let output = export(&[
        "vocabulary",
        "-s",
        "s2,zzz",
        "-o",
        &dir_argument(&dir),
        "-p",
        ALL,
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr_with_slashes(&output),
        "ff: error: section 'zzz' not found in the 2 selected documents; section ids: s1, s2, s3\n"
    );
    assert!(file_names(dir.path()).is_empty());
}
