//! Parser of grammar definition files (`type: grammar`): `language`, then `categories`, then
//! `classes`. Problems become diagnostics; an item that cannot be built is dropped, the rest is kept.
//! Keys the parser does not know are ignored, as in language and script definition files.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;

use serde::Deserialize;
use serde_norway::Value;

use crate::diag::Diagnostic;
use crate::grammar::{Category, CategoryValue, Class, ClassKind, GrammarDefinition};
use crate::model::Origin;

const TYPE_LINE: &str = "type: grammar";
const FORBIDDEN_TAG_CHARS: &str = "{}[]()=;,?";
const RESERVED_TAG_PREFIXES: [&str; 2] = ["##", "//"];

const INVALID: &str = "grammar-invalid";
const MISSING_FIELD: &str = "grammar-missing-field";
const INVALID_TAG: &str = "grammar-invalid-tag";
const DUPLICATE_TAG: &str = "grammar-duplicate-tag";
const UNKNOWN_KIND: &str = "grammar-unknown-kind";
const UNKNOWN_CATEGORY: &str = "grammar-unknown-category";
const REPEATED_CATEGORY: &str = "grammar-repeated-category";
const NO_VALUES: &str = "grammar-no-values";
const NO_TESTS: &str = "grammar-no-tests";

#[derive(Deserialize)]
struct RawFile {
    language: Option<String>,
    categories: Option<Vec<Value>>,
    classes: Option<Vec<Value>>,
}

#[derive(Deserialize)]
struct RawCategory {
    tag: Option<String>,
    name: Option<String>,
    tests: Option<Vec<String>>,
    description: Option<String>,
    values: Option<Vec<Value>>,
}

#[derive(Deserialize)]
struct RawValue {
    tag: Option<String>,
    name: Option<String>,
    tests: Option<Vec<String>>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct RawClass {
    tag: Option<String>,
    name: Option<String>,
    kind: Option<String>,
    tests: Option<Vec<String>>,
    description: Option<String>,
    categories: Option<Vec<String>>,
}

/// Whether the text has a top-level `type: grammar` line, found by a text scan so that it is known
/// even when the YAML of the file cannot be parsed.
pub fn declares_grammar(text: &str) -> bool {
    text.lines().any(|line| line.trim_end() == TYPE_LINE)
}

/// The grammar of a file whose YAML is `value`, and one diagnostic per problem. `text` is the same
/// YAML as text, used for line numbers. There is no grammar when `language` is missing.
pub fn parse_grammar(
    path: &Path,
    value: &Value,
    text: &str,
) -> (Option<GrammarDefinition>, Vec<Diagnostic>) {
    let mut parser = GrammarParser {
        path,
        source: Source {
            lines: text.lines().collect(),
        },
        diagnostics: Vec::new(),
        tag_lines: HashMap::new(),
    };
    let grammar = parser.parse(value);
    (grammar, parser.diagnostics)
}

struct GrammarParser<'a> {
    path: &'a Path,
    source: Source<'a>,
    diagnostics: Vec<Diagnostic>,
    /// The line of the first use of each tag; classes, categories and values share one namespace.
    tag_lines: HashMap<String, u32>,
}

