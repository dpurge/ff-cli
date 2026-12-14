use std::fmt;

use clap::Args;

use crate::catalog::{Catalog, Document};
use crate::model::{DocType, Header, Section};

/// Selects documents by header fields; every given option must match.
#[derive(Debug, Default, Clone, Args)]
pub struct Selection {
    /// Document id (same as --document)
    #[arg(value_name = "DOCUMENT", conflicts_with = "document")]
    pub id: Option<String>,
    /// Document id (same as the positional DOCUMENT)
    #[arg(short = 'd', long)]
    pub document: Option<String>,
    /// Language code of the data
    #[arg(short = 'l', long)]
    pub language: Option<String>,
    /// Language code of the translation (documents without a translation never match)
    #[arg(short = 't', long)]
    pub translation: Option<String>,
    /// Script code of the data
    #[arg(long)]
    pub script: Option<String>,
}

impl Selection {
    pub fn matches(&self, header: &Header) -> bool {
        is_unset_or_equal(self.document_id(), &header.document)
            && is_unset_or_equal(self.language.as_deref(), &header.data.language)
            && is_unset_or_equal(self.script.as_deref(), &header.data.script)
            && self.matches_translation(header)
    }

    /// The document id from the positional DOCUMENT or from `-d/--document`.
    pub fn document_id(&self) -> Option<&str> {
        self.id.as_deref().or(self.document.as_deref())
    }

    /// True when no option and no id narrows the choice.
    pub fn is_empty(&self) -> bool {
        self.document_id().is_none()
            && self.language.is_none()
            && self.translation.is_none()
            && self.script.is_none()
    }

    /// The selection in words for messages, e.g. `'chayat-2007' with --language heb`.
    pub fn describe(&self) -> String {
        let filters: Vec<String> = [
            ("--language", &self.language),
            ("--translation", &self.translation),
            ("--script", &self.script),
        ]
        .into_iter()
        .filter_map(|(option, value)| Some(format!("{option} {}", value.as_ref()?)))
        .collect();
        let filters = filters.join(" ");
        match self.document_id() {
            Some(id) if filters.is_empty() => format!("'{id}'"),
            Some(id) => format!("'{id}' with {filters}"),
            None => filters,
        }
    }

    fn matches_translation(&self, header: &Header) -> bool {
        match (&self.translation, &header.translation) {
            (None, _) => true,
            (Some(wanted), Some(translation)) => *wanted == translation.language,
            (Some(_), None) => false,
        }
    }
}

/// Selects sections of a document by id; no id means every section.
#[derive(Debug, Default, Clone, Args)]
pub struct SectionArgs {
    /// Section id (repeatable, or comma-separated); sections keep file order and an id matches
    /// every section that has it
    #[arg(
        short = 's',
        long = "section",
        value_name = "ID",
        value_delimiter = ','
    )]
    pub ids: Vec<String>,
}

impl SectionArgs {
    /// The sections whose id was asked for (all of them when no id was), in file order.
    pub fn select_sections<'a, T>(&self, sections: &'a [Section<T>]) -> Vec<&'a Section<T>> {
        sections
            .iter()
            .filter(|section| self.ids.is_empty() || self.ids.contains(&section.id))
            .collect()
    }

    /// True when no id was asked for or `id` is one of them.
    pub fn selects(&self, id: &str) -> bool {
        self.ids.is_empty() || self.ids.iter().any(|wanted| wanted == id)
    }

    /// The first asked-for id (in option order) that is not among `available`.
    pub fn first_unknown(&self, available: &[String]) -> Option<&str> {
        self.ids
            .iter()
            .find(|id| !available.contains(id))
            .map(String::as_str)
    }
}

/// The distinct section ids in file order.
pub fn section_ids<T>(sections: &[Section<T>]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for section in sections {
        if !ids.contains(&section.id) {
            ids.push(section.id.clone());
        }
    }
    ids
}

/// The distinct ids of inflection entries in file order.
pub fn entry_ids(entries: &[crate::model::InflectionEntry]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for entry in entries {
        if !ids.contains(&entry.id) {
            ids.push(entry.id.clone());
        }
    }
    ids
}

/// Why a selection named no document.
#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    NoMatch { described: String },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::NoMatch { described } => write!(
                f,
                "no document matches {described}; run `ff list documents` to see what is available"
            ),
        }
    }
}

