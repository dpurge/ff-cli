"""What all document types share: the header, checking, saving and writing.

The classes hold data only. Validation and writing are done by the Rust library when a document
is checked, saved or written; nothing here knows the `.ff` format.
"""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path
from typing import TYPE_CHECKING, ClassVar

from . import _native
from .errors import Diagnostic, ValidationError

if TYPE_CHECKING:
    from .library import Library


@dataclass(frozen=True)
class LangScript:
    """A language code (ISO 639-3) and a script code (ISO 15924), both lowercase."""

    language: str
    script: str

    @classmethod
    def of(cls, value: LangScript | tuple[str, str]) -> LangScript:
        if isinstance(value, LangScript):
            return value
        language, script = value
        return cls(language, script)


@dataclass
class Document:
    """The header and the file of a document. Use one of the subclasses: `Vocabulary`, `Model`,
    `Text`, `Dialog` or `Inflection`. `path` is the file the document was read from or last
    written to."""

    TYPE: ClassVar[str] = ""

    document: str
    data: LangScript
    translation: LangScript | None = None
    description: str | None = None
    path: Path | None = field(default=None, compare=False)
    _library: Library | None = field(default=None, compare=False, repr=False)

    def __post_init__(self) -> None:
        self.data = LangScript.of(self.data)
        if self.translation is not None:
            self.translation = LangScript.of(self.translation)

    def check(self, library: Library | None = None) -> list[Diagnostic]:
        """Everything `ff check` would report for this document, errors and warnings. Nothing is
        raised and nothing is written."""
        native = self._library_or_empty(library)._native
        target = self.path or Path(f"{self.document}.ff")
        outcome = json.loads(native.render(str(target), self._to_json(), "lf"))
        return [Diagnostic.from_json(item) for item in outcome["diagnostics"]]

    def save(self, library: Library | None = None) -> list[Diagnostic]:
        """Writes the document back to `path`, keeping the file's line ending. Comments and
        blank lines of the old file are not kept. Returns the warnings; raises
        `ValidationError` (and leaves the file alone) when the document is not valid."""
        if self.path is None:
            raise ValueError("the document has no path; use write(path)")
        return self._write(library, self.path, _native.line_ending(str(self.path)), True)

    def write(
        self,
        path: str | Path,
        library: Library | None = None,
        *,
        overwrite: bool = False,
        line_ending: str = "lf",
    ) -> list[Diagnostic]:
        """Writes the document to a new file (`FileExistsError` if it exists, unless
        `overwrite`); `path` becomes the document's path. `line_ending` is "lf" or "crlf"."""
        written = self._write(library, Path(path), line_ending, overwrite)
        self.path = Path(path)
        return written

    # What a subclass provides.

    def _sections_json(self) -> list[dict]:
        raise NotImplementedError

    @classmethod
    def _from_sections_json(cls, sections: list[dict]) -> dict:
        """The keyword arguments (the body fields) that rebuild a document from its JSON."""
        raise NotImplementedError

    # Shared plumbing.

    def _library_or_empty(self, library: Library | None) -> Library:
        from .library import Library

        return library or self._library or Library.empty()

    def _to_json(self) -> str:
        return json.dumps(
            {
                "header": {
                    "document": self.document,
                    "type": self.TYPE,
                    "description": self.description,
                    "data": _lang_script(self.data),
                    "translation": _lang_script(self.translation),
                },
                "sections": self._sections_json(),
            }
        )

    def _write(
        self, library: Library | None, target: Path, ending: str, overwrite: bool
    ) -> list[Diagnostic]:
        native = self._library_or_empty(library)._native
        outcome = json.loads(native.write(str(target), self._to_json(), ending, overwrite))
        if not outcome["ok"]:
            _raise(outcome)
        return [Diagnostic.from_json(item) for item in outcome["diagnostics"]]

    @classmethod
    def _from_json(cls, text: str, path: Path, library: Library) -> Document:
        data = json.loads(text)
        header = data["header"]
        translation = header.get("translation")
        return cls(
            document=header["document"],
            data=LangScript(**header["data"]),
            translation=LangScript(**translation) if translation else None,
            description=header.get("description"),
            path=path,
            _library=library,
            **cls._from_sections_json(data["sections"]),
        )


def _lang_script(value: LangScript | None) -> dict | None:
    return None if value is None else {"language": value.language, "script": value.script}


def _raise(outcome: dict) -> None:
    kind = outcome["kind"]
    if kind == "invalid":
        diagnostics = [Diagnostic.from_json(item) for item in outcome["diagnostics"]]
        raise ValidationError(outcome["message"], diagnostics)
    if kind == "exists":
        raise FileExistsError(outcome["message"])
    raise OSError(outcome["message"])
