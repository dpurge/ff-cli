use std::process::{Command, Output};

const REAL_DATA_DIR: &str = "/Users/jprusaczyk/Documents/Sources/DPurge/phraseforge-data/dat";

/// Runs `ff list vocabulary <filters> --path <dir>` from the crate root.
fn list_vocabulary(dir: &str, filters: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ff"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["list", "vocabulary"])
        .args(filters)
        .args(["--path", dir])
        .output()
        .expect("failed to run ff")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn lists_every_vocabulary_entry_in_path_then_file_order() {
    let output = list_vocabulary("tests/fixtures/data", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "0 errors, 1 warning; run ff check\n");
    assert_eq!(
        stdout(&output),
        "\
demo-hsk  v01  你好 {interj} [nǐ hǎo] = hello; hi (greeting)
demo-hsk  v01  的 [de] = of; ~'s (possessive particle)
demo-hsk  v01  们 [-men]
demo-hsk  v02  谢谢 {v} = thank you; thanks
demo-hsk  v02  了 [le] = (completed action marker)
demo-hsk  v01  你好 [nǐ hǎo] = cześć
demo-heb  a01  אוֹמֵר = says
demo-heb  a01  מֵבִין = understands
demo-heb  a02  מִצְטַעֵר = is sorry
"
    );
}

#[test]
fn models_texts_and_dialogs_are_not_listed() {
    let output = list_vocabulary("tests/fixtures/data", &[]);

    let text = stdout(&output);
    assert!(!text.contains("demo-model"));
    assert!(!text.contains("demo-cmn"));
    assert!(!text.contains("demo-ind"));
}

#[test]
fn language_script_and_translation_filters_select_documents() {
    let cases: [(&[&str], usize); 5] = [
        (&["--language", "heb"], 3),
        (&["--language", "cmn"], 6),
        (&["--script", "hans"], 6),
        (&["--translation", "pol"], 1),
        (&["--translation", "eng"], 8),
    ];
    for (filters, expected) in cases {
        let output = list_vocabulary("tests/fixtures/data", filters);
        assert_eq!(stdout(&output).lines().count(), expected, "{filters:?}");
    }
}

#[test]
fn document_filter_matches_the_id_exactly() {
    let exact = list_vocabulary("tests/fixtures/data", &["--document", "demo-heb"]);
    let prefix = list_vocabulary("tests/fixtures/data", &["--document", "demo"]);

    assert_eq!(stdout(&exact).lines().count(), 3);
    assert_eq!(stdout(&prefix), "");
}

#[test]
fn filters_combine_with_and_and_pad_columns_to_the_matching_rows() {
    let output = list_vocabulary(
        "tests/fixtures/data",
        &[
            "--language",
            "cmn",
            "--translation",
            "pol",
            "--document",
            "demo-hsk",
        ],
    );

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "demo-hsk  v01  你好 [nǐ hǎo] = cześć\n");
}

#[test]
fn positional_id_and_short_options_select_like_the_long_options() {
    let cases: [(&[&str], usize); 5] = [
        (&["demo-heb"], 3),
        (&["-d", "demo-heb"], 3),
        (&["-l", "heb"], 3),
        (&["-t", "pol"], 1),
        (&["demo-hsk", "-l", "cmn", "-t", "pol"], 1),
    ];
    for (selection, expected) in cases {
        let output = list_vocabulary("tests/fixtures/data", selection);
        assert_eq!(output.status.code(), Some(0), "{selection:?}");
        assert_eq!(stdout(&output).lines().count(), expected, "{selection:?}");
    }
}

#[test]
fn positional_id_gives_the_same_rows_as_the_document_option() {
    let positional = list_vocabulary("tests/fixtures/data", &["demo-hsk", "-t", "pol"]);
    let option = list_vocabulary(
        "tests/fixtures/data",
        &["--document", "demo-hsk", "-t", "pol"],
    );

    assert_eq!(
        stdout(&positional),
        "demo-hsk  v01  你好 [nǐ hǎo] = cześć\n"
    );
    assert_eq!(stdout(&positional), stdout(&option));
}

#[test]
fn short_path_works_before_the_subcommand() {
    let output = Command::new(env!("CARGO_BIN_EXE_ff"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "-p",
            "tests/fixtures/data",
            "list",
            "vocabulary",
            "demo-heb",
        ])
        .output()
        .expect("failed to run ff");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output).lines().count(), 3);
}

#[test]
fn positional_id_together_with_document_option_is_a_usage_error() {
    let output = list_vocabulary(
        "tests/fixtures/data",
        &["demo-heb", "--document", "demo-heb"],
    );

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    assert!(
        stderr(&output)
            .contains("the argument '[DOCUMENT]' cannot be used with '--document <DOCUMENT>'")
    );
}

#[test]
fn unknown_positional_id_prints_nothing_and_exits_0() {
    let output = list_vocabulary("tests/fixtures/data", &["demo"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "");
}

#[test]
fn no_match_prints_nothing_and_exits_0() {
    let output = list_vocabulary(
        "tests/fixtures/data",
        &["--language", "heb", "--script", "hans"],
    );

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "");
}

#[test]
fn model_fixture_stays_crlf() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/data/heb-hebr/demo-model-eng-latn.ff"),
    )
    .unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(text.matches("\r\n").count(), text.matches('\n').count());
}

#[test]
#[ignore = "needs the real data directory"]
fn real_data_hebrew_polish_chayat_listing_is_not_empty() {
    let output = list_vocabulary(
        REAL_DATA_DIR,
        &[
            "--language",
            "heb",
            "--translation",
            "pol",
            "--document",
            "chayat-2007",
        ],
    );

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).lines().count() > 0);
}

#[test]
fn sections_filter_the_rows_in_file_order_and_an_id_matches_every_section_with_it() {
    let output = list_vocabulary(
        "tests/fixtures/export/sections",
        &["-s", "s02,s01", "-s", "s02"],
    );

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "\
demo-sections  s01  w01 = t01
demo-sections  s02  w02 = t02
demo-sections  s02  again = twice
"
    );
}

#[test]
fn an_unknown_section_is_an_error_listing_the_ids() {
    let output = list_vocabulary(
        "tests/fixtures/data",
        &["demo-hsk", "-t", "eng", "-s", "v03"],
    );

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    assert!(
        stderr(&output)
            .replace('\\', "/")
            .contains("section 'v03' not found in demo-hsk (tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff); section ids: v01, v02"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_section_known_to_only_one_of_several_documents_is_not_an_error() {
    let output = list_vocabulary("tests/fixtures/data", &["-s", "a01"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "\
demo-heb  a01  אוֹמֵר = says
demo-heb  a01  מֵבִין = understands
"
    );
}

#[test]
fn an_unknown_section_across_several_documents_names_the_count() {
    let output = list_vocabulary("tests/fixtures/data", &["-s", "zzz"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "section 'zzz' not found in the 3 selected documents; section ids: v01, v02, a01"
        ),
        "{}",
        stderr(&output)
    );
}
