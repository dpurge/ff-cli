use std::path::Path;

use serde::Deserialize;
use serde_norway::Value;

use crate::diag::Diagnostic;
use crate::model::{Definition, DefinitionKind, Origin};

const DIAGNOSTIC_CODE: &str = "definition-invalid";
const ITEMS_KEY: &str = "items:";
const TYPE_KEY: &str = "type:";

/// One item as written; the fields are checked afterwards so each problem gets its own message.
#[derive(Deserialize)]
struct RawItem {
    code: Option<String>,
    name: Option<String>,
    description: Option<String>,
}

/// Where the `items:` list is written, to give each item the line of its `- `.
struct ItemsLocation {
    key_line: u32,
    entry_lines: Vec<u32>,
}

impl ItemsLocation {
    /// A list that is not written one `- ` per line (flow style) falls back to the `items:` line.
    fn entry_line(&self, index: usize) -> u32 {
        self.entry_lines
            .get(index)
            .copied()
            .unwrap_or(self.key_line)
    }
}

/// The kind named by the top-level `type:` line, found by a text scan so that it is known even
/// when the YAML of the file cannot be parsed.
pub fn declared_kind(text: &str) -> Option<DefinitionKind> {
    text.lines()
        .find_map(|line| line.strip_prefix(TYPE_KEY))
        .and_then(|value| DefinitionKind::from_type(value.trim()))
}

/// The valid items of a definition file whose YAML is `value`, and one diagnostic per problem.
/// `text` is the same YAML as text, used for line numbers.
pub fn parse_definitions(
    path: &Path,
    value: &Value,
    text: &str,
) -> (Vec<Definition>, Vec<Diagnostic>) {
    let location = locate_items(text);
    let invalid = |line: Option<u32>, message: String| {
        Diagnostic::error(path, line, DIAGNOSTIC_CODE, message)
    };
    let Some(items) = value.get("items") else {
        let message = "definition file has no `items` list".to_string();
        return (Vec::new(), vec![invalid(None, message)]);
    };
    let Some(items) = items.as_sequence() else {
        let message = "`items` must be a list of {code, name, description}".to_string();
        return (Vec::new(), vec![invalid(Some(location.key_line), message)]);
    };
    let mut definitions = Vec::new();
    let mut diagnostics = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let line = location.entry_line(index);
        match parse_item(path, item, line) {
            Ok(definition) => definitions.push(definition),
            Err(message) => diagnostics.push(invalid(Some(line), message)),
        }
    }
    (definitions, diagnostics)
}

fn parse_item(path: &Path, item: &Value, line: u32) -> Result<Definition, String> {
    let raw: RawItem = serde_norway::from_value(item.clone())
        .map_err(|error| format!("item is not a {{code, name, description}} mapping: {error}"))?;
    Ok(Definition {
        code: required(raw.code, "code")?,
        name: required(raw.name, "name")?,
        description: raw.description,
        origin: Origin {
            path: path.to_path_buf(),
            line,
        },
    })
}

fn required(field: Option<String>, name: &str) -> Result<String, String> {
    field
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("item has a missing or empty `{name}`"))
}

fn locate_items(text: &str) -> ItemsLocation {
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(index, line)| (line_number(index), line));
    let key_line = lines
        .by_ref()
        .find(|(_, line)| line.starts_with(ITEMS_KEY))
        .map_or(1, |(number, _)| number);
    let mut entry_lines = Vec::new();
    let mut entry_indent = None;
    for (number, line) in lines {
        let content = line.trim_start();
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        let indent = line.len() - content.len();
        if indent == 0 && !is_entry_start(content) {
            break; // the next top-level key
        }
        if is_entry_start(content) && *entry_indent.get_or_insert(indent) == indent {
            entry_lines.push(number);
        }
    }
    ItemsLocation {
        key_line,
        entry_lines,
    }
}

fn is_entry_start(content: &str) -> bool {
    content == "-" || content.starts_with("- ")
}

