use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DocType {
    Vocabulary,
    Text,
    Dialog,
    Model,
    Inflection,
}

impl fmt::Display for DocType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            DocType::Vocabulary => "vocabulary",
            DocType::Text => "text",
            DocType::Dialog => "dialog",
            DocType::Model => "model",
            DocType::Inflection => "inflection",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct LangScript {
    pub language: String,
    pub script: String,
}

impl LangScript {
    /// The language code or the script code, as `kind` says.
    pub fn code(&self, kind: DefinitionKind) -> &str {
        match kind {
            DefinitionKind::Language => &self.language,
            DefinitionKind::Script => &self.script,
        }
    }
}

impl fmt::Display for LangScript {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.language, self.script)
    }
}

/// What a definition file declares: the language codes or the script codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionKind {
    Language,
    Script,
}

impl DefinitionKind {
    pub const ALL: [DefinitionKind; 2] = [DefinitionKind::Language, DefinitionKind::Script];

    /// The kind a top-level `type:` value of a definition file stands for.
    pub fn from_type(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.to_string() == value)
    }
}

impl fmt::Display for DefinitionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DefinitionKind::Language => "language",
            DefinitionKind::Script => "script",
        })
    }
}

/// Where a definition was written: file and 1-based line of its list item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub path: PathBuf,
    pub line: u32,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.path.display(), self.line)
    }
}

/// One `{code, name, description?}` item of a definition file. Languages and scripts have the
/// same shape; `DefinitionKind` says which one a value is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub origin: Origin,
}

pub type Language = Definition;
pub type Script = Definition;

/// 1-based file lines of the `language:` and `script:` fields of one header block (`data` or
/// `translation`). A field that is not on a line of its own (flow style) gets the line of the block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LangScriptLines {
    pub language: Option<u32>,
    pub script: Option<u32>,
}

impl LangScriptLines {
    pub fn line(&self, kind: DefinitionKind) -> Option<u32> {
        match kind {
            DefinitionKind::Language => self.language,
            DefinitionKind::Script => self.script,
        }
    }
}

/// Where the codes of a header were written, for diagnostics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeaderLines {
    pub data: LangScriptLines,
    pub translation: LangScriptLines,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Header {
    pub document: String,
    #[serde(rename = "type")]
    pub doc_type: DocType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub data: LangScript,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<LangScript>,
}

/// One vocabulary line: `phrase {grammar} [transcription] = tr1; tr2 (notes)`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct VocabularyEntry {
    pub phrase: String,
    pub grammar: Option<String>,
    pub transcription: Option<String>,
    /// The text after `=` without its notes, split on `;`.
    pub translations: Vec<String>,
    /// The pieces, split on `;`, of a trailing `(...)` after the translations.
    pub notes: Vec<String>,
    /// 1-based line number in the file; `None` for an entry that was not read from a file.
    #[serde(default)]
    pub line: Option<u32>,
}

/// One model line: `phrase [transcription] = tr1; tr2 (notes)`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ModelEntry {
    pub phrase: String,
    pub transcription: Option<String>,
    pub translations: Vec<String>,
    pub notes: Vec<String>,
    /// 1-based line number in the file; `None` for an entry that was not read from a file.
    pub line: Option<u32>,
}

/// The lines under one `=== id ===` fence.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Section<T> {
    pub id: String,
    /// 1-based line number of the fence; `None` for a section that was not read from a file.
    #[serde(default)]
    pub line: Option<u32>,
    pub items: Vec<T>,
}

/// A value and the 1-based line number in the file where it was found.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Located<T> {
    pub value: T,
    #[serde(default)]
    pub line: Option<u32>,
}

/// The body of a text section: an optional `# title` line, then plain lines. Lines are stored
/// without indentation and trailing whitespace; blank lines are not stored.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Text {
    pub title: Option<Located<String>>,
    pub lines: Vec<Located<String>>,
}

/// A `text` section: one `Text` under an `=== id ===` fence.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct TextSection {
    pub id: String,
    /// 1-based line number of the fence.
    #[serde(default)]
    pub line: Option<u32>,
    pub text: Text,
}

/// What one speaker says: paragraphs of lines (a blank line separates paragraphs).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Turn {
    /// `None` for an anonymous turn (the header line `--:`).
    pub speaker: Option<String>,
    pub paragraphs: Vec<Vec<Located<String>>>,
    /// 1-based line number of the turn's header line.
    #[serde(default)]
    pub line: Option<u32>,
}

/// An element of a dialog: a speaker's turn, or a line outside any turn (narration).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DialogItem {
    Turn(Turn),
    Narration(Located<String>),
}

/// The body of a dialog section: an optional `# title` line, then items in document order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Dialog {
    pub title: Option<Located<String>>,
    pub items: Vec<DialogItem>,
}

/// A `dialog` section: one `Dialog` under an `=== id ===` fence.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct DialogSection {
    pub id: String,
    /// 1-based line number of the fence.
    #[serde(default)]
    pub line: Option<u32>,
    pub dialog: Dialog,
}