/// The documents of one type that match a selection, ordered by path.
#[derive(Debug)]
pub struct TypedMatches<'a> {
    pub first: &'a Document,
    /// How many further documents matched; they differ in script, translation or directory.
    pub others: usize,
}

/// Every document of `doc_type` that the selection matches, ordered by path. Zero matches is an
/// error.
pub fn resolve_all<'a>(
    catalog: &'a Catalog,
    doc_type: DocType,
    selection: &Selection,
) -> Result<Vec<&'a Document>, ResolveError> {
    let mut matching: Vec<&Document> = catalog
        .documents
        .iter()
        .filter(|document| document.header.doc_type == doc_type)
        .filter(|document| selection.matches(&document.header))
        .collect();
    matching.sort_by(|a, b| a.path.cmp(&b.path));
    if matching.is_empty() {
        return Err(ResolveError::NoMatch {
            described: selection.describe(),
        });
    }
    Ok(matching)
}

/// The first document (by path) of `doc_type` that the selection matches, and how many others
/// matched too. Zero matches is an error.
pub fn resolve_first<'a>(
    catalog: &'a Catalog,
    doc_type: DocType,
    selection: &Selection,
) -> Result<TypedMatches<'a>, ResolveError> {
    let matching = resolve_all(catalog, doc_type, selection)?;
    Ok(TypedMatches {
        first: matching[0],
        others: matching.len() - 1,
    })
}

