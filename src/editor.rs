//! Which editor `ff edit` starts, and starting it. There is no shell: a string is split on ASCII
//! whitespace without quote handling, and the document path is the last argument.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::RunError;
use crate::config::{EditorConfig, EditorSetting};

/// Where the editor command came from, in priority order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorSource {
    Flag,
    FfEditor,
    Config(PathBuf),
    Visual,
    Editor,
}

impl fmt::Display for EditorSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditorSource::Flag => write!(f, "--editor"),
            EditorSource::FfEditor => write!(f, "FF_EDITOR"),
            EditorSource::Config(file) => write!(f, "`editor` in {}", file.display()),
            EditorSource::Visual => write!(f, "VISUAL"),
            EditorSource::Editor => write!(f, "EDITOR"),
        }
    }
}

/// The program, its arguments (without the document path) and the layer that supplied them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorChoice {
    pub program: String,
    pub args: Vec<String>,
    pub source: EditorSource,
}

/// Splits on ASCII whitespace; no quote or escape handling.
pub fn split_words(text: &str) -> Vec<String> {
    text.split_ascii_whitespace().map(str::to_string).collect()
}

/// The first non-empty layer wins: `--editor` (`flag`), `FF_EDITOR`, the config file, `VISUAL`,
/// `EDITOR`. The environment and the config file are parameters so the order is testable; `config`
/// runs only when `--editor` and `FF_EDITOR` give nothing.
pub fn choose_editor(
    flag: Option<&str>,
    lookup: impl Fn(&str) -> Option<OsString>,
    config: impl FnOnce() -> Result<EditorConfig, RunError>,
) -> Result<EditorChoice, RunError> {
    let from_variable = |name: &str, source: EditorSource| {
        let value = lookup(name)?;
        choice_of(split_words(&value.to_string_lossy()), source)
    };
    if let Some(choice) = flag.and_then(|text| choice_of(split_words(text), EditorSource::Flag)) {
        return Ok(choice);
    }
    if let Some(choice) = from_variable("FF_EDITOR", EditorSource::FfEditor) {
        return Ok(choice);
    }
    let config = config()?;
    if let (Some(setting), Some(file)) = (config.setting, &config.file) {
        let source = EditorSource::Config(file.clone());
        if let Some(choice) = choice_of(EditorSetting::into_words(setting), source) {
            return Ok(choice);
        }
    }
    from_variable("VISUAL", EditorSource::Visual)
        .or_else(|| from_variable("EDITOR", EditorSource::Editor))
        .ok_or(RunError::NoEditor {
            config_file: config.file,
        })
}

/// `None` for no words (an empty layer is skipped); the first word is the program.
fn choice_of(words: Vec<String>, source: EditorSource) -> Option<EditorChoice> {
    let mut words = words.into_iter();
    let program = words.next()?;
    Some(EditorChoice {
        program,
        args: words.collect(),
        source,
    })
}

/// Starts the editor with `document` as the last argument, waits, and returns its exit code as
/// `exit_code_of` maps it. A program that cannot be started is an error naming it and its layer.
pub fn launch(choice: &EditorChoice, document: &Path) -> Result<u8, RunError> {
    let status = Command::new(&choice.program)
        .args(&choice.args)
        .arg(document)
        .status()
        .map_err(|error| RunError::EditorStart {
            program: choice.program.clone(),
            source: choice.source.clone(),
            error,
        })?;
    Ok(exit_code_of(status.code()))
}