impl GrammarParser<'_> {
    fn parse(&mut self, value: &Value) -> Option<GrammarDefinition> {
        let raw: RawFile = match serde_norway::from_value(value.clone()) {
            Ok(raw) => raw,
            Err(error) => {
                let message = format!(
                    "grammar file is not a {{language, categories, classes}} mapping: {error}"
                );
                self.error(None, INVALID, message);
                return None;
            }
        };
        let language_line = self.source.top_level_key("language").unwrap_or(1);
        let Some(language) = raw.language.filter(|code| !code.trim().is_empty()) else {
            self.error(
                None,
                INVALID,
                "grammar file has a missing or empty `language`".into(),
            );
            return None;
        };
        let categories_key = self.source.top_level_key("categories");
        let classes_key = self.source.top_level_key("classes");
        if let (Some(categories), Some(classes)) = (categories_key, classes_key)
            && classes < categories
        {
            let message = "`classes` must come after `categories`".to_string();
            self.error(Some(classes), INVALID, message);
        }
        let categories = self.categories(raw.categories.unwrap_or_default(), categories_key);
        let classes = self.classes(raw.classes.unwrap_or_default(), classes_key, &categories);
        Some(GrammarDefinition {
            language,
            categories,
            classes,
            origin: Origin {
                path: self.path.to_path_buf(),
                line: language_line,
            },
        })
    }

    fn categories(&mut self, items: Vec<Value>, key_line: Option<u32>) -> Vec<Category> {
        let lines = self
            .source
            .entry_lines(key_line, items.len(), key_line.unwrap_or(1));
        let mut categories = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let line = lines[index];
            let next_line = lines.get(index + 1).copied();
            if let Some(category) = self.category(item, line, next_line) {
                categories.push(category);
            }
        }
        categories
    }

    fn category(&mut self, item: &Value, line: u32, next_line: Option<u32>) -> Option<Category> {
        let raw: RawCategory = self.item_of(item, line, "category")?;
        let (tag, name) = self.tag_and_name(raw.tag, raw.name, line, "category")?;
        self.register_tag(&tag, line);
        self.warn_without_tests("category", &tag, raw.tests.as_deref(), line);
        let values = raw.values.unwrap_or_default();
        if values.is_empty() {
            self.error(
                Some(line),
                NO_VALUES,
                format!("category \"{tag}\" has no values"),
            );
        }
        let key_line = self.source.nested_key(line, next_line, "values");
        let value_lines = self.source.entry_lines(key_line, values.len(), line);
        let values = values
            .iter()
            .zip(value_lines)
            .filter_map(|(value, value_line)| self.category_value(value, value_line))
            .collect();
        Some(Category {
            tag,
            name,
            tests: raw.tests.unwrap_or_default(),
            description: raw.description,
            values,
            line,
        })
    }

    fn category_value(&mut self, item: &Value, line: u32) -> Option<CategoryValue> {
        let raw: RawValue = self.item_of(item, line, "value")?;
        let (tag, name) = self.tag_and_name(raw.tag, raw.name, line, "value")?;
        self.register_tag(&tag, line);
        self.warn_without_tests("value", &tag, raw.tests.as_deref(), line);
        Some(CategoryValue {
            tag,
            name,
            tests: raw.tests.unwrap_or_default(),
            description: raw.description,
            line,
        })
    }

    fn classes(
        &mut self,
        items: Vec<Value>,
        key_line: Option<u32>,
        categories: &[Category],
    ) -> Vec<Class> {
        let lines = self
            .source
            .entry_lines(key_line, items.len(), key_line.unwrap_or(1));
        items
            .iter()
            .zip(lines)
            .filter_map(|(item, line)| self.class(item, line, categories))
            .collect()
    }

    fn class(&mut self, item: &Value, line: u32, categories: &[Category]) -> Option<Class> {
        let raw: RawClass = self.item_of(item, line, "class")?;
        let (tag, name) = self.tag_and_name(raw.tag, raw.name, line, "class")?;
        self.register_tag(&tag, line);
        self.warn_without_tests("class", &tag, raw.tests.as_deref(), line);
        let kind = self.kind(raw.kind, &tag, line)?;
        let Some(class_categories) = raw.categories else {
            let message = format!("class \"{tag}\" has no `categories` list");
            self.error(Some(line), MISSING_FIELD, message);
            return None;
        };
        self.check_categories(&tag, &class_categories, categories, line);
        Some(Class {
            tag,
            name,
            kind,
            tests: raw.tests.unwrap_or_default(),
            description: raw.description,
            categories: class_categories,
            line,
        })
    }

    fn kind(&mut self, kind: Option<String>, class_tag: &str, line: u32) -> Option<ClassKind> {
        let Some(kind) = kind else {
            let message = format!("class \"{class_tag}\" has no `kind`");
            self.error(Some(line), MISSING_FIELD, message);
            return None;
        };
        let parsed = ClassKind::from_name(&kind);
        if parsed.is_none() {
            let message = format!("class \"{class_tag}\" has kind \"{kind}\"; use word or phrase");
            self.error(Some(line), UNKNOWN_KIND, message);
        }
        parsed
    }

    fn check_categories(
        &mut self,
        class_tag: &str,
        used: &[String],
        known: &[Category],
        line: u32,
    ) {
        for (index, tag) in used.iter().enumerate() {
            if !known.iter().any(|category| category.tag == *tag) {
                let message =
                    format!("class \"{class_tag}\" uses category \"{tag}\", which is not defined");
                self.error(Some(line), UNKNOWN_CATEGORY, message);
            } else if used[..index].contains(tag) {
                let message =
                    format!("class \"{class_tag}\" lists category \"{tag}\" more than once");
                self.error(Some(line), REPEATED_CATEGORY, message);
            }
        }
    }

    /// The item as `T`; a value of another shape is reported and dropped.
    fn item_of<T: for<'de> Deserialize<'de>>(
        &mut self,
        item: &Value,
        line: u32,
        what: &str,
    ) -> Option<T> {
        match serde_norway::from_value(item.clone()) {
            Ok(raw) => Some(raw),
            Err(error) => {
                let message = format!("{what} is not a mapping of the expected fields: {error}");
                self.error(Some(line), INVALID, message);
                None
            }
        }
    }

    /// The tag and name of an item, or `None` after reporting what is missing.
    fn tag_and_name(
        &mut self,
        tag: Option<String>,
        name: Option<String>,
        line: u32,
        what: &str,
    ) -> Option<(String, String)> {
        let tag = self.required(tag, "tag", what, line);
        let name = self.required(name, "name", what, line);
        let (tag, name) = (tag?, name?);
        if let Some(problem) = tag_problem(&tag) {
            let message = format!("{what} tag \"{tag}\" is invalid: {problem}");
            self.error(Some(line), INVALID_TAG, message);
        }
        Some((tag, name))
    }

    fn required(
        &mut self,
        field: Option<String>,
        key: &str,
        what: &str,
        line: u32,
    ) -> Option<String> {
        let field = field.filter(|value| !value.trim().is_empty());
        if field.is_none() {
            let message = format!("{what} has a missing or empty `{key}`");
            self.error(Some(line), MISSING_FIELD, message);
        }
        field
    }

    fn register_tag(&mut self, tag: &str, line: u32) {
        match self.tag_lines.entry(tag.to_string()) {
            Entry::Vacant(slot) => {
                slot.insert(line);
            }
            Entry::Occupied(first) => {
                let message = format!("tag \"{tag}\" is already used at line {}", first.get());
                self.error(Some(line), DUPLICATE_TAG, message);
            }
        }
    }

    fn warn_without_tests(&mut self, what: &str, tag: &str, tests: Option<&[String]>, line: u32) {
        if tests.is_none_or(<[String]>::is_empty) {
            let message = format!("{what} \"{tag}\" has no tests");
            self.diagnostics.push(Diagnostic::warning(
                self.path,
                Some(line),
                NO_TESTS,
                message,
            ));
        }
    }

    fn error(&mut self, line: Option<u32>, code: &'static str, message: String) {
        self.diagnostics
            .push(Diagnostic::error(self.path, line, code, message));
    }
}

