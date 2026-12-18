//! The data of a grammar definition file: the word classes and grammatical categories of one
//! language. Items keep file order; `Class::categories` keeps the writing order of a tag.

use crate::model::Origin;

/// One `type: grammar` file. It may hold items that diagnostics reported (for example a tag that
/// is used twice), because a file with errors is not used for anything but reporting them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarDefinition {
    pub language: String,
    pub categories: Vec<Category>,
    pub classes: Vec<Class>,
    /// The file and the line of its `language:` key.
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub tag: String,
    pub name: String,
    pub tests: Vec<String>,
    pub description: Option<String>,
    pub values: Vec<CategoryValue>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryValue {
    pub tag: String,
    pub name: String,
    pub tests: Vec<String>,
    pub description: Option<String>,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    Word,
    Phrase,
}

impl ClassKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "word" => Some(ClassKind::Word),
            "phrase" => Some(ClassKind::Phrase),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub tag: String,
    pub name: String,
    pub kind: ClassKind,
    pub tests: Vec<String>,
    pub description: Option<String>,
    /// Category tags in writing order.
    pub categories: Vec<String>,
    pub line: u32,
}

/// What a tag says about one category: a value, or `<category>?` for "present, value unknown".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagMarker<'a> {
    Value(&'a str),
    Unknown,
}

/// A tag read against a grammar: its class and the categories it names, in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTag<'a> {
    pub class: &'a Class,
    pub categories: Vec<(&'a str, TagMarker<'a>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagErrorKind {
    UnknownClass,
    UnknownValue,
    CategoryNotApplicable,
    CategoryOrder,
    CategoryRepeated,
}

impl TagErrorKind {
    /// The diagnostic code of this kind.
    pub fn code(self) -> &'static str {
        match self {
            TagErrorKind::UnknownClass => "tag-unknown-class",
            TagErrorKind::UnknownValue => "tag-unknown-value",
            TagErrorKind::CategoryNotApplicable => "tag-category-not-applicable",
            TagErrorKind::CategoryOrder => "tag-category-order",
            TagErrorKind::CategoryRepeated => "tag-category-repeated",
        }
    }
}

/// The first problem of a tag: its kind, and a sentence that names the token and what is allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagError {
    pub kind: TagErrorKind,
    pub detail: String,
}

