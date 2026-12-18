use std::io;
use std::path::PathBuf;

use crate::diag::Diagnostic;
use crate::discover::find_data_files;
use crate::grammar::GrammarDefinition;
use crate::model::{Body, DefinitionKind, Header, HeaderLines, Language, Script};
use crate::parse::header::Parsed;
use crate::parse::load_file;

/// A parsed data file.
#[derive(Debug, PartialEq, Eq)]
pub struct Document {
    pub path: PathBuf,
    pub header: Header,
    pub header_lines: HeaderLines,
    pub body: Body,
}

/// Every parsable document and language or script definition found under the data directories,
/// in path order, and what was wrong with the files that were read.
#[derive(Debug)]
pub struct Catalog {
    /// Every `.ff` file found, including the ones that could not be parsed.
    pub file_count: usize,
    pub documents: Vec<Document>,
    pub languages: Vec<Language>,
    pub scripts: Vec<Script>,
    /// The grammar files in path order; two files for one language are both kept (`ff check` reports it).
    pub grammars: Vec<GrammarDefinition>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Catalog {
    pub fn load(dirs: &[PathBuf]) -> io::Result<Self> {
        let files = find_data_files(dirs)?;
        let mut catalog = Catalog {
            file_count: files.len(),
            documents: Vec::new(),
            languages: Vec::new(),
            scripts: Vec::new(),
            grammars: Vec::new(),
            diagnostics: Vec::new(),
        };
        for path in files {
            let (parsed, file_diagnostics) = load_file(&path);
            catalog.diagnostics.extend(file_diagnostics);
            match parsed {
                Some(Parsed::Document(parsed)) => catalog.documents.push(Document {
                    path,
                    header: parsed.header,
                    header_lines: parsed.header_lines,
                    body: parsed.body,
                }),
                Some(Parsed::Definitions(file)) => {
                    catalog.definitions_mut(file.kind).extend(file.items);
                }
                Some(Parsed::Grammar(grammar)) => catalog.grammars.push(grammar),
                None => {}
            }
        }
        Ok(catalog)
    }

    /// The declared languages or scripts, in file and item order.
    pub fn definitions(&self, kind: DefinitionKind) -> &[Language] {
        match kind {
            DefinitionKind::Language => &self.languages,
            DefinitionKind::Script => &self.scripts,
        }
    }

    /// The grammar of a language: the first file found for it.
    pub fn grammar(&self, language: &str) -> Option<&GrammarDefinition> {
        self.grammars
            .iter()
            .find(|grammar| grammar.language == language)
    }

    fn definitions_mut(&mut self, kind: DefinitionKind) -> &mut Vec<Language> {
        match kind {
            DefinitionKind::Language => &mut self.languages,
            DefinitionKind::Script => &mut self.scripts,
        }
    }
}