fn line_number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> (Vec<Definition>, Vec<String>) {
        let value: Value = serde_norway::from_str(text).unwrap();
        let (definitions, diagnostics) = parse_definitions(Path::new("l.ff"), &value, text);
        (
            definitions,
            diagnostics.iter().map(ToString::to_string).collect(),
        )
    }

    fn summary(definitions: &[Definition]) -> Vec<(&str, &str, Option<&str>, u32)> {
        definitions
            .iter()
            .map(|d| {
                let description = d.description.as_deref();
                (d.code.as_str(), d.name.as_str(), description, d.origin.line)
            })
            .collect()
    }

    #[test]
    fn items_carry_code_name_description_and_their_line() {
        let text = "type: language\nitems:\n  - code: heb\n    name: Hebrew\n    description: Hebrew (Ivrit)\n\n  # a comment\n  - code: eng\n    name: English\n";
        let (definitions, diagnostics) = parse(text);
        assert_eq!(diagnostics, Vec::<String>::new());
        assert_eq!(
            summary(&definitions),
            [
                ("heb", "Hebrew", Some("Hebrew (Ivrit)"), 3),
                ("eng", "English", None, 8),
            ]
        );
        assert_eq!(definitions[0].origin.path, Path::new("l.ff"));
    }

    #[test]
    fn crlf_text_gives_the_same_lines() {
        let text = "type: script\r\nitems:\r\n  - code: latn\r\n    name: Latin\r\n  - {code: hebr, name: Hebrew}\r\n";
        let (definitions, _) = parse(text);
        assert_eq!(
            summary(&definitions),
            [("latn", "Latin", None, 3), ("hebr", "Hebrew", None, 5)]
        );
    }

    #[test]
    fn list_may_start_at_the_indent_of_its_key() {
        let (definitions, _) =
            parse("type: script\nitems:\n- code: a\n  name: A\n- code: b\n  name: B\nother: 1\n");
        assert_eq!(summary(&definitions)[1].3, 5);
    }

    #[test]
    fn flow_style_items_use_the_line_of_the_items_key() {
        let (definitions, diagnostics) =
            parse("type: script\nitems: [{code: a, name: A}, {code: b, name: B}]\n");
        assert!(diagnostics.is_empty());
        assert_eq!(summary(&definitions)[0].3, 2);
        assert_eq!(summary(&definitions)[1].3, 2);
    }

    #[test]
    fn an_item_without_code_or_name_is_reported_at_its_line_and_the_rest_is_kept() {
        let text = "type: language\nitems:\n  - code: a\n    name: A\n  - name: B\n  - code: c\n  - code: \"  \"\n    name: D\n  - code: e\n    name: E\n";
        let (definitions, diagnostics) = parse(text);
        assert_eq!(
            diagnostics,
            [
                "l.ff:5: error[definition-invalid]: item has a missing or empty `code`",
                "l.ff:6: error[definition-invalid]: item has a missing or empty `name`",
                "l.ff:7: error[definition-invalid]: item has a missing or empty `code`",
            ]
        );
        let codes: Vec<_> = definitions.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, ["a", "e"]);
    }

    #[test]
    fn an_item_that_is_not_a_mapping_is_reported() {
        let (definitions, diagnostics) = parse("type: language\nitems:\n  - just text\n");
        assert!(definitions.is_empty());
        assert_eq!(diagnostics.len(), 1);
        assert!(
            diagnostics[0].starts_with("l.ff:3: error[definition-invalid]: item is not a"),
            "{}",
            diagnostics[0]
        );
    }

    #[test]
    fn items_that_is_not_a_list_is_reported_at_the_items_line() {
        let (definitions, diagnostics) = parse("type: language\nitems:\n  code: a\n  name: A\n");
        assert!(definitions.is_empty());
        assert_eq!(
            diagnostics,
            [
                "l.ff:2: error[definition-invalid]: `items` must be a list of {code, name, description}"
            ]
        );
    }

    #[test]
    fn missing_items_is_reported_without_a_line() {
        let (_, diagnostics) = parse("type: language\n");
        assert_eq!(
            diagnostics,
            ["l.ff: error[definition-invalid]: definition file has no `items` list"]
        );
    }

    #[test]
    fn empty_item_list_is_valid() {
        let (definitions, diagnostics) = parse("type: language\nitems: []\n");
        assert!(definitions.is_empty());
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn declared_kind_reads_the_top_level_type_line_even_from_broken_yaml() {
        assert_eq!(
            declared_kind("type: script\nitems: [oops\n"),
            Some(DefinitionKind::Script)
        );
        assert_eq!(
            declared_kind("document: x\ntype:  language  \n"),
            Some(DefinitionKind::Language)
        );
        assert_eq!(declared_kind("type: vocabulary\n"), None);
        assert_eq!(declared_kind("  type: language\n"), None);
        assert_eq!(declared_kind("items: []\n"), None);
    }
}
