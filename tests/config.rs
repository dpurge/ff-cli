mod common;

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{TempDir, isolate_environment};

const NO_PATH_MESSAGE: &str =
    "ff: error: no data path configured (use --path, PHRASEFORGE_PATH or the config file)\n";

/// Two data directories, each holding one vocabulary document, plus a scratch home.
struct Setup {
    root: TempDir,
}

impl Setup {
    fn new(name: &str) -> Self {
        let setup = Setup {
            root: TempDir::new(name),
        };
        for document in ["alpha", "beta", "gamma"] {
            let dir = setup.dir(document);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join(format!("{document}.ff")),
                format!("document: {document}\ntype: vocabulary\ndata:\n  language: eng\n  script: latn\n\n=== s01 ===\nword = slowo\n"),
            )
            .unwrap();
        }
        fs::create_dir_all(setup.home()).unwrap();
        setup
    }

    fn dir(&self, name: &str) -> std::path::PathBuf {
        self.root.path().join(name)
    }

    fn home(&self) -> std::path::PathBuf {
        self.root.path().join("home")
    }

    fn write_config(&self, file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// `ff list documents` in an isolated environment; `configure` adds the layers under test.
    fn list(&self, configure: impl FnOnce(&mut Command)) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
        command
            .args(["list", "documents"])
            .current_dir(self.root.path());
        isolate_environment(&mut command, &self.home());
        configure(&mut command);
        command.output().expect("failed to run ff")
    }
}

/// The DOCUMENT column of `list documents`, one id per row, header excluded.
fn documents(output: &Output) -> Vec<String> {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    stdout(output)
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().next().unwrap().to_string())
        .collect()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn toml_array_of(dirs: &[&Path]) -> String {
    let quoted: Vec<String> = dirs
        .iter()
        .map(|dir| format!("'{}'", dir.display()))
        .collect();
    format!("path = [{}]\n", quoted.join(", "))
}

#[test]
fn cli_path_beats_environment() {
    let setup = Setup::new("cli-beats-env");
    let output = setup.list(|command| {
        command.env("PHRASEFORGE_PATH", setup.dir("beta"));
        command.arg("--path").arg(setup.dir("alpha"));
    });

    assert_eq!(documents(&output), ["alpha"]);
}

#[test]
fn cli_path_beats_config_file() {
    let setup = Setup::new("cli-beats-file");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, &toml_array_of(&[&setup.dir("gamma")]));
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
        command.arg("--path").arg(setup.dir("alpha"));
    });

    assert_eq!(documents(&output), ["alpha"]);
}

#[test]
fn environment_beats_config_file() {
    let setup = Setup::new("env-beats-file");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, &toml_array_of(&[&setup.dir("gamma")]));
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
        command.env("PHRASEFORGE_PATH", setup.dir("beta"));
    });

    assert_eq!(documents(&output), ["beta"]);
}

#[test]
fn config_file_alone_is_used() {
    let setup = Setup::new("file-alone");
    let config = setup.root.path().join("config.toml");
    setup.write_config(
        &config,
        &toml_array_of(&[&setup.dir("gamma"), &setup.dir("alpha")]),
    );
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
    });

    assert_eq!(documents(&output), ["alpha", "gamma"]);
}

#[test]
fn no_layer_fails_with_exit_code_2_and_the_message() {
    let setup = Setup::new("nothing");
    let output = setup.list(|_| {});

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    assert_eq!(stderr(&output), NO_PATH_MESSAGE);
}

#[test]
fn invalid_toml_names_the_file_and_the_line() {
    let setup = Setup::new("invalid-toml");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, "# settings\npath = [\"a\"]\nthis is not toml\n");
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
    });

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output), "");
    let expected_start = format!("ff: error: {}:3: ", config.display());
    assert!(
        stderr(&output).starts_with(&expected_start),
        "{}",
        stderr(&output)
    );
}

#[test]
fn path_of_the_wrong_type_names_the_file_and_the_line() {
    let setup = Setup::new("wrong-type");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, "\npath = \"not-an-array\"\n");
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
    });

    assert_eq!(output.status.code(), Some(2));
    let expected_start = format!("ff: error: {}:2: ", config.display());
    assert!(
        stderr(&output).starts_with(&expected_start),
        "{}",
        stderr(&output)
    );
}

#[test]
fn unknown_keys_in_the_config_file_are_ignored() {
    let setup = Setup::new("unknown-keys");
    let config = setup.root.path().join("config.toml");
    setup.write_config(
        &config,
        &format!("colour = 'blue'\n{}", toml_array_of(&[&setup.dir("alpha")])),
    );
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
    });

    assert_eq!(documents(&output), ["alpha"]);
}

// Choice: a missing config file is never an error, also when FF_CONFIG names it, so the run
// falls through to the "no data path" error.
#[test]
fn ff_config_pointing_to_a_missing_file_falls_through_to_the_no_path_error() {
    let setup = Setup::new("missing-config");
    let output = setup.list(|command| {
        command.env("FF_CONFIG", setup.root.path().join("missing.toml"));
    });

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stderr(&output), NO_PATH_MESSAGE);
}

#[test]
fn relative_config_paths_resolve_against_the_config_directory() {
    let setup = Setup::new("relative-config");
    let config = setup.dir("settings").join("config.toml");
    setup.write_config(&config, "path = ['../beta']\n");
    let elsewhere = TempDir::new("elsewhere");
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
        command.current_dir(elsewhere.path());
    });

    assert_eq!(documents(&output), ["beta"]);
}

#[test]
fn environment_variable_accepts_several_directories() {
    let setup = Setup::new("env-two-dirs");
    let joined: OsString = std::env::join_paths([setup.dir("gamma"), setup.dir("beta")]).unwrap();
    let output = setup.list(|command| {
        command.env("PHRASEFORGE_PATH", &joined);
    });

    assert_eq!(documents(&output), ["beta", "gamma"]);
}