/// The full tag of an inflection form: the tag tokens of the lemma line, the active `##` block and
/// the form line, in that order, as one tag text.
pub fn assemble_tag(lemma: &str, block: &str, line: &str) -> String {
    [lemma, block, line]
        .iter()
        .flat_map(|part| part.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

impl GrammarDefinition {
    /// The first token of `text` that is a class tag, if any.
    pub fn class_token<'a>(&self, text: &'a str) -> Option<&'a str> {
        text.split_whitespace()
            .find(|token| self.class(token).is_some())
    }

    /// Reads the text between `{` and `}` of a vocabulary line: a class tag, then at most one
    /// value (or `<category>?`) per category, in the order of the class's `categories`.
    pub fn resolve_tag<'a>(&'a self, text: &'a str) -> Result<ResolvedTag<'a>, TagError> {
        let mut tokens = text.split_whitespace();
        let class_token = tokens.next().unwrap_or_default();
        let class = self
            .class(class_token)
            .ok_or_else(|| self.unknown_class(class_token))?;
        let mut categories: Vec<(&str, TagMarker)> = Vec::new();
        for token in tokens {
            let (category, marker) = self.read_marker(token, class)?;
            self.place(class, &categories, category, token)?;
            categories.push((&category.tag, marker));
        }
        Ok(ResolvedTag { class, categories })
    }

    fn class(&self, tag: &str) -> Option<&Class> {
        self.classes.iter().find(|class| class.tag == tag)
    }

    fn category(&self, tag: &str) -> Option<&Category> {
        self.categories.iter().find(|category| category.tag == tag)
    }

    fn unknown_class(&self, token: &str) -> TagError {
        let known: Vec<&str> = self
            .classes
            .iter()
            .map(|class| class.tag.as_str())
            .collect();
        let hint = if self.category(token).is_some() || self.value_owner(token).is_some() {
            " (it is a category or value tag; the tag must start with a class tag)"
        } else {
            ""
        };
        TagError {
            kind: TagErrorKind::UnknownClass,
            detail: format!(
                "\"{token}\" is not a class tag{hint}; classes of {}: {}",
                self.language,
                known.join(" ")
            ),
        }
    }

    /// The category that has a value with this tag.
    fn value_owner(&self, tag: &str) -> Option<&Category> {
        self.categories
            .iter()
            .find(|category| category.values.iter().any(|value| value.tag == tag))
    }

    /// The category a value token belongs to and what it says about it.
    fn read_marker<'a>(
        &'a self,
        token: &'a str,
        class: &Class,
    ) -> Result<(&'a Category, TagMarker<'a>), TagError> {
        if let Some(category_tag) = token.strip_suffix('?') {
            let category = self.category(category_tag).ok_or_else(|| TagError {
                kind: TagErrorKind::UnknownValue,
                detail: format!(
                    "\"{token}\" names no category; \"{category_tag}\" is not a category tag of {}",
                    self.language
                ),
            })?;
            return Ok((category, TagMarker::Unknown));
        }
        match self.value_owner(token) {
            Some(category) => Ok((category, TagMarker::Value(token))),
            None => Err(self.unknown_value(token, class)),
        }
    }

    fn unknown_value(&self, token: &str, class: &Class) -> TagError {
        let hint = if self.category(token).is_some() {
            format!(" (it is a category tag; write \"{token}?\" when the value is unknown)")
        } else {
            String::new()
        };
        TagError {
            kind: TagErrorKind::UnknownValue,
            detail: format!(
                "\"{token}\" is not a value tag of {}{hint}; class {} takes: {}",
                self.language,
                class.tag,
                self.values_of(class)
            ),
        }
    }

    /// The values a class accepts, by category in the class's order: `g: m f; n: sg pl`.
    fn values_of(&self, class: &Class) -> String {
        let per_category: Vec<String> = class
            .categories
            .iter()
            .filter_map(|tag| self.category(tag))
            .map(|category| {
                let values: Vec<&str> = category
                    .values
                    .iter()
                    .map(|value| value.tag.as_str())
                    .collect();
                format!("{}: {}", category.tag, values.join(" "))
            })
            .collect();
        if per_category.is_empty() {
            "no values".to_string()
        } else {
            per_category.join("; ")
        }
    }

    /// Checks that `category` may follow the categories already written for `class`.
    fn place(
        &self,
        class: &Class,
        written: &[(&str, TagMarker)],
        category: &Category,
        token: &str,
    ) -> Result<(), TagError> {
        let order = class.categories.join(" ");
        let tag = category.tag.as_str();
        let Some(position) = class.categories.iter().position(|listed| listed == tag) else {
            return Err(TagError {
                kind: TagErrorKind::CategoryNotApplicable,
                detail: format!(
                    "\"{token}\" belongs to category {tag}, which class {} does not use; categories of {} in order: {order}",
                    class.tag, class.tag
                ),
            });
        };
        if written.iter().any(|(earlier, _)| *earlier == tag) {
            return Err(TagError {
                kind: TagErrorKind::CategoryRepeated,
                detail: format!(
                    "\"{token}\" gives category {tag} a second time; each category may appear once (order for class {}: {order})",
                    class.tag
                ),
            });
        }
        let later = written.iter().find_map(|(earlier, _)| {
            let earlier_position = class
                .categories
                .iter()
                .position(|listed| listed == earlier)?;
            (earlier_position > position).then_some(*earlier)
        });
        match later {
            Some(later) => Err(TagError {
                kind: TagErrorKind::CategoryOrder,
                detail: format!(
                    "category {tag} (\"{token}\") must come before {later}; order for class {}: {order}",
                    class.tag
                ),
            }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::grammar::parse_grammar;
    use std::path::Path;

    const TEXT: &str = "\
type: grammar
language: deu
categories:
  - { tag: g, name: Gender, tests: [t], values: [ { tag: m, name: m, tests: [t] }, { tag: f, name: f, tests: [t] } ] }
  - { tag: n, name: Number, tests: [t], values: [ { tag: sg, name: s, tests: [t] }, { tag: pl, name: p, tests: [t] } ] }
  - { tag: x, name: Other, tests: [t], values: [ { tag: xv, name: x, tests: [t] } ] }
classes:
  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g, n] }
  - { tag: V, name: Verb, kind: word, tests: [t], categories: [] }
";

    fn grammar() -> GrammarDefinition {
        let value = serde_norway::from_str(TEXT).unwrap();
        let (grammar, diagnostics) = parse_grammar(Path::new("g.ff"), &value, TEXT);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        grammar.unwrap()
    }

    fn error_of(tag: &str) -> (TagErrorKind, String) {
        let grammar = grammar();
        let error = grammar.resolve_tag(tag).unwrap_err();
        (error.kind, error.detail)
    }

    #[test]
    fn valid_tags_resolve_to_the_class_and_the_categories_in_written_order() {
        let grammar = grammar();
        let resolved = grammar.resolve_tag("N m sg").unwrap();
        assert_eq!(resolved.class.tag, "N");
        assert_eq!(
            resolved.categories,
            [("g", TagMarker::Value("m")), ("n", TagMarker::Value("sg"))]
        );
        assert_eq!(grammar.resolve_tag("N").unwrap().categories, []);
        assert_eq!(
            grammar.resolve_tag("N sg").unwrap().categories,
            [("n", TagMarker::Value("sg"))]
        );
        assert_eq!(
            grammar.resolve_tag("N g? sg").unwrap().categories,
            [("g", TagMarker::Unknown), ("n", TagMarker::Value("sg"))]
        );
        assert!(grammar.resolve_tag("V").is_ok());
        assert!(grammar.resolve_tag("  N   m  ").is_ok());
    }

    #[test]
    fn the_first_token_must_be_a_class_tag() {
        for tag in ["f", "m sg", "g", "n", "n N", "?", ""] {
            assert_eq!(error_of(tag).0, TagErrorKind::UnknownClass, "{tag:?}");
        }
        assert_eq!(
            error_of("m").1,
            "\"m\" is not a class tag (it is a category or value tag; the tag must start with a class tag); classes of deu: N V"
        );
    }

    #[test]
    fn tags_are_case_sensitive() {
        assert_eq!(error_of("n").0, TagErrorKind::UnknownClass);
        assert_eq!(error_of("N M").0, TagErrorKind::UnknownValue);
        assert_eq!(error_of("N G?").0, TagErrorKind::UnknownValue);
    }

    #[test]
    fn unknown_values_and_unknown_markers_are_unknown_value() {
        assert_eq!(
            error_of("N zz"),
            (
                TagErrorKind::UnknownValue,
                "\"zz\" is not a value tag of deu; class N takes: g: m f; n: sg pl".into()
            )
        );
        assert_eq!(error_of("N ?").0, TagErrorKind::UnknownValue);
        assert_eq!(error_of("N zz?").0, TagErrorKind::UnknownValue);
        assert_eq!(
            error_of("N g").1,
            "\"g\" is not a value tag of deu (it is a category tag; write \"g?\" when the value is unknown); class N takes: g: m f; n: sg pl"
        );
    }

    #[test]
    fn a_category_the_class_does_not_list_is_not_applicable() {
        assert_eq!(
            error_of("N xv"),
            (
                TagErrorKind::CategoryNotApplicable,
                "\"xv\" belongs to category x, which class N does not use; categories of N in order: g n".into()
            )
        );
        assert_eq!(error_of("N x?").0, TagErrorKind::CategoryNotApplicable);
        assert_eq!(error_of("V m").0, TagErrorKind::CategoryNotApplicable);
    }

    #[test]
    fn a_category_written_after_a_later_one_is_out_of_order() {
        assert_eq!(
            error_of("N sg m"),
            (
                TagErrorKind::CategoryOrder,
                "category g (\"m\") must come before n; order for class N: g n".into()
            )
        );
        assert_eq!(error_of("N n? g?").0, TagErrorKind::CategoryOrder);
    }

    #[test]
    fn a_category_written_twice_is_repeated() {
        assert_eq!(
            error_of("N m f"),
            (
                TagErrorKind::CategoryRepeated,
                "\"f\" gives category g a second time; each category may appear once (order for class N: g n)".into()
            )
        );
        assert_eq!(error_of("N g? m").0, TagErrorKind::CategoryRepeated);
        assert_eq!(error_of("N m sg m").0, TagErrorKind::CategoryRepeated);
    }

    #[test]
    fn the_full_tag_joins_lemma_block_and_line_tokens_in_that_order() {
        assert_eq!(assemble_tag("V", "ind pres", "1 sg"), "V ind pres 1 sg");
        assert_eq!(assemble_tag("N m", "", "nom"), "N m nom");
        assert_eq!(assemble_tag("", "", " 1   sg "), "1 sg");
        assert_eq!(assemble_tag("", "", ""), "");
    }

    #[test]
    fn a_class_token_is_found_anywhere_in_a_tag_text() {
        let grammar = grammar();
        assert_eq!(grammar.class_token("m V sg"), Some("V"));
        assert_eq!(grammar.class_token("m sg"), None);
        assert_eq!(grammar.class_token("v"), None);
    }

    #[test]
    fn only_the_first_problem_is_reported() {
        assert_eq!(error_of("Q zz m m").0, TagErrorKind::UnknownClass);
        assert_eq!(error_of("N zz sg m").0, TagErrorKind::UnknownValue);
        assert_eq!(error_of("N sg m m").0, TagErrorKind::CategoryOrder);
    }
}
