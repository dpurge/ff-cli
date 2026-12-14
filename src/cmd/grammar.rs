//! `ff list grammar` (data only) and `ff describe grammar` (names, descriptions and tests as
//! markdown) for the grammar definition of one language.

use std::io::Write;

use super::list::{write_aligned, write_diagnostics_hint};
use crate::RunError;
use crate::catalog::Catalog;
use crate::grammar::{Category, CategoryValue, Class, ClassKind, GrammarDefinition};

const CLASS_COLUMNS: [&str; 4] = ["TAG", "NAME", "KIND", "CATEGORIES"];
const CATEGORY_COLUMNS: [&str; 3] = ["TAG", "NAME", "VALUES"];
const TAG_JOINER: &str = " ";

/// Prints the classes table, a blank line and the categories table, each in file order.
pub fn list_grammar(
    catalog: &Catalog,
    language: &str,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    let Some(grammar) = catalog.grammar(language) else {
        // A language without a grammar file is not a problem: there is simply nothing to list.
        write_diagnostics_hint(err, &catalog.diagnostics)?;
        return Ok(());
    };
    let mut class_rows = vec![CLASS_COLUMNS.map(String::from)];
    class_rows.extend(grammar.classes.iter().map(class_row));
    let mut category_rows = vec![CATEGORY_COLUMNS.map(String::from)];
    category_rows.extend(grammar.categories.iter().map(category_row));
    write_aligned(out, &class_rows)?;
    writeln!(out)?;
    write_aligned(out, &category_rows)?;
    write_diagnostics_hint(err, &catalog.diagnostics)?;
    Ok(())
}

/// Prints the items named by `tags` (all of them when `tags` is empty) as markdown: categories
/// with their values first, then classes, each in file order.
pub fn describe_grammar(
    catalog: &Catalog,
    language: &str,
    tags: &[String],
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), RunError> {
    // Without a grammar file there is nothing to describe, and every TAG is unknown.
    let grammar = catalog.grammar(language);
    let unknown_tag = tags
        .iter()
        .find(|tag| !grammar.is_some_and(|grammar| has_tag(grammar, tag)));
    if let Some(tag) = unknown_tag {
        return Err(RunError::UnknownGrammarTag {
            tag: tag.clone(),
            language: language.to_string(),
        });
    }
    let Some(grammar) = grammar else {
        write_diagnostics_hint(err, &catalog.diagnostics)?;
        return Ok(());
    };
    let wanted = |tag: &str| tags.is_empty() || tags.iter().any(|wanted| wanted == tag);
    let mut blocks = Vec::new();
    for category in &grammar.categories {
        let whole_category = wanted(&category.tag);
        if whole_category {
            blocks.push(category_block(category));
        }
        for value in &category.values {
            if whole_category || wanted(&value.tag) {
                blocks.push(value_block(value));
            }
        }
    }
    blocks.extend(
        grammar
            .classes
            .iter()
            .filter(|class| wanted(&class.tag))
            .map(class_block),
    );
    write!(out, "{}", blocks.join("\n"))?;
    write_diagnostics_hint(err, &catalog.diagnostics)?;
    Ok(())
}

fn has_tag(grammar: &GrammarDefinition, tag: &str) -> bool {
    grammar.classes.iter().any(|class| class.tag == tag)
        || grammar.categories.iter().any(|category| {
            category.tag == tag || category.values.iter().any(|value| value.tag == tag)
        })
}

fn class_row(class: &Class) -> [String; 4] {
    [
        class.tag.clone(),
        class.name.clone(),
        kind_name(class.kind).to_string(),
        class.categories.join(TAG_JOINER),
    ]
}

fn category_row(category: &Category) -> [String; 3] {
    let values: Vec<&str> = category
        .values
        .iter()
        .map(|value| value.tag.as_str())
        .collect();
    [
        category.tag.clone(),
        category.name.clone(),
        values.join(TAG_JOINER),
    ]
}

fn kind_name(kind: ClassKind) -> &'static str {
    match kind {
        ClassKind::Word => "word",
        ClassKind::Phrase => "phrase",
    }
}

fn category_block(category: &Category) -> String {
    let heading = format!("## Category {} — {}", category.tag, category.name);
    item_block(
        heading,
        None,
        category.description.as_deref(),
        &category.tests,
    )
}

fn value_block(value: &CategoryValue) -> String {
    let heading = format!("### Value {} — {}", value.tag, value.name);
    item_block(heading, None, value.description.as_deref(), &value.tests)
}

fn class_block(class: &Class) -> String {
    let heading = format!(
        "## Class {} — {} ({})",
        class.tag,
        class.name,
        kind_name(class.kind)
    );
    let categories = if class.categories.is_empty() {
        "none".to_string()
    } else {
        class.categories.join(TAG_JOINER)
    };
    let categories_line = format!("Categories: {categories}");
    item_block(
        heading,
        Some(categories_line),
        class.description.as_deref(),
        &class.tests,
    )
}

/// The lines of one item, ending with a newline: heading, an optional extra line, the description
/// and the tests (one bullet each, as written).
fn item_block(
    heading: String,
    extra_line: Option<String>,
    description: Option<&str>,
    tests: &[String],
) -> String {
    let mut lines = vec![heading];
    let has_extra_line = extra_line.is_some();
    lines.extend(extra_line);
    if let Some(description) = description {
        // A blank line keeps markdown from merging the description with the lines around it.
        if has_extra_line {
            lines.push(String::new());
        }
        lines.push(description.to_string());
        lines.push(String::new());
    }
    if tests.is_empty() {
        lines.push("Tests: none".to_string());
    } else {
        lines.push("Tests:".to_string());
        lines.extend(tests.iter().map(|test| format!("- {test}")));
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}
