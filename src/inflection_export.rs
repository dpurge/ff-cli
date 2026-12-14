//! The yaml and json export of an inflection document: every entry with its lemma line and every
//! form with its full tag and the values that tag stands for. Struct fields are written in
//! declaration order, so the output is the same on every run.

use std::io;

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use crate::RunError;
use crate::cli::ExportFormat;
use crate::grammar::{GrammarDefinition, TagMarker, assemble_tag};
use crate::model::{Form, InflectionEntry, Lemma};

/// The marker written for a category whose value is unknown (`g?` in the tag).
const UNKNOWN_VALUE: &str = "?";

#[derive(Serialize)]
struct ExportDocument<'a> {
    document: &'a str,
    language: &'a str,
    script: &'a str,
    entries: Vec<ExportEntry<'a>>,
}

#[derive(Serialize)]
struct ExportEntry<'a> {
    id: &'a str,
    lemma: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    class: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transcription: Option<&'a str>,
    translation: &'a [String],
    notes: &'a [String],
    forms: Vec<ExportForm<'a>>,
}

#[derive(Serialize)]
struct ExportForm<'a> {
    form: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<Values>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transcription: Option<&'a str>,
    notes: &'a [String],
}

/// Category tag to value tag, in the order of the class's categories.
struct Values(Vec<(String, String)>);

impl Serialize for Values {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (category, value) in &self.0 {
            map.serialize_entry(category, value)?;
        }
        map.end()
    }
}

/// The document as yaml or json text ending in one line feed. `entries` are the selected entries
/// in file order; `grammar` is the grammar of the document's language, if there is one.
pub fn render(
    header: ExportHeader,
    entries: &[&InflectionEntry],
    grammar: Option<&GrammarDefinition>,
    format: ExportFormat,
) -> Result<Vec<u8>, RunError> {
    let document = ExportDocument {
        document: header.document,
        language: header.language,
        script: header.script,
        entries: entries
            .iter()
            .map(|entry| export_entry(entry, grammar))
            .collect(),
    };
    let text = match format {
        ExportFormat::Json => serde_json::to_string_pretty(&document)
            .map(|json| json + "\n")
            .map_err(io::Error::other),
        ExportFormat::Yaml => serde_norway::to_string(&document).map_err(io::Error::other),
    };
    Ok(text?.into_bytes())
}

/// The header fields that the export repeats at the top.
pub struct ExportHeader<'a> {
    pub document: &'a str,
    pub language: &'a str,
    pub script: &'a str,
}

fn export_entry<'a>(
    entry: &'a InflectionEntry,
    grammar: Option<&GrammarDefinition>,
) -> ExportEntry<'a> {
    let lemma = entry.lemma.as_ref();
    let lemma_tag = lemma.and_then(|lemma| lemma.tag.as_deref());
    ExportEntry {
        id: &entry.id,
        lemma: lemma.map_or("", |lemma| lemma.phrase.as_str()),
        class: lemma_tag.and_then(|tag| tag.split_whitespace().next()),
        tag: lemma_tag,
        transcription: lemma.and_then(|lemma| lemma.transcription.as_deref()),
        translation: lemma.map_or(&[], |lemma: &Lemma| lemma.translations.as_slice()),
        notes: lemma.map_or(&[], |lemma: &Lemma| lemma.notes.as_slice()),
        forms: entry
            .forms
            .iter()
            .map(|form| export_form(form, lemma_tag, grammar))
            .collect(),
    }
}

fn export_form<'a>(
    form: &'a Form,
    lemma_tag: Option<&str>,
    grammar: Option<&GrammarDefinition>,
) -> ExportForm<'a> {
    let full_tag = assemble_tag(
        lemma_tag.unwrap_or_default(),
        &form.block_tags,
        form.tag.as_deref().unwrap_or_default(),
    );
    ExportForm {
        form: &form.text,
        values: values_of(&full_tag, lemma_tag, grammar),
        tag: Some(full_tag).filter(|tag| !tag.is_empty()),
        transcription: form.transcription.as_deref(),
        notes: &form.notes,
    }
}

/// The values of a full tag; nothing when the entry has no class, the language has no grammar, or
/// the tag is not valid.
fn values_of(
    full_tag: &str,
    lemma_tag: Option<&str>,
    grammar: Option<&GrammarDefinition>,
) -> Option<Values> {
    lemma_tag?;
    let resolved = grammar?.resolve_tag(full_tag).ok()?;
    Some(Values(
        resolved
            .categories
            .into_iter()
            .map(|(category, marker)| match marker {
                TagMarker::Value(value) => (category.to_string(), value.to_string()),
                TagMarker::Unknown => (category.to_string(), UNKNOWN_VALUE.to_string()),
            })
            .collect(),
    ))
}
