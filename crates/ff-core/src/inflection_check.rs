//! `ff check` of the tags of inflection tables: the full tag of a form (lemma tag, active `##`
//! block, line tag) must be a valid tag of the grammar of the document's language. Each problem is
//! reported once, at the line that introduces it: lemma tag at the lemma line, lemma plus block at
//! the `##` line, the whole tag at the form line. A language without a grammar is not checked.

use crate::catalog::Catalog;
use crate::diag::Diagnostic;
use crate::grammar::{GrammarDefinition, assemble_tag};
use crate::model::{Body, Form, InflectionEntry};
use std::path::Path;

pub fn inflection_diagnostics(catalog: &Catalog) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for document in &catalog.documents {
        let Body::Inflection(entries) = &document.body else {
            continue;
        };
        let language = &document.header.data.language;
        let Some(grammar) = catalog.grammar(language) else {
            continue;
        };
        let checker = EntryChecker {
            path: &document.path,
            grammar,
        };
        for entry in entries {
            diagnostics.extend(checker.check(entry));
        }
    }
    diagnostics
}

struct EntryChecker<'a> {
    path: &'a Path,
    grammar: &'a GrammarDefinition,
}

/// The lemma tag of the entry being checked, as written, and what the checks need to word a message.
struct EntryContext<'a> {
    id: &'a str,
    lemma_tag: &'a str,
}

impl EntryChecker<'_> {
    fn check(&self, entry: &InflectionEntry) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let lemma = entry.lemma.as_ref();
        let context = EntryContext {
            id: &entry.id,
            lemma_tag: lemma
                .and_then(|lemma| lemma.tag.as_deref())
                .unwrap_or_default(),
        };
        let lemma_problem =
            lemma.and_then(|lemma| self.lemma_problem(&context, &lemma.phrase, lemma.line));
        let lemma_ok = lemma_problem.is_none();
        diagnostics.extend(lemma_problem);
        for block in entry
            .blocks
            .iter()
            .filter(|block| lemma_ok && !block.tags.is_empty())
        {
            diagnostics.extend(self.block_problem(&context, &block.tags, block.line));
        }
        for form in &entry.forms {
            let line_tag = form.tag.as_deref().unwrap_or_default();
            let block_ok = lemma_ok
                && self
                    .block_problem(&context, &form.block_tags, None)
                    .is_none();
            if line_tag.is_empty() || !block_ok {
                continue;
            }
            diagnostics.extend(self.form_problem(&context, form, line_tag));
        }
        diagnostics
    }

    fn lemma_problem(
        &self,
        context: &EntryContext,
        phrase: &str,
        line: Option<u32>,
    ) -> Option<Diagnostic> {
        let tag = context.lemma_tag;
        let detail = self.detail_of(tag)?;
        let place = format!("entry \"{}\", lemma \"{phrase}\"", context.id);
        Some(self.error(
            detail.0,
            line,
            format!("{place}: tag {{{tag}}} is not valid: {}", detail.1),
        ))
    }

    /// A class tag in the `##` line, else the first problem of lemma plus block.
    fn block_problem(
        &self,
        context: &EntryContext,
        block: &str,
        line: Option<u32>,
    ) -> Option<Diagnostic> {
        let place = format!("entry \"{}\", line \"## {block}\"", context.id);
        if let Some(token) = self.grammar.class_token(block) {
            return Some(self.class_token_error(&place, token, "a ## line", context, line));
        }
        let combined = assemble_tag(context.lemma_tag, block, "");
        let (code, detail) = self.detail_of(&combined)?;
        let detail = with_lemma_hint(context, code, detail);
        let parts = join_parts(context.lemma_tag, block, "");
        Some(self.error(
            code,
            line,
            format!("{place}: the tag {{{combined}}} ({parts}) is not valid: {detail}"),
        ))
    }

    /// A class tag in the form line, else the first problem of lemma plus block plus line.
    fn form_problem(
        &self,
        context: &EntryContext,
        form: &Form,
        line_tag: &str,
    ) -> Option<Diagnostic> {
        let place = format!("entry \"{}\", form \"{}\"", context.id, form.text);
        if let Some(token) = self.grammar.class_token(line_tag) {
            return Some(self.class_token_error(&place, token, "a form line", context, form.line));
        }
        let combined = assemble_tag(context.lemma_tag, &form.block_tags, line_tag);
        let (code, detail) = self.detail_of(&combined)?;
        let detail = with_lemma_hint(context, code, detail);
        let parts = join_parts(context.lemma_tag, &form.block_tags, line_tag);
        Some(self.error(
            code,
            form.line,
            format!("{place}: the tag {{{combined}}} ({parts}) is not valid: {detail}"),
        ))
    }

    fn class_token_error(
        &self,
        place: &str,
        token: &str,
        where_written: &str,
        context: &EntryContext,
        line: Option<u32>,
    ) -> Diagnostic {
        self.error(
            "inflection-class-token",
            line,
            format!(
                "{place}: class tag \"{token}\" is written in {where_written}; only the lemma line carries the class (this entry's lemma tag is {{{}}})",
                context.lemma_tag
            ),
        )
    }

    /// The code and the plain explanation of why `tag` is not valid; `None` when it is valid or empty.
    fn detail_of(&self, tag: &str) -> Option<(&'static str, String)> {
        if tag.is_empty() {
            return None;
        }
        let error = self.grammar.resolve_tag(tag).err()?;
        Some((error.kind.code(), error.detail))
    }

    fn error(&self, code: &'static str, line: Option<u32>, message: String) -> Diagnostic {
        Diagnostic::error(self.path, line, code, message)
    }
}

/// An unknown class in a tag whose lemma line has no tag is most likely a missing lemma tag.
fn with_lemma_hint(context: &EntryContext, code: &str, detail: String) -> String {
    if context.lemma_tag.is_empty() && code == "tag-unknown-class" {
        format!(
            "{detail}; the lemma line has no {{class}} tag, so the first tag here is read as the class"
        )
    } else {
        detail
    }
}

/// The parts of a combined tag as the file writes them: `lemma {V} + block "## ind" + line {1 sg}`.
fn join_parts(lemma: &str, block: &str, line: &str) -> String {
    let mut parts = Vec::new();
    if !lemma.is_empty() {
        parts.push(format!("lemma {{{lemma}}}"));
    }
    if !block.is_empty() {
        parts.push(format!("block \"## {block}\""));
    }
    if !line.is_empty() {
        parts.push(format!("line {{{line}}}"));
    }
    parts.join(" + ")
}