/// Why a tag is not allowed, or `None` when it is.
fn tag_problem(tag: &str) -> Option<String> {
    if tag.chars().any(char::is_whitespace) {
        return Some("it contains whitespace".to_string());
    }
    if let Some(character) = tag.chars().find(|c| FORBIDDEN_TAG_CHARS.contains(*c)) {
        return Some(format!("it contains `{character}`"));
    }
    RESERVED_TAG_PREFIXES
        .iter()
        .find(|prefix| tag.starts_with(**prefix))
        .map(|prefix| format!("it starts with `{prefix}`"))
}

/// The lines of the file, to give each list item the line of its `- `. Value positions are not
/// kept by the YAML reader, so this is a text scan like the one for language and script files.
struct Source<'a> {
    lines: Vec<&'a str>,
}

impl Source<'_> {
    fn top_level_key(&self, key: &str) -> Option<u32> {
        self.find_key(1, self.end_line(), key, true)
    }

    /// A key written inside the item that starts at `from` and ends before `to`.
    fn nested_key(&self, from: u32, to: Option<u32>, key: &str) -> Option<u32> {
        self.find_key(from, to.unwrap_or_else(|| self.end_line()), key, false)
    }

    fn end_line(&self) -> u32 {
        line_number(self.lines.len() + 1)
    }

    fn find_key(&self, from: u32, to: u32, key: &str, top_level: bool) -> Option<u32> {
        (from..to).find(|&number| {
            let line = self.line(number);
            let content = key_content(line);
            let is_top_level = line.len() == content.len();
            (!top_level || is_top_level)
                && content
                    .strip_prefix(key)
                    .is_some_and(|rest| rest.starts_with(':'))
        })
    }

    fn line(&self, number: u32) -> &str {
        self.lines.get(number as usize - 1).copied().unwrap_or("")
    }

    /// The line of each of `count` list items under the key written at `key_line`. Items that are
    /// not written one `- ` per line (flow style), or a missing key, get `fallback`.
    fn entry_lines(&self, key_line: Option<u32>, count: usize, fallback: u32) -> Vec<u32> {
        let mut found = key_line.map_or_else(Vec::new, |number| self.scan_entries(number));
        found.resize(count, fallback);
        found
    }

    fn scan_entries(&self, key_line: u32) -> Vec<u32> {
        let key_line_text = self.line(key_line);
        let key_indent = key_line_text.len() - key_content(key_line_text).len();
        let mut entries = Vec::new();
        let mut entry_indent = None;
        for number in key_line + 1..self.end_line() {
            let line = self.line(number);
            let content = line.trim_start();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }
            let indent = line.len() - content.len();
            if indent < key_indent || (indent == key_indent && !is_entry_start(content)) {
                break; // the next key of the same or an outer level
            }
            if is_entry_start(content) && *entry_indent.get_or_insert(indent) == indent {
                entries.push(number);
            }
        }
        entries
    }
}