/// The lemma line of an inflection entry: `phrase {class and fixed values} [transcription] = translation (notes)`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Lemma {
    pub phrase: String,
    /// The text between `{` and `}`: the class tag and optional values.
    pub tag: Option<String>,
    pub transcription: Option<String>,
    pub translations: Vec<String>,
    pub notes: Vec<String>,
    /// 1-based line number in the file.
    #[serde(default)]
    pub line: Option<u32>,
}

/// A `##` line: the value tags that stay active until the next `##` or `===` (empty when bare).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct TagBlock {
    pub tags: String,
    #[serde(default)]
    pub line: Option<u32>,
}

/// A form line: `form {line tags} [transcription] (notes)`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Form {
    pub text: String,
    /// The text between `{` and `}` of this line only.
    pub tag: Option<String>,
    /// The tags of the `##` line in force; empty before the first block or after a bare `##`.
    pub block_tags: String,
    pub transcription: Option<String>,
    pub notes: Vec<String>,
    /// 1-based line number in the file.
    #[serde(default)]
    pub line: Option<u32>,
}

/// One word or phrase of an inflection table: the lemma line, the `##` blocks and the forms.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct InflectionEntry {
    pub id: String,
    /// 1-based line number of the fence.
    #[serde(default)]
    pub line: Option<u32>,
    /// `None` when the entry has no content line (reported by `ff check`).
    pub lemma: Option<Lemma>,
    pub blocks: Vec<TagBlock>,
    pub forms: Vec<Form>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Vocabulary(Vec<Section<VocabularyEntry>>),
    Model(Vec<Section<ModelEntry>>),
    Text(Vec<TextSection>),
    Dialog(Vec<DialogSection>),
    Inflection(Vec<InflectionEntry>),
}

impl Body {
    /// The document type whose body this is.
    pub fn doc_type(&self) -> DocType {
        match self {
            Body::Vocabulary(_) => DocType::Vocabulary,
            Body::Model(_) => DocType::Model,
            Body::Text(_) => DocType::Text,
            Body::Dialog(_) => DocType::Dialog,
            Body::Inflection(_) => DocType::Inflection,
        }
    }

    /// The sections as a JSON array (the entries of an inflection document); line numbers are under
    /// the key `line`. Python and other callers exchange documents in this form.
    pub fn sections_to_json(&self) -> serde_json::Value {
        let value = match self {
            Body::Vocabulary(sections) => serde_json::to_value(sections),
            Body::Model(sections) => serde_json::to_value(sections),
            Body::Text(sections) => serde_json::to_value(sections),
            Body::Dialog(sections) => serde_json::to_value(sections),
            Body::Inflection(entries) => serde_json::to_value(entries),
        };
        // These types only hold strings, numbers and lists, which always serialize.
        value.unwrap_or(serde_json::Value::Null)
    }

    /// The body of a `doc_type` document from the JSON array that `sections_to_json` produces
    /// (`line` may be left out).
    pub fn sections_from_json(
        doc_type: DocType,
        sections: serde_json::Value,
    ) -> Result<Body, serde_json::Error> {
        Ok(match doc_type {
            DocType::Vocabulary => Body::Vocabulary(serde_json::from_value(sections)?),
            DocType::Model => Body::Model(serde_json::from_value(sections)?),
            DocType::Text => Body::Text(serde_json::from_value(sections)?),
            DocType::Dialog => Body::Dialog(serde_json::from_value(sections)?),
            DocType::Inflection => Body::Inflection(serde_json::from_value(sections)?),
        })
    }

    pub fn section_count(&self) -> usize {
        match self {
            Body::Vocabulary(sections) => sections.len(),
            Body::Model(sections) => sections.len(),
            Body::Text(sections) => sections.len(),
            Body::Dialog(sections) => sections.len(),
            Body::Inflection(entries) => entries.len(),
        }
    }

    /// Vocabulary and model entries; text and dialog documents have none.
    pub fn entry_count(&self) -> usize {
        match self {
            Body::Vocabulary(sections) => sections.iter().map(|s| s.items.len()).sum(),
            Body::Model(sections) => sections.iter().map(|s| s.items.len()).sum(),
            Body::Text(_) | Body::Dialog(_) | Body::Inflection(_) => 0,
        }
    }

    /// The ITEMS column of `ff list documents`: entries for vocabulary and model, body lines for
    /// text (titles are not counted), turns plus narration lines for dialog, forms for inflection
    /// (lemma lines are not counted).
    pub fn item_count(&self) -> usize {
        match self {
            Body::Vocabulary(sections) => sections.iter().map(|s| s.items.len()).sum(),
            Body::Model(sections) => sections.iter().map(|s| s.items.len()).sum(),
            Body::Text(sections) => sections.iter().map(|s| s.text.lines.len()).sum(),
            Body::Dialog(sections) => sections.iter().map(|s| s.dialog.items.len()).sum(),
            Body::Inflection(entries) => entries.iter().map(|entry| entry.forms.len()).sum(),
        }
    }
}
