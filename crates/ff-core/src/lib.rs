//! The PhraseForge data library: the model of the `.ff` documents, their parsing, the catalog of
//! everything found under the data directories, selection and the consistency checks.

pub mod catalog;
pub mod codes;
pub mod csv;
pub mod diag;
pub mod discover;
pub mod grammar;
pub mod inflection_check;
pub mod model;
pub mod parse;
pub mod select;
pub mod write;

/// The code blocks of `doc/library.md` are compiled and run as doctests, so the samples stay
/// correct.
#[cfg(doctest)]
#[doc = include_str!("../../../doc/library.md")]
pub struct LibraryGuide;
