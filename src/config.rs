//! Where the data directories come from: `--path`, `PHRASEFORGE_PATH`, or the TOML config file.

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::RunError;

const PATH_VARIABLE: &str = "PHRASEFORGE_PATH";
const CONFIG_FILE_VARIABLE: &str = "FF_CONFIG";

/// A config file that exists but cannot be used; names the file and, when known, the line.
#[derive(Debug)]
pub struct ConfigError {
    file: PathBuf,
    line: Option<usize>,
    message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// The keys of the config file. Unknown keys are ignored.
#[derive(Debug, Default, Deserialize)]
struct ConfigFile {
    #[serde(default)]
    path: Vec<PathBuf>,
}

/// The `editor` key only. It is parsed apart from `path`, so a bad `editor` never breaks the
/// commands that need `path`, and a bad `path` never blocks the editor lookup.
#[derive(Debug, Default, Deserialize)]
struct EditorKeys {
    editor: Option<EditorSetting>,
}

/// `editor = "emacsclient -n"` (split on whitespace) or `editor = ["/path with space/emacs", "-n"]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum EditorSetting {
    Program(String),
    Command(Vec<String>),
}

impl EditorSetting {
    /// The program followed by its arguments; a string is split, an array is used as it is.
    pub fn into_words(self) -> Vec<String> {
        match self {
            EditorSetting::Program(text) => crate::editor::split_words(&text),
            EditorSetting::Command(words) => words,
        }
    }
}

/// What the config file says about the editor, and where the file is (for messages).
#[derive(Debug)]
pub struct EditorConfig {
    /// `None` when no location can be derived (`HOME` or `APPDATA` missing).
    pub file: Option<PathBuf>,
    pub setting: Option<EditorSetting>,
}

/// The data directories: the first non-empty layer wins as a whole.
/// The config file is read only when the earlier layers are empty.
pub fn resolve_data_paths(cli_paths: &[PathBuf]) -> Result<Vec<PathBuf>, RunError> {
    pick_first_non_empty(
        cli_paths.to_vec(),
        paths_from_variable(env::var_os(PATH_VARIABLE)),
        || match config_file_location(|name| env::var_os(name), cfg!(windows)) {
            Some(file) => read_config_paths(&file),
            None => Ok(Vec::new()),
        },
    )
}

fn pick_first_non_empty(
    cli_paths: Vec<PathBuf>,
    variable_paths: Vec<PathBuf>,
    file_paths: impl FnOnce() -> Result<Vec<PathBuf>, ConfigError>,
) -> Result<Vec<PathBuf>, RunError> {
    if !cli_paths.is_empty() {
        return Ok(cli_paths);
    }
    if !variable_paths.is_empty() {
        return Ok(variable_paths);
    }
    let from_file = file_paths().map_err(RunError::Config)?;
    if from_file.is_empty() {
        Err(RunError::NoDataPath)
    } else {
        Ok(from_file)
    }
}

/// Splits with the OS separator. An unset or empty variable, and empty entries, give no paths.
fn paths_from_variable(value: Option<OsString>) -> Vec<PathBuf> {
    let Some(value) = value else {
        return Vec::new();
    };
    env::split_paths(&value)
        .filter(|path| !path.as_os_str().is_empty())
        .collect()
}

/// `None` when no location can be derived (`HOME` or `APPDATA` missing); that is not an error.
/// The environment lookup and the OS are parameters so both OS branches are testable anywhere.
fn config_file_location(
    lookup: impl Fn(&str) -> Option<OsString>,
    windows: bool,
) -> Option<PathBuf> {
    let non_empty = |name: &str| lookup(name).filter(|value| !value.is_empty());
    if let Some(file) = non_empty(CONFIG_FILE_VARIABLE) {
        return Some(PathBuf::from(file));
    }
    let config_dir = if windows {
        PathBuf::from(non_empty("APPDATA")?)
    } else if let Some(xdg) = non_empty("XDG_CONFIG_HOME") {
        PathBuf::from(xdg)
    } else {
        PathBuf::from(non_empty("HOME")?).join(".config")
    };
    Some(config_dir.join("ff").join("config.toml"))
}

/// The `editor` key of the config file at its usual location. Called only when `--editor` and
/// `FF_EDITOR` are not set; an invalid file is an error only here, never for other commands.
pub fn read_config_editor() -> Result<EditorConfig, RunError> {
    let file = config_file_location(|name| env::var_os(name), cfg!(windows));
    let setting = match &file {
        Some(file) => read_editor_setting(file).map_err(RunError::Config)?,
        None => None,
    };
    Ok(EditorConfig { file, setting })
}