/// The exit code of `ff edit`: the editor's own code when it fits 0..=255. A process killed by a
/// signal has no code (`None`), and a code outside the range (Windows reports 32 bits) cannot be
/// passed on unchanged without risking 0 after truncation; both become 1.
pub fn exit_code_of(code: Option<i32>) -> u8 {
    match code {
        Some(code) => u8::try_from(code).unwrap_or(1),
        None => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup_in<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    fn config_with(
        setting: Option<EditorSetting>,
    ) -> impl FnOnce() -> Result<EditorConfig, RunError> {
        move || {
            Ok(EditorConfig {
                file: Some(PathBuf::from("c.toml")),
                setting,
            })
        }
    }

    fn no_config() -> Result<EditorConfig, RunError> {
        config_with(None)()
    }

    fn never_read() -> Result<EditorConfig, RunError> {
        panic!("the config file must not be read");
    }

    fn program(text: &str) -> Option<EditorSetting> {
        Some(EditorSetting::Program(text.to_string()))
    }

    fn all_layers() -> [(&'static str, &'static str); 4] {
        [
            ("FF_EDITOR", "ffe"),
            ("VISUAL", "vis"),
            ("EDITOR", "ed"),
            ("UNRELATED", "x"),
        ]
    }

    fn chosen(
        flag: Option<&str>,
        pairs: &[(&str, &str)],
        config: Option<EditorSetting>,
    ) -> EditorChoice {
        choose_editor(flag, lookup_in(pairs), config_with(config)).unwrap()
    }

    #[test]
    fn the_flag_beats_every_other_layer_without_reading_the_config() {
        let choice = choose_editor(Some("flag -x"), lookup_in(&all_layers()), never_read).unwrap();
        assert_eq!(choice.program, "flag");
        assert_eq!(choice.args, ["-x"]);
        assert_eq!(choice.source, EditorSource::Flag);
    }

    #[test]
    fn ff_editor_beats_the_config_without_reading_it() {
        let choice = choose_editor(None, lookup_in(&all_layers()), never_read).unwrap();
        assert_eq!(choice.program, "ffe");
        assert_eq!(choice.source, EditorSource::FfEditor);
    }

    #[test]
    fn the_config_beats_visual_and_editor() {
        let choice = chosen(None, &all_layers()[1..], program("cfg"));
        assert_eq!(choice.program, "cfg");
        assert_eq!(choice.source, EditorSource::Config(PathBuf::from("c.toml")));
    }

    #[test]
    fn visual_beats_editor_and_editor_is_the_last_layer() {
        assert_eq!(chosen(None, &all_layers()[1..], None).program, "vis");
        let choice = chosen(None, &all_layers()[2..], None);
        assert_eq!(choice.program, "ed");
        assert_eq!(choice.source, EditorSource::Editor);
    }

    #[test]
    fn empty_and_blank_layers_are_skipped() {
        let pairs = [("FF_EDITOR", ""), ("VISUAL", "  \t "), ("EDITOR", "ed")];
        assert_eq!(chosen(Some(""), &pairs, None).program, "ed");
        assert_eq!(chosen(Some("   "), &pairs, None).program, "ed");
    }

    #[test]
    fn no_layer_gives_the_no_editor_error_with_the_config_location() {
        let error = choose_editor(None, lookup_in(&[]), no_config).unwrap_err();
        let RunError::NoEditor { config_file } = error else {
            panic!("expected NoEditor, got {error:?}");
        };
        assert_eq!(config_file, Some(PathBuf::from("c.toml")));
    }

    #[test]
    fn strings_split_on_ascii_whitespace_without_quote_handling() {
        let pairs = [("EDITOR", "  emacsclient\t-n  \"a b\" ")];
        let choice = chosen(None, &pairs, None);
        assert_eq!(choice.program, "emacsclient");
        assert_eq!(choice.args, ["-n", "\"a", "b\""]);
    }

    #[test]
    fn a_config_string_is_split_and_an_array_is_used_verbatim() {
        let split = chosen(None, &[], program("emacsclient -n"));
        assert_eq!(
            (split.program.as_str(), split.args),
            ("emacsclient", vec!["-n".to_string()])
        );
        let array = chosen(
            None,
            &[],
            Some(EditorSetting::Command(vec![
                "/opt/my editor/emacs".to_string(),
                "-n -q".to_string(),
            ])),
        );
        assert_eq!(array.program, "/opt/my editor/emacs");
        assert_eq!(array.args, ["-n -q"]);
    }

    #[test]
    fn a_failing_config_read_is_an_error_only_when_that_layer_is_reached() {
        let broken = || Err(RunError::NoDataPath);
        assert!(choose_editor(Some("x"), lookup_in(&[]), broken).is_ok());
        assert!(choose_editor(None, lookup_in(&[]), broken).is_err());
    }

    #[test]
    fn exit_codes_are_passed_on_and_odd_statuses_become_one() {
        assert_eq!(exit_code_of(Some(0)), 0);
        assert_eq!(exit_code_of(Some(3)), 3);
        assert_eq!(exit_code_of(Some(255)), 255);
        assert_eq!(exit_code_of(Some(256)), 1);
        assert_eq!(exit_code_of(Some(-1)), 1);
        assert_eq!(exit_code_of(None), 1);
    }
}