fn is_unset_or_equal(wanted: Option<&str>, actual: &str) -> bool {
    wanted.is_none_or(|wanted| wanted == actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Body, HeaderLines, LangScript};
    use std::path::PathBuf;

    fn lang_script(language: &str, script: &str) -> LangScript {
        LangScript {
            language: language.into(),
            script: script.into(),
        }
    }

    fn header(translation: Option<LangScript>) -> Header {
        Header {
            document: "demo".into(),
            doc_type: DocType::Vocabulary,
            description: None,
            data: lang_script("heb", "hebr"),
            translation,
        }
    }

    fn selection(
        language: Option<&str>,
        script: Option<&str>,
        translation: Option<&str>,
        document: Option<&str>,
    ) -> Selection {
        let own = |value: Option<&str>| value.map(String::from);
        Selection {
            document: own(document),
            language: own(language),
            translation: own(translation),
            script: own(script),
            ..Selection::default()
        }
    }

    fn with_id(id: &str) -> Selection {
        Selection {
            id: Some(id.into()),
            ..Selection::default()
        }
    }

    #[test]
    fn empty_selection_matches_everything() {
        assert!(Selection::default().matches(&header(None)));
    }

    #[test]
    fn each_option_compares_its_own_field() {
        let with_translation = header(Some(lang_script("eng", "latn")));
        let cases = [
            (selection(Some("heb"), None, None, None), true),
            (selection(Some("eng"), None, None, None), false),
            (selection(None, Some("hebr"), None, None), true),
            (selection(None, Some("latn"), None, None), false),
            (selection(None, None, Some("eng"), None), true),
            (selection(None, None, Some("heb"), None), false),
            (selection(None, None, None, Some("demo")), true),
            (selection(None, None, None, Some("dem")), false),
            (with_id("demo"), true),
            (with_id("dem"), false),
        ];
        for (selection, expected) in cases {
            assert_eq!(
                selection.matches(&with_translation),
                expected,
                "{selection:?}"
            );
        }
    }

    #[test]
    fn options_combine_with_and() {
        let with_translation = header(Some(lang_script("eng", "latn")));
        assert!(
            selection(Some("heb"), Some("hebr"), Some("eng"), Some("demo"))
                .matches(&with_translation)
        );
        assert!(
            !selection(Some("heb"), Some("hebr"), Some("pol"), Some("demo"))
                .matches(&with_translation)
        );
        let positional_with_language = Selection {
            language: Some("eng".into()),
            ..with_id("demo")
        };
        assert!(!positional_with_language.matches(&with_translation));
    }

    #[test]
    fn translation_filter_never_matches_a_document_without_translation() {
        assert!(!selection(None, None, Some("eng"), None).matches(&header(None)));
    }

    #[test]
    fn document_id_comes_from_the_positional_or_from_the_option() {
        assert_eq!(with_id("a").document_id(), Some("a"));
        assert_eq!(
            selection(None, None, None, Some("b")).document_id(),
            Some("b")
        );
        assert_eq!(Selection::default().document_id(), None);
    }

    #[test]
    fn is_empty_only_without_any_option_or_id() {
        assert!(Selection::default().is_empty());
        assert!(!with_id("a").is_empty());
        assert!(!selection(None, None, None, Some("a")).is_empty());
        assert!(!selection(Some("heb"), None, None, None).is_empty());
        assert!(!selection(None, Some("hebr"), None, None).is_empty());
        assert!(!selection(None, None, Some("eng"), None).is_empty());
    }

    #[test]
    fn describe_names_the_id_first_and_then_each_set_filter() {
        let all = Selection {
            script: Some("hebr".into()),
            ..selection(Some("heb"), None, Some("pol"), Some("chayat-2007"))
        };
        assert_eq!(
            all.describe(),
            "'chayat-2007' with --language heb --translation pol --script hebr"
        );
        assert_eq!(with_id("demo").describe(), "'demo'");
        assert_eq!(
            selection(None, None, Some("eng"), Some("demo")).describe(),
            "'demo' with --translation eng"
        );
        assert_eq!(
            selection(Some("heb"), None, Some("pol"), None).describe(),
            "--language heb --translation pol"
        );
        assert_eq!(Selection::default().describe(), "");
    }

    fn document(
        path: &str,
        doc_type: DocType,
        data: (&str, &str),
        translation: Option<(&str, &str)>,
    ) -> Document {
        Document {
            path: path.into(),
            header: Header {
                document: "demo".into(),
                doc_type,
                description: None,
                data: lang_script(data.0, data.1),
                translation: translation.map(|(language, script)| lang_script(language, script)),
            },
            header_lines: HeaderLines::default(),
            body: Body::Vocabulary(Vec::new()),
        }
    }

    fn catalog(documents: Vec<Document>) -> Catalog {
        Catalog {
            file_count: documents.len(),
            documents,
            languages: Vec::new(),
            scripts: Vec::new(),
            grammars: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    #[test]
    fn the_first_match_by_path_wins_and_the_others_are_counted() {
        let catalog = catalog(vec![
            document("c.ff", DocType::Vocabulary, ("cmn", "hans"), None),
            document("a.ff", DocType::Vocabulary, ("cmn", "hans"), None),
            document("b.ff", DocType::Vocabulary, ("cmn", "hans"), None),
        ]);
        let found = resolve_first(&catalog, DocType::Vocabulary, &with_id("demo")).unwrap();
        assert_eq!(found.first.path, PathBuf::from("a.ff"));
        assert_eq!(found.others, 2);
    }

    #[test]
    fn only_documents_of_the_type_count() {
        let catalog = catalog(vec![
            document("a.ff", DocType::Dialog, ("ind", "latn"), None),
            document("b.ff", DocType::Text, ("ind", "latn"), None),
            document("c.ff", DocType::Vocabulary, ("ind", "latn"), None),
        ]);
        let found = resolve_first(&catalog, DocType::Vocabulary, &with_id("demo")).unwrap();
        assert_eq!(found.first.path, PathBuf::from("c.ff"));
        assert_eq!(found.others, 0);
    }

    #[test]
    fn filters_narrow_the_matches() {
        let catalog = catalog(vec![
            document(
                "a.ff",
                DocType::Model,
                ("heb", "hebr"),
                Some(("eng", "latn")),
            ),
            document(
                "b.ff",
                DocType::Model,
                ("heb", "hebr"),
                Some(("pol", "latn")),
            ),
        ]);
        let selection = Selection {
            translation: Some("pol".into()),
            ..with_id("demo")
        };
        let found = resolve_first(&catalog, DocType::Model, &selection).unwrap();
        assert_eq!(found.first.path, PathBuf::from("b.ff"));
        assert_eq!(found.others, 0);
    }

    #[test]
    fn no_match_describes_the_selection() {
        let catalog = catalog(vec![document(
            "a.ff",
            DocType::Vocabulary,
            ("heb", "hebr"),
            None,
        )]);
        let selection = Selection {
            language: Some("pol".into()),
            ..with_id("demo")
        };
        let error = resolve_first(&catalog, DocType::Vocabulary, &selection).unwrap_err();
        assert_eq!(
            error.to_string(),
            "no document matches 'demo' with --language pol; run `ff list documents` to see what is available"
        );
        let wrong_type = resolve_first(&catalog, DocType::Text, &with_id("demo")).unwrap_err();
        assert_eq!(
            wrong_type.to_string(),
            "no document matches 'demo'; run `ff list documents` to see what is available"
        );
    }
}