/// The file text, or `None` when the file does not exist; any other read failure is an error.
fn read_config_text(file: &Path) -> Result<Option<String>, ConfigError> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ConfigError {
            file: file.to_path_buf(),
            line: None,
            message: error.to_string(),
        }),
    }
}

fn toml_error(text: &str, file: &Path, error: &toml::de::Error) -> ConfigError {
    ConfigError {
        file: file.to_path_buf(),
        line: error.span().map(|span| line_of_offset(text, span.start)),
        message: error.message().to_string(),
    }
}

/// A missing file gives no paths; an unreadable or invalid one is an error.
fn read_config_paths(file: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    match read_config_text(file)? {
        Some(text) => parse_config_paths(&text, file),
        None => Ok(Vec::new()),
    }
}

/// A missing file or an absent key gives no setting; an unreadable or invalid one is an error.
fn read_editor_setting(file: &Path) -> Result<Option<EditorSetting>, ConfigError> {
    match read_config_text(file)? {
        Some(text) => parse_config_editor(&text, file),
        None => Ok(None),
    }
}

/// An empty string or array (or one that starts with an empty program name) is an error.
fn parse_config_editor(text: &str, file: &Path) -> Result<Option<EditorSetting>, ConfigError> {
    let keys: EditorKeys = toml::from_str(text).map_err(|error| toml_error(text, file, &error))?;
    let Some(setting) = keys.editor else {
        return Ok(None);
    };
    let words = setting.clone().into_words();
    if words.first().is_none_or(|program| program.is_empty()) {
        return Err(ConfigError {
            file: file.to_path_buf(),
            line: None,
            message: "`editor` must be a non-empty string or a non-empty array of strings \
                      that starts with the program name"
                .to_string(),
        });
    }
    Ok(Some(setting))
}

/// Relative directories are resolved against the directory of the config file
/// (`Path::join` keeps an absolute right-hand side as it is).
fn parse_config_paths(text: &str, file: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    let config: ConfigFile =
        toml::from_str(text).map_err(|error| toml_error(text, file, &error))?;
    let config_dir = file.parent().unwrap_or(Path::new(""));
    Ok(config
        .path
        .into_iter()
        .map(|dir| config_dir.join(dir))
        .collect())
}

