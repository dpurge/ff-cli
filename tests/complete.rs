mod common;

use common::{TempDir, isolate_environment};
use ff_cli::cmd::completions::{BASH_SCRIPT, POWERSHELL_SCRIPT};
use std::process::{Command, Output};

const DATA: &str = "tests/fixtures/data";
const DEFS: &str = "tests/fixtures/defs";

fn ff(args: &[&str]) -> Output {
    let home = TempDir::new("complete-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    isolate_environment(&mut command, home.path());
    command
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("failed to run ff")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn complete_prints_one_sorted_candidate_per_line() {
    let output = ff(&[
        "__complete",
        "--path",
        DATA,
        "--path",
        DEFS,
        "--",
        "list",
        "vocabulary",
        "--language",
        "",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "cmn\neng\nheb\nind\npol\nyue\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn path_typed_in_the_words_wins_over_the_one_given_to_complete() {
    let output = ff(&[
        "__complete",
        "--path",
        "does-not-exist",
        "--",
        "--path",
        DATA,
        "--path",
        DEFS,
        "list",
        "documents",
        "--script",
        "",
    ]);
    assert_eq!(stdout(&output), "hans\nhant\nhebr\nlatn\n");
}

#[test]
fn complete_with_a_bogus_path_prints_nothing_and_exits_zero() {
    let output = ff(&[
        "__complete",
        "--path",
        "does-not-exist",
        "--",
        "list",
        "vocabulary",
        "--document",
        "",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn complete_without_any_configured_path_prints_nothing_and_exits_zero() {
    let output = ff(&["__complete", "--", "list", "vocabulary", "--script", ""]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn complete_does_not_print_parse_diagnostics() {
    let output = ff(&[
        "__complete",
        "--path",
        "tests/fixtures/bad",
        "--",
        "list",
        "",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert!(stdout(&output).contains("vocabulary\n"));
}

#[test]
fn subcommands_complete_with_no_data_path_configured() {
    let cases: [(&[&str], &str); 10] = [
        (
            &[""],
            "check\ncompletions\ndescribe\nedit\nexport\nhelp\nlist\n",
        ),
        (&["l"], "list\n"),
        (
            &["list", ""],
            "documents\ngrammar\nhelp\ninflections\nlanguages\nscripts\nvocabulary\n",
        ),
        (
            &["list", "vocabulary", "--"],
            "--document\n--help\n--language\n--path\n--script\n--section\n--translation\n",
        ),
        (&["completions", ""], "bash\npowershell\n"),
        (
            &["export", ""],
            "dialog\ninflection\nmodel\ntext\nvocabulary\n",
        ),
        (&["edit", "v"], "vocabulary\n"),
        (&["export", "vocabulary", "--e"], ""),
        (&["edit", "vocabulary", "--e"], "--editor\n"),
        (&["export", "vocabulary", "-o", ""], ""),
    ];
    for (words, expected) in cases {
        let output = ff(&[&["__complete", "--"], words].concat());
        assert_eq!(output.status.code(), Some(0), "{words:?}");
        assert_eq!(stdout(&output), expected, "{words:?}");
        assert!(output.stderr.is_empty(), "{words:?}");
    }
}

#[test]
fn subcommands_complete_when_the_config_file_is_invalid() {
    let dir = TempDir::new("complete-bad-config");
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "path = [").unwrap();
    let home = TempDir::new("complete-bad-config-home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    isolate_environment(&mut command, home.path());
    let output = command
        .env("FF_CONFIG", &config)
        .args(["__complete", "--", "list", ""])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "documents\ngrammar\nhelp\ninflections\nlanguages\nscripts\nvocabulary\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn value_completion_without_a_data_path_prints_nothing() {
    let output = ff(&["__complete", "--", "list", "vocabulary", "--language", ""]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

const EXPORT_DATA: &str = "tests/fixtures/export";

/// Runs `__complete` with `--path` given to the command itself and returns stdout.
fn complete_stdout(path: &str, words: &[&str]) -> String {
    let output = ff(&[&["__complete", "--path", path, "--"], words].concat());
    assert_eq!(output.status.code(), Some(0), "{words:?}");
    assert!(output.stderr.is_empty(), "{words:?}");
    stdout(&output)
}

#[test]
fn export_and_edit_complete_ids_of_the_type_narrowed_by_filters() {
    let multi = format!("{EXPORT_DATA}/multi");
    assert_eq!(
        complete_stdout(&multi, &["export", "vocabulary", ""]),
        "demo-multi\n"
    );
    assert_eq!(complete_stdout(&multi, &["edit", "text", ""]), "");
    assert_eq!(
        complete_stdout(&multi, &["export", "vocabulary", "-l", "tur", ""]),
        "demo-multi\n"
    );
    assert_eq!(
        complete_stdout(&multi, &["export", "vocabulary", "-lpol", ""]),
        ""
    );
    let all = format!("{EXPORT_DATA}/all");
    assert_eq!(
        complete_stdout(&all, &["edit", "text", "d"]),
        "demo-prose\n"
    );
    assert_eq!(
        complete_stdout(&all, &["check", ""]),
        "demo-one\ndemo-prose\ndemo-two\n"
    );
    assert_eq!(
        complete_stdout(&all, &["list", "documents", "-d", "demo-t"]),
        "demo-two\n"
    );
}

#[test]
fn section_values_complete_through_the_binary() {
    let sections = format!("{EXPORT_DATA}/sections");
    assert_eq!(
        complete_stdout(
            &sections,
            &["export", "vocabulary", "demo-sections", "-s", "s02,s1"]
        ),
        "s02,s10\ns02,s11\ns02,s12\ns02,s13\ns02,s14\ns02,s15\ns02,s16\ns02,s17\ns02,s18\ns02,s19\n"
    );
    let all = format!("{EXPORT_DATA}/all");
    assert_eq!(
        complete_stdout(&all, &["list", "vocabulary", "demo-two", "-ss"]),
        "-ss2\n-ss3\n"
    );
    let multi = format!("{EXPORT_DATA}/multi");
    assert_eq!(
        complete_stdout(&multi, &["export", "vocabulary", "demo-multi", "-s", ""]),
        ""
    );
    assert_eq!(
        complete_stdout(
            &multi,
            &["export", "vocabulary", "demo-multi", "-t", "pol", "-s", ""]
        ),
        "s1\n"
    );
}

#[test]
fn typed_short_path_selects_the_data_for_value_completion() {
    let all = format!("{EXPORT_DATA}/all");
    let output = ff(&[
        "__complete",
        "--",
        "export",
        "-p",
        &all,
        "vocabulary",
        "demo-o",
    ]);
    assert_eq!(stdout(&output), "demo-one\n");
}

#[test]
fn complete_is_hidden_from_help() {
    let output = ff(&["--help"]);
    assert!(!stdout(&output).contains("__complete"));
}

#[test]
fn completions_prints_exactly_the_script() {
    for (shell, script) in [("bash", BASH_SCRIPT), ("powershell", POWERSHELL_SCRIPT)] {
        let output = ff(&["completions", shell]);
        assert_eq!(output.status.code(), Some(0), "{shell}");
        assert_eq!(stdout(&output), script, "{shell}");
        assert!(output.stderr.is_empty(), "{shell}");
    }
}

#[test]
fn completions_for_another_shell_is_a_cli_error() {
    let output = ff(&["completions", "zsh"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

/// Needs `bash` on PATH and a Unix path convention; it sources the real script in a bash child
/// whose PATH starts with the directory of the test binary, where the binary is named `ff`.
#[cfg(unix)]
mod bash {
    use super::*;
    use std::path::Path;

    fn bash_is_available() -> bool {
        Command::new("bash").arg("--version").output().is_ok()
    }

    fn path_with_binary_dir() -> std::ffi::OsString {
        let binary = Path::new(env!("CARGO_BIN_EXE_ff"));
        let mut dirs = vec![binary.parent().unwrap().to_path_buf()];
        dirs.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        std::env::join_paths(dirs).unwrap()
    }

    fn data_paths() -> std::ffi::OsString {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        std::env::join_paths([root.join("data"), root.join("defs")]).unwrap()
    }

    /// Sources the script, sets the words by hand, calls `_ff` and prints COMPREPLY per line.
    fn bash_completions(words: &[&str]) -> String {
        let home = TempDir::new("complete-bash-home");
        let script_file = home.path().join("ff.bash");
        std::fs::write(&script_file, BASH_SCRIPT).unwrap();
        let program = r#"source "$1"; shift
COMP_WORDS=("$@"); COMP_CWORD=$(( $# - 1 )); _ff
printf '%s\n' "${COMPREPLY[@]}""#;
        let mut command = Command::new("bash");
        isolate_environment(&mut command, home.path());
        let output = command
            .args(["--norc", "--noprofile", "-c", program, "bash"])
            .arg(&script_file)
            .args(words)
            .env("PATH", path_with_binary_dir())
            .env("PHRASEFORGE_PATH", data_paths())
            .output()
            .expect("failed to run bash");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        stdout(&output)
    }

    #[test]
    fn script_passes_bash_syntax_check() {
        if !bash_is_available() {
            eprintln!("SKIPPED: bash is not on PATH");
            return;
        }
        let home = TempDir::new("complete-bash-syntax");
        let script_file = home.path().join("ff.bash");
        std::fs::write(&script_file, BASH_SCRIPT).unwrap();
        let output = Command::new("bash")
            .arg("-n")
            .arg(&script_file)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn script_completes_values_subcommands_and_flags() {
        if !bash_is_available() {
            eprintln!("SKIPPED: bash is not on PATH");
            return;
        }
        assert_eq!(
            bash_completions(&["ff", "list", "vocabulary", "--language", "h"]),
            "heb\n"
        );
        assert_eq!(
            bash_completions(&["ff", "list", "vocabulary", "--script", ""]),
            "hans\nhant\nhebr\nlatn\n"
        );
        assert_eq!(bash_completions(&["ff", "l"]), "list\n");
        assert_eq!(
            bash_completions(&["ff", "completions", ""]),
            "bash\npowershell\n"
        );
        assert_eq!(
            bash_completions(&["ff", "list", "vocabulary", "--lang"]),
            "--language\n"
        );
        assert_eq!(bash_completions(&["ff", "export", "v"]), "vocabulary\n");
        assert_eq!(
            bash_completions(&["ff", "export", "vocabulary", "-l", "heb", ""]),
            "demo-heb\n"
        );
    }

    #[test]
    fn script_leaves_nothing_for_the_default_file_completion() {
        if !bash_is_available() {
            eprintln!("SKIPPED: bash is not on PATH");
            return;
        }
        // printf prints one empty line for an empty COMPREPLY array.
        assert_eq!(
            bash_completions(&["ff", "list", "vocabulary", "--path", ""]),
            "\n"
        );
    }
}

#[test]
fn the_format_option_completes_what_clap_accepts_in_every_form() {
    let path = format!("{EXPORT_DATA}/inflection");
    assert_eq!(
        complete_stdout(&path, &["export", "inflection", "--format", ""]),
        "json\nyaml\n"
    );
    assert_eq!(
        complete_stdout(&path, &["export", "inflection", "--format", "j"]),
        "json\n"
    );
    assert_eq!(
        complete_stdout(&path, &["export", "inflection", "--format="]),
        "--format=json\n--format=yaml\n"
    );
    assert_eq!(
        complete_stdout(&path, &["export", "inflection", "--format=y"]),
        "--format=yaml\n"
    );
    assert_eq!(
        complete_stdout(&path, &["export", "inflection", "--format", "x"]),
        ""
    );
}

#[test]
fn inflection_documents_and_entries_complete_for_export_and_list() {
    let path = format!("{EXPORT_DATA}/inflection");
    assert_eq!(
        complete_stdout(&path, &["export", "inflection", ""]),
        "verbs\n"
    );
    assert_eq!(
        complete_stdout(&path, &["list", "inflections", ""]),
        "verbs\n"
    );
    assert_eq!(
        complete_stdout(&path, &["list", "inflections", "verbs", "-s", ""]),
        "gehen\nsein\n"
    );
    assert_eq!(
        complete_stdout(
            &path,
            &["export", "inflection", "-d", "verbs", "-s", "gehen,"]
        ),
        "gehen,sein\n"
    );
    assert_eq!(
        complete_stdout(&path, &["export", "vocabulary", "vocab", "-s", ""]),
        "a01\n"
    );
}

#[test]
fn the_language_option_completes_for_the_grammar_commands() {
    let path = format!("{EXPORT_DATA}/inflection");
    for command in [["list", "grammar"], ["describe", "grammar"]] {
        let words = [&command[..], &["-l", ""]].concat();
        assert_eq!(complete_stdout(&path, &words), "deu\n", "{command:?}");
    }
}
