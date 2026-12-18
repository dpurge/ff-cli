mod common;

use common::{TempDir, isolate_environment};
use std::path::Path;
use std::process::{Command, Output};

const DATA: &str = "tests/fixtures/data";
const HSK_ENG_PATH: &str = "tests/fixtures/data/cmn-hans/demo-vocabulary-eng-latn.ff";
const NO_EDITOR_START: &str =
    "ff: error: no editor configured (use --editor, FF_EDITOR, `editor` in ";

/// Runs `ff edit <args>` from the crate root with an isolated environment; `configure` may add
/// variables. `config` is the (possibly missing) config file.
fn edit_with(args: &[&str], config: &Path, configure: impl FnOnce(&mut Command)) -> Output {
    let home = TempDir::new("edit");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("edit")
        .args(args);
    isolate_environment(&mut command, home.path());
    command.env("FF_CONFIG", config);
    configure(&mut command);
    command.output().expect("failed to run ff")
}

fn edit(args: &[&str]) -> Output {
    let scratch = TempDir::new("edit-config");
    edit_with(args, &scratch.path().join("missing.toml"), |_| {})
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone())
        .unwrap()
        .replace('\\', "/")
}

#[test]
fn a_missing_type_is_a_usage_error_listing_the_types() {
    let output = edit(&["demo-hsk", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr_of(&output)
            .contains("[possible values: vocabulary, text, dialog, model, inflection]")
    );
}

#[test]
fn a_missing_document_id_is_exit_2() {
    let output = edit(&["vocabulary", "--editor", "true", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr_of(&output),
        "ff: error: editing needs a DOCUMENT id (ff edit vocabulary DOCUMENT); \
         run `ff list documents` to see the ids\n"
    );
}

#[test]
fn no_match_is_exit_2_and_prints_no_identification_line() {
    let output = edit(&["vocabulary", "nosuchdoc", "--editor", "true", "-p", DATA]);

    assert_eq!(output.status.code(), Some(2));
    let stderr = stderr_of(&output);
    assert!(
        stderr.starts_with("ff: error: no document matches 'nosuchdoc'"),
        "{stderr}"
    );
    assert!(!stderr.contains("editing"), "{stderr}");
}

#[test]
fn without_any_editor_the_error_names_the_five_places() {
    let scratch = TempDir::new("edit-config");
    let config = scratch.path().join("missing.toml");
    let output = edit_with(
        &["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA],
        &config,
        |_| {},
    );

    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!("{NO_EDITOR_START}{}, VISUAL or EDITOR)\n", config.display())
    );
}

#[test]
fn an_unstartable_program_is_exit_4_naming_the_program_and_the_layer() {
    let output = edit(&[
        "vocabulary",
        "demo-hsk",
        "-t",
        "eng",
        "--editor",
        "ff-cli-surely-missing-editor --flag",
        "-p",
        DATA,
    ]);

    assert_eq!(output.status.code(), Some(4));
    let stderr = stderr_of(&output);
    assert!(
        stderr.contains(
            "ff: error: cannot start editor 'ff-cli-surely-missing-editor' (from --editor): "
        ),
        "{stderr}"
    );
}

#[test]
fn the_identification_line_names_the_document_and_the_extra_matches() {
    let output = edit(&[
        "vocabulary",
        "demo-hsk",
        "--editor",
        "ff-cli-surely-missing-editor",
        "-p",
        DATA,
    ]);

    // The editor cannot start here, so the line is the only thing before the error.
    assert_eq!(
        stderr_of(&output).lines().next().unwrap(),
        format!(
            "editing vocabulary demo-hsk (cmn-hans -> eng-latn) {HSK_ENG_PATH}; \
             1 more match, narrow with --language/--translation/--script"
        )
    );
}

#[test]
fn a_text_document_is_editable_too() {
    let output = edit(&[
        "text",
        "demo-text",
        "--editor",
        "ff-cli-surely-missing-editor",
        "-p",
        DATA,
    ]);

    // Whatever the fixtures hold, the type is accepted: no "no CSV format" and no usage error.
    let stderr = stderr_of(&output);
    assert!(!stderr.contains("CSV"), "{stderr}");
    assert!(!stderr.contains("usage"), "{stderr}");
}

#[cfg(unix)]
mod with_a_real_editor {
    use super::*;
    use std::fs;

    fn run(editor: &str) -> Output {
        edit(&[
            "vocabulary",
            "demo-hsk",
            "-t",
            "eng",
            "--editor",
            editor,
            "-p",
            DATA,
        ])
    }

    #[test]
    fn exit_status_0_is_propagated() {
        let output = run("true");

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stderr_of(&output),
            format!("editing vocabulary demo-hsk (cmn-hans -> eng-latn) {HSK_ENG_PATH}\n")
        );
    }

    #[test]
    fn an_editor_that_exits_with_1_is_exit_4() {
        assert_eq!(run("false").status.code(), Some(4));
    }

    /// Runs the editor given as a config-file array (the only way to pass an argument with spaces).
    fn run_with_config_array(array: &str) -> Output {
        let scratch = TempDir::new("edit-array");
        let config = scratch.path().join("config.toml");
        fs::write(&config, format!("editor = {array}\n")).unwrap();
        edit_with(
            &["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA],
            &config,
            |_| {},
        )
    }

    #[test]
    fn an_editor_exit_status_is_not_passed_on_but_is_exit_4() {
        let output = run_with_config_array(r#"["sh", "-c", "exit 3"]"#);

        assert_eq!(output.status.code(), Some(4));
    }

    #[test]
    fn a_signal_killed_editor_is_exit_4() {
        let output = run_with_config_array(r#"["sh", "-c", "kill -9 $$"]"#);

        assert_eq!(output.status.code(), Some(4));
    }

    #[test]
    fn the_document_path_is_the_last_argument() {
        let scratch = TempDir::new("edit-args");
        let record = scratch.path().join("args.txt");
        let script = scratch.path().join("record.sh");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n",
                record.display()
            ),
        )
        .unwrap();
        let config = scratch.path().join("config.toml");
        // The array form keeps "first arg" as one argument; the script path has no spaces.
        fs::write(
            &config,
            format!(
                "editor = [\"sh\", \"{}\", \"first arg\", \"-n\"]\n",
                script.display()
            ),
        )
        .unwrap();

        let output = edit_with(
            &["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA],
            &config,
            |_| {},
        );

        assert_eq!(output.status.code(), Some(0), "{}", stderr_of(&output));
        assert_eq!(
            fs::read_to_string(&record).unwrap(),
            format!("first arg\n-n\n{HSK_ENG_PATH}\n")
        );
    }

    #[test]
    fn ff_editor_beats_the_config_and_the_flag_beats_ff_editor() {
        let scratch = TempDir::new("edit-layers");
        let config = scratch.path().join("config.toml");
        fs::write(&config, "editor = \"false\"\n").unwrap();
        let args = ["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA];

        let by_variable = edit_with(&args, &config, |command| {
            command.env("FF_EDITOR", "true");
        });
        assert_eq!(by_variable.status.code(), Some(0));

        let mut with_flag = args.to_vec();
        with_flag.extend(["--editor", "false"]);
        let by_flag = edit_with(&with_flag, &config, |command| {
            command.env("FF_EDITOR", "true");
        });
        assert_eq!(by_flag.status.code(), Some(4));
    }

    #[test]
    fn the_config_beats_visual_and_visual_beats_editor() {
        let scratch = TempDir::new("edit-layers");
        let config = scratch.path().join("config.toml");
        let args = ["vocabulary", "demo-hsk", "-t", "eng", "-p", DATA];

        fs::write(&config, "editor = \"true\"\n").unwrap();
        let by_config = edit_with(&args, &config, |command| {
            command.env("VISUAL", "false");
        });
        assert_eq!(by_config.status.code(), Some(0));

        fs::write(&config, "colour = \"blue\"\n").unwrap();
        let by_visual = edit_with(&args, &config, |command| {
            command.env("VISUAL", "true").env("EDITOR", "false");
        });
        assert_eq!(by_visual.status.code(), Some(0));
        let by_editor = edit_with(&args, &config, |command| {
            command.env("EDITOR", "false");
        });
        assert_eq!(by_editor.status.code(), Some(4));
    }
}