#[test]
fn empty_environment_variable_is_ignored() {
    let setup = Setup::new("env-empty");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, &toml_array_of(&[&setup.dir("gamma")]));
    let output = setup.list(|command| {
        command.env("FF_CONFIG", &config);
        command.env("PHRASEFORGE_PATH", "");
    });

    assert_eq!(documents(&output), ["gamma"]);
}

#[test]
fn relative_cli_and_environment_paths_resolve_against_the_current_directory() {
    let setup = Setup::new("relative-cwd");
    let from_cli = setup.list(|command| {
        command.args(["--path", "alpha"]);
    });
    let from_environment = setup.list(|command| {
        command.env("PHRASEFORGE_PATH", "beta");
    });

    assert_eq!(documents(&from_cli), ["alpha"]);
    assert_eq!(documents(&from_environment), ["beta"]);
}

#[cfg(not(windows))]
#[test]
fn default_config_location_is_under_home() {
    let setup = Setup::new("default-home");
    setup.write_config(
        &setup.home().join(".config").join("ff").join("config.toml"),
        &toml_array_of(&[&setup.dir("beta")]),
    );
    let output = setup.list(|_| {});

    assert_eq!(documents(&output), ["beta"]);
}

#[cfg(not(windows))]
#[test]
fn xdg_config_home_beats_home_for_the_default_location() {
    let setup = Setup::new("default-xdg");
    setup.write_config(
        &setup.home().join(".config").join("ff").join("config.toml"),
        &toml_array_of(&[&setup.dir("beta")]),
    );
    let xdg = setup.dir("xdg");
    setup.write_config(
        &xdg.join("ff").join("config.toml"),
        &toml_array_of(&[&setup.dir("gamma")]),
    );
    let output = setup.list(|command| {
        command.env("XDG_CONFIG_HOME", &xdg);
    });

    assert_eq!(documents(&output), ["gamma"]);
}

/// `ff edit vocabulary alpha` against the `Setup` data, with `config` as the config file.
fn edit_alpha(setup: &Setup, config: &Path, extra: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ff"));
    command
        .args(["edit", "vocabulary", "alpha", "-p"])
        .arg(setup.dir("alpha"))
        .args(extra)
        .current_dir(setup.root.path());
    isolate_environment(&mut command, &setup.home());
    command.env("FF_CONFIG", config);
    command.output().expect("failed to run ff")
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn an_invalid_editor_value_names_the_file_and_the_key() {
    let setup = Setup::new("config-editor-invalid");
    let config = setup.root.path().join("config.toml");
    for (index, value) in ["\"\"", "[]", "[\"\"]", "\"  \""].into_iter().enumerate() {
        setup.write_config(&config, &format!("editor = {value}\n"));

        let output = edit_alpha(&setup, &config, &[]);

        assert_eq!(output.status.code(), Some(2), "case {index}: {value}");
        let expected_start = format!("ff: error: {}: `editor` must be ", config.display());
        let stderr = stderr_text(&output);
        assert!(stderr.starts_with(&expected_start), "{value}: {stderr}");
    }
}

#[test]
fn an_editor_of_the_wrong_type_names_the_file_and_line() {
    let setup = Setup::new("config-editor-type");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, "# settings\neditor = 5\n");

    let output = edit_alpha(&setup, &config, &[]);

    assert_eq!(output.status.code(), Some(2));
    let stderr = stderr_text(&output);
    assert!(
        stderr.starts_with(&format!("ff: error: {}:2: ", config.display())),
        "{stderr}"
    );
}

#[test]
fn an_invalid_editor_value_does_not_break_list_and_is_not_read_when_the_flag_is_given() {
    let setup = Setup::new("config-editor-lazy");
    let config = setup.root.path().join("config.toml");
    setup.write_config(
        &config,
        &format!("{}editor = 5\n", toml_array_of(&[&setup.dir("alpha")])),
    );

    let listed = setup.list(|command| {
        command.env("FF_CONFIG", &config);
    });
    assert_eq!(listed.status.code(), Some(0), "{}", stderr_text(&listed));

    // Only the flag layer is consulted, so the broken file is never read for the editor.
    let flagged = edit_alpha(
        &setup,
        &config,
        &["--editor", "ff-cli-surely-missing-editor"],
    );
    assert!(
        stderr_text(&flagged)
            .contains("cannot start editor 'ff-cli-surely-missing-editor' (from --editor)"),
        "{}",
        stderr_text(&flagged)
    );
}

#[test]
fn a_bad_path_key_does_not_block_the_editor_lookup() {
    let setup = Setup::new("config-editor-bad-path");
    let config = setup.root.path().join("config.toml");
    setup.write_config(
        &config,
        "path = 1\neditor = [\"ff-cli-missing-from-config\"]\n",
    );

    // The data path comes from -p, so the bad `path` is not read; the editor is read separately.
    let output = edit_alpha(&setup, &config, &[]);

    assert_eq!(output.status.code(), Some(2));
    let stderr = stderr_text(&output);
    assert!(
        stderr.contains("cannot start editor 'ff-cli-missing-from-config' (from `editor` in "),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn an_editor_array_in_the_config_file_is_used_with_the_document_path_last() {
    let setup = Setup::new("config-editor-array");
    let config = setup.root.path().join("config.toml");
    setup.write_config(&config, "editor = [\"echo\", \"opened:\"]\n");

    let output = edit_alpha(&setup, &config, &[]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr_text(&output));
    let expected = format!(
        "opened: {}\n",
        setup.dir("alpha").join("alpha.ff").display()
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
