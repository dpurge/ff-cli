"""Read, edit and write PhraseForge `.ff` data files from Python.

    import ff

    library = ff.open(["dat"])
    doc = library.vocabulary("chayat-2007", language="heb", translation="pol")
    for section in doc.sections:
        for entry in section.entries:
            entry.translations = translate(entry.phrase)
    doc.save()

The parsing, checking and writing are done by the same Rust library as the `ff` command.
"""

from .errors import (
    AmbiguousDocumentError,
    Diagnostic,
    DocumentNotFoundError,
    NoDataPathError,
    ValidationError,
)
from .dialog import Dialog, DialogSection, Narration, Turn
from .document import Document, LangScript
from .inflection import Form, Inflection, InflectionEntry, Lemma
from .library import DocumentInfo, Library, open
from .model import Model, ModelEntry, ModelSection
from .text import Text, TextSection
from .vocabulary import Entry, Section, Vocabulary

__all__ = [
    "AmbiguousDocumentError",
    "Dialog",
    "DialogSection",
    "Diagnostic",
    "Document",
    "DocumentInfo",
    "DocumentNotFoundError",
    "Entry",
    "Form",
    "Inflection",
    "InflectionEntry",
    "LangScript",
    "Lemma",
    "Library",
    "Model",
    "ModelEntry",
    "ModelSection",
    "Narration",
    "NoDataPathError",
    "Section",
    "Text",
    "TextSection",
    "Turn",
    "ValidationError",
    "Vocabulary",
    "open",
]