/// The line without its indent and without a leading `- ` (a key may share a line with it).
fn key_content(line: &str) -> &str {
    let content = line.trim_start();
    content.strip_prefix("- ").map_or(content, str::trim_start)
}

fn is_entry_start(content: &str) -> bool {
    content == "-" || content.starts_with("- ")
}

fn line_number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GERMAN: &str = "\
type: grammar
language: deu
categories:
  - tag: g
    name: Gender
    tests: [ \"Check the article\" ]
    values:
      - { tag: m, name: masculine, tests: [ \"Takes *der*\" ] }
      - { tag: f, name: feminine,  tests: [ \"Takes *die*\" ] }
  - tag: n
    name: Number
    description: Singular or plural
    tests: [ \"...\" ]
    values: [ { tag: sg, name: singular, tests: [ \"...\" ] }, { tag: pl, name: plural, tests: [ \"...\" ] } ]
  - tag: irr
    name: Irregular
    tests: [ \"...\" ]
    values: [ { tag: irr_v, name: irregular, tests: [ \"...\" ] } ]
classes:
  - tag: N
    name: Noun
    kind: word
    tests:
      - Names a thing
      - Takes an article
    categories: [n, g]
  - tag: NP
    name: Noun phrase
    kind: phrase
    tests: [ \"Head is a noun\" ]
    categories: [g, n]
  - tag: V
    name: Verb
    kind: word
    tests: [ \"Denotes an action\" ]
    categories:
      - irr
";

    fn parse(text: &str) -> (Option<GrammarDefinition>, Vec<String>) {
        let value: Value = serde_norway::from_str(text).unwrap();
        let (grammar, diagnostics) = parse_grammar(Path::new("g.ff"), &value, text);
        (
            grammar,
            diagnostics.iter().map(ToString::to_string).collect(),
        )
    }

    /// A one-category, one-class file with `extra` lines inserted into the first class.
    fn file(categories: &str, classes: &str) -> String {
        format!("type: grammar\nlanguage: deu\ncategories:\n{categories}classes:\n{classes}")
    }

    /// Lines of a YAML block, each ending in a newline, with their indentation kept.
    fn block(lines: &[&str]) -> String {
        lines.iter().map(|line| format!("{line}\n")).collect()
    }

    const CATEGORY: &str =
        "  - { tag: g, name: G, tests: [t], values: [ { tag: m, name: M, tests: [t] } ] }\n";
    const CLASS: &str = "  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g] }\n";

    fn diagnostics_of(categories: &str, classes: &str) -> Vec<String> {
        parse(&file(categories, classes)).1
    }

    #[test]
    fn the_german_sample_parses_in_file_order_with_lines() {
        let (grammar, diagnostics) = parse(GERMAN);
        assert_eq!(diagnostics, Vec::<String>::new());
        let grammar = grammar.unwrap();
        assert_eq!(grammar.language, "deu");
        assert_eq!(grammar.origin.line, 2);
        let categories: Vec<_> = grammar
            .categories
            .iter()
            .map(|c| (c.tag.as_str(), c.line))
            .collect();
        assert_eq!(categories, [("g", 4), ("n", 10), ("irr", 15)]);
        let values: Vec<_> = grammar.categories[0]
            .values
            .iter()
            .map(|v| (v.tag.as_str(), v.line))
            .collect();
        assert_eq!(values, [("m", 8), ("f", 9)]);
        assert_eq!(
            grammar.categories[1].description.as_deref(),
            Some("Singular or plural")
        );
        let classes: Vec<_> = grammar
            .classes
            .iter()
            .map(|c| (c.tag.as_str(), c.kind, c.line))
            .collect();
        assert_eq!(
            classes,
            [
                ("N", ClassKind::Word, 20),
                ("NP", ClassKind::Phrase, 27),
                ("V", ClassKind::Word, 32)
            ]
        );
    }

    #[test]
    fn a_class_keeps_the_writing_order_of_its_categories() {
        let grammar = parse(GERMAN).0.unwrap();
        assert_eq!(grammar.classes[0].categories, ["n", "g"]);
        assert_eq!(grammar.classes[1].categories, ["g", "n"]);
        assert_eq!(
            grammar.classes[0].tests,
            ["Names a thing", "Takes an article"]
        );
    }

    #[test]
    fn crlf_gives_the_same_lines() {
        let (grammar, diagnostics) = parse(&GERMAN.replace('\n', "\r\n"));
        assert!(diagnostics.is_empty());
        assert_eq!(grammar.unwrap().classes[2].line, 32);
    }

    #[test]
    fn valid_file_with_unknown_keys_is_accepted_and_the_keys_are_ignored() {
        let text = format!("{}extra: 1\n", file(CATEGORY, CLASS))
            .replace("name: Noun,", "name: Noun, colour: red,");
        assert_eq!(parse(&text).1, Vec::<String>::new());
    }

    #[test]
    fn duplicate_tag_across_classes_categories_and_values_names_the_first_line() {
        let classes = "  - { tag: m, name: Noun, kind: word, tests: [t], categories: [g] }\n";
        assert_eq!(
            diagnostics_of(CATEGORY, classes),
            ["g.ff:6: error[grammar-duplicate-tag]: tag \"m\" is already used at line 4"]
        );
        let categories =
            "  - { tag: g, name: G, tests: [t], values: [ { tag: g, name: M, tests: [t] } ] }\n";
        assert_eq!(
            diagnostics_of(categories, CLASS),
            ["g.ff:4: error[grammar-duplicate-tag]: tag \"g\" is already used at line 4"]
        );
    }

    #[test]
    fn invalid_tags_are_errors() {
        for (tag, problem) in [
            ("\"a b\"", "it contains whitespace"),
            ("\"a{\"", "it contains `{`"),
            ("\"a?\"", "it contains `?`"),
            ("\"##x\"", "it starts with `##`"),
            ("\"//x\"", "it starts with `//`"),
            ("\"a;b\"", "it contains `;`"),
        ] {
            let classes =
                format!("  - {{ tag: {tag}, name: N, kind: word, tests: [t], categories: [g] }}\n");
            let shown = tag.trim_matches('"');
            assert_eq!(
                diagnostics_of(CATEGORY, &classes),
                [format!(
                    "g.ff:6: error[grammar-invalid-tag]: class tag \"{shown}\" is invalid: {problem}"
                )],
                "{tag}"
            );
        }
    }

    #[test]
    fn tags_are_case_sensitive() {
        let classes = "  - { tag: G, name: N, kind: word, tests: [t], categories: [g] }\n";
        assert_eq!(diagnostics_of(CATEGORY, classes), Vec::<String>::new());
    }

    #[test]
    fn class_with_unknown_or_repeated_category_is_an_error() {
        let classes = "  - { tag: N, name: N, kind: word, tests: [t], categories: [g, x, g] }\n";
        assert_eq!(
            diagnostics_of(CATEGORY, classes),
            [
                "g.ff:6: error[grammar-unknown-category]: class \"N\" uses category \"x\", which is not defined",
                "g.ff:6: error[grammar-repeated-category]: class \"N\" lists category \"g\" more than once",
            ]
        );
    }

    #[test]
    fn unknown_kind_and_missing_fields_are_errors_and_the_item_is_dropped() {
        let classes = block(&[
            "  - { tag: A, name: A, kind: sentence, tests: [t], categories: [g] }",
            "  - { tag: B, name: B, tests: [t], categories: [g] }",
            "  - { tag: C, name: C, kind: word, tests: [t] }",
            "  - { name: D, kind: word, tests: [t], categories: [g] }",
            "  - { tag: E, kind: word, tests: [t], categories: [g] }",
            "  - { tag: F, name: F, kind: word, tests: [t], categories: [] }",
        ]);
        let (grammar, diagnostics) = parse(&file(CATEGORY, &classes));
        assert_eq!(
            diagnostics,
            [
                "g.ff:6: error[grammar-unknown-kind]: class \"A\" has kind \"sentence\"; use word or phrase",
                "g.ff:7: error[grammar-missing-field]: class \"B\" has no `kind`",
                "g.ff:8: error[grammar-missing-field]: class \"C\" has no `categories` list",
                "g.ff:9: error[grammar-missing-field]: class has a missing or empty `tag`",
                "g.ff:10: error[grammar-missing-field]: class has a missing or empty `name`",
            ]
        );
        let classes: Vec<_> = grammar
            .unwrap()
            .classes
            .iter()
            .map(|c| c.tag.clone())
            .collect();
        assert_eq!(classes, ["F"]);
    }

    #[test]
    fn category_without_values_is_an_error() {
        let categories = "  - { tag: g, name: G, tests: [t] }\n  - { tag: h, name: H, tests: [t], values: [] }\n";
        assert_eq!(
            diagnostics_of(categories, ""),
            [
                "g.ff:4: error[grammar-no-values]: category \"g\" has no values",
                "g.ff:5: error[grammar-no-values]: category \"h\" has no values",
            ]
        );
    }

    #[test]
    fn missing_or_empty_tests_are_warnings_one_per_item_with_its_line() {
        let categories = block(&[
            "  - tag: g",
            "    name: G",
            "    values:",
            "      - { tag: m, name: M }",
            "      - { tag: f, name: F, tests: [] }",
        ]);
        let classes = "  - { tag: N, name: N, kind: word, categories: [g] }\n";
        assert_eq!(
            diagnostics_of(&categories, classes),
            [
                "g.ff:4: warning[grammar-no-tests]: category \"g\" has no tests",
                "g.ff:7: warning[grammar-no-tests]: value \"m\" has no tests",
                "g.ff:8: warning[grammar-no-tests]: value \"f\" has no tests",
                "g.ff:10: warning[grammar-no-tests]: class \"N\" has no tests",
            ]
        );
    }

    #[test]
    fn missing_language_gives_no_grammar() {
        let (grammar, diagnostics) = parse("type: grammar\ncategories: []\n");
        assert!(grammar.is_none());
        assert_eq!(
            diagnostics,
            ["g.ff: error[grammar-invalid]: grammar file has a missing or empty `language`"]
        );
    }

    #[test]
    fn classes_before_categories_is_an_error() {
        let text = "type: grammar\nlanguage: deu\nclasses: []\ncategories: []\n";
        assert_eq!(
            parse(text).1,
            ["g.ff:3: error[grammar-invalid]: `classes` must come after `categories`"]
        );
    }

    #[test]
    fn an_item_that_is_not_a_mapping_is_reported_at_its_line() {
        let text = "type: grammar\nlanguage: deu\ncategories:\n  - just text\nclasses: []\n";
        let (_, diagnostics) = parse(text);
        assert_eq!(diagnostics.len(), 1);
        assert!(
            diagnostics[0].starts_with("g.ff:4: error[grammar-invalid]: category is not a mapping")
        );
    }

    #[test]
    fn grammar_files_are_recognised_by_text() {
        assert!(declares_grammar("type: grammar\nlanguage: [\n"));
        assert!(!declares_grammar("type: language\n"));
        assert!(!declares_grammar("  type: grammar\n"));
    }
}