/// The 1-based line that contains the byte offset.
fn line_of_offset(text: &str, offset: usize) -> usize {
    let before = &text.as_bytes()[..offset.min(text.len())];
    before.iter().filter(|&&byte| byte == b'\n').count() + 1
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

    fn location(pairs: &[(&str, &str)], windows: bool) -> Option<PathBuf> {
        config_file_location(lookup_in(pairs), windows)
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn ff_config_names_the_file_on_every_os() {
        for windows in [false, true] {
            assert_eq!(
                location(
                    &[("FF_CONFIG", "my.toml"), ("HOME", "h"), ("APPDATA", "a")],
                    windows
                ),
                Some(PathBuf::from("my.toml"))
            );
        }
    }

    #[test]
    fn empty_ff_config_is_ignored() {
        assert_eq!(
            location(&[("FF_CONFIG", ""), ("HOME", "h")], false),
            Some(Path::new("h").join(".config/ff/config.toml"))
        );
    }

    #[test]
    fn xdg_config_home_beats_home() {
        assert_eq!(
            location(&[("XDG_CONFIG_HOME", "x"), ("HOME", "h")], false),
            Some(Path::new("x").join("ff").join("config.toml"))
        );
    }

    #[test]
    fn empty_or_unset_xdg_config_home_falls_back_to_home() {
        let expected = Some(
            Path::new("h")
                .join(".config")
                .join("ff")
                .join("config.toml"),
        );
        assert_eq!(
            location(&[("XDG_CONFIG_HOME", ""), ("HOME", "h")], false),
            expected
        );
        assert_eq!(location(&[("HOME", "h")], false), expected);
    }

    #[test]
    fn missing_or_empty_home_gives_no_location() {
        assert_eq!(location(&[], false), None);
        assert_eq!(location(&[("HOME", "")], false), None);
        assert_eq!(
            location(&[("XDG_CONFIG_HOME", ""), ("HOME", "")], false),
            None
        );
    }

    #[test]
    fn windows_uses_appdata_and_ignores_xdg_and_home() {
        assert_eq!(
            location(
                &[("APPDATA", "a"), ("XDG_CONFIG_HOME", "x"), ("HOME", "h")],
                true
            ),
            Some(Path::new("a").join("ff").join("config.toml"))
        );
    }

    #[test]
    fn windows_without_appdata_gives_no_location() {
        assert_eq!(
            location(&[("HOME", "h"), ("XDG_CONFIG_HOME", "x")], true),
            None
        );
        assert_eq!(location(&[("APPDATA", "")], true), None);
    }

    #[test]
    fn non_windows_ignores_appdata() {
        assert_eq!(location(&[("APPDATA", "a")], false), None);
    }

    #[test]
    fn parses_a_path_array() {
        let parsed = parse_config_paths(
            "path = [\"/abs/one\", \"/abs/two\"]\n",
            Path::new("/c/config.toml"),
        );
        assert_eq!(parsed.unwrap(), paths(&["/abs/one", "/abs/two"]));
    }

    #[test]
    fn absent_path_key_and_unknown_keys_give_no_paths() {
        let parsed = parse_config_paths("colour = \"blue\"\n", Path::new("c.toml"));
        assert_eq!(parsed.unwrap(), Vec::<PathBuf>::new());
    }

    #[test]
    fn relative_paths_resolve_against_the_config_directory() {
        let parsed = parse_config_paths(
            "path = [\"data\", \"../more\"]",
            Path::new("conf").join("config.toml").as_path(),
        );
        assert_eq!(
            parsed.unwrap(),
            vec![
                Path::new("conf").join("data"),
                Path::new("conf").join("../more")
            ]
        );
    }

    #[test]
    fn wrong_type_names_the_file_and_line() {
        let error =
            parse_config_paths("# comment\n\npath = \"/one\"\n", Path::new("c.toml")).unwrap_err();
        assert_eq!(error.line, Some(3));
        assert!(error.to_string().starts_with("c.toml:3: "), "{error}");
    }

    #[test]
    fn syntax_error_names_the_file_and_line() {
        let error = parse_config_paths("path = [\"a\"]\nthis is not toml\n", Path::new("c.toml"))
            .unwrap_err();
        assert_eq!(error.line, Some(2));
        assert!(error.to_string().starts_with("c.toml:2: "), "{error}");
    }

    #[test]
    fn variable_splits_with_the_os_separator() {
        let joined = env::join_paths(["one", "two"]).unwrap();
        assert_eq!(paths_from_variable(Some(joined)), paths(&["one", "two"]));
    }

    #[test]
    fn unset_or_empty_variable_is_an_empty_layer() {
        assert!(paths_from_variable(None).is_empty());
        assert!(paths_from_variable(Some(OsString::new())).is_empty());
    }

    fn file_layer(names: &[&str]) -> impl FnOnce() -> Result<Vec<PathBuf>, ConfigError> {
        let found = paths(names);
        move || Ok(found)
    }

    fn never_read() -> Result<Vec<PathBuf>, ConfigError> {
        panic!("the config file must not be read");
    }

    #[test]
    fn cli_beats_variable_and_file_without_reading_the_file() {
        let picked = pick_first_non_empty(paths(&["cli"]), paths(&["var"]), never_read);
        assert_eq!(picked.unwrap(), paths(&["cli"]));
    }

    #[test]
    fn variable_beats_file_without_reading_the_file() {
        let picked = pick_first_non_empty(Vec::new(), paths(&["var"]), never_read);
        assert_eq!(picked.unwrap(), paths(&["var"]));
    }

    #[test]
    fn file_is_used_when_the_other_layers_are_empty() {
        let picked = pick_first_non_empty(Vec::new(), Vec::new(), file_layer(&["file"]));
        assert_eq!(picked.unwrap(), paths(&["file"]));
    }

    #[test]
    fn layers_are_never_merged() {
        let picked =
            pick_first_non_empty(paths(&["a", "b"]), paths(&["var"]), file_layer(&["file"]));
        assert_eq!(picked.unwrap(), paths(&["a", "b"]));
    }

    #[test]
    fn no_layer_gives_the_no_data_path_error() {
        let picked = pick_first_non_empty(Vec::new(), Vec::new(), file_layer(&[]));
        assert!(matches!(picked, Err(RunError::NoDataPath)));
    }

    #[test]
    fn a_config_error_is_reported_only_when_the_file_layer_is_needed() {
        let broken = || parse_config_paths("path = 1", Path::new("c.toml"));
        let picked = pick_first_non_empty(Vec::new(), Vec::new(), broken);
        assert!(matches!(picked, Err(RunError::Config(_))));
    }

    #[test]
    fn missing_config_file_is_not_an_error() {
        let missing = env::temp_dir().join("ff-cli-surely-missing-config.toml");
        assert_eq!(read_config_paths(&missing).unwrap(), Vec::<PathBuf>::new());
    }
}
