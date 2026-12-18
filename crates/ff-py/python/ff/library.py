"""The data under the data directories: find documents by type, language and id."""

from __future__ import annotations

import json
import os
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path

from . import _native
from .errors import AmbiguousDocumentError, DocumentNotFoundError, NoDataPathError
from .dialog import Dialog
from .document import Document, LangScript
from .inflection import Inflection
from .model import Model
from .text import Text
from .vocabulary import Vocabulary

TYPES: dict[str, type[Document]] = {
    cls.TYPE: cls for cls in (Vocabulary, Model, Text, Dialog, Inflection)
}

PATH_VARIABLE = "PHRASEFORGE_PATH"


@dataclass(frozen=True)
class DocumentInfo:
    """The header of a document and where it lives; `load()` reads the whole document."""

    index: int
    path: Path
    document: str
    type: str
    data: LangScript
    translation: LangScript | None
    description: str | None
    _library: Library

    def load(self) -> Document:
        """The whole document, as an object of the class of its type."""
        return self._library._load(self.index, self.path, self.type)


class Library:
    """Every document, definition and grammar found under some directories."""

    def __init__(self, paths: Iterable[str | Path]) -> None:
        self._native = _native.Catalog([str(path) for path in paths])

    @classmethod
    def empty(cls) -> Library:
        """A library with no data: documents are checked for their structure only."""
        return cls([])

    def documents(
        self,
        type: str | None = None,
        *,
        document: str | None = None,
        language: str | None = None,
        translation: str | None = None,
        script: str | None = None,
    ) -> list[DocumentInfo]:
        """The documents that match every given field, in path order. `language` and `script`
        are those of the data, `translation` is the language of the translation."""
        wanted = self._native.find(type, document, language, translation, script)
        infos = {item["index"]: item for item in json.loads(self._native.documents())}
        return [_info(infos[index], self) for index in wanted]

    def document(
        self,
        type: str,
        id: str,
        *,
        language: str | None = None,
        translation: str | None = None,
        script: str | None = None,
    ) -> Document:
        """The one document of this type with this id. Ids are not unique across files, so a
        lookup that matches several raises `AmbiguousDocumentError` listing their paths."""
        found = self.documents(
            type, document=id, language=language, translation=translation, script=script
        )
        if not found:
            raise DocumentNotFoundError(f"no {type} document with id {id!r}")
        if len(found) > 1:
            paths = [str(info.path) for info in found]
            raise AmbiguousDocumentError(
                f"{len(found)} {type} documents have the id {id!r}; narrow the lookup "
                f"with language, translation or script: {', '.join(paths)}",
                paths,
            )
        return found[0].load()

    def vocabulary(self, id: str, **fields: str | None) -> Vocabulary:
        """`document("vocabulary", id, ...)`."""
        return self.document("vocabulary", id, **fields)  # type: ignore[return-value]

    def model(self, id: str, **fields: str | None) -> Model:
        """`document("model", id, ...)`."""
        return self.document("model", id, **fields)  # type: ignore[return-value]

    def text(self, id: str, **fields: str | None) -> Text:
        """`document("text", id, ...)`."""
        return self.document("text", id, **fields)  # type: ignore[return-value]

    def dialog(self, id: str, **fields: str | None) -> Dialog:
        """`document("dialog", id, ...)`."""
        return self.document("dialog", id, **fields)  # type: ignore[return-value]

    def inflection(self, id: str, **fields: str | None) -> Inflection:
        """`document("inflection", id, ...)`."""
        return self.document("inflection", id, **fields)  # type: ignore[return-value]

    def _load(self, index: int, path: Path, type: str) -> Document:
        return TYPES[type]._from_json(self._native.document(index), path, self)


def _info(item: dict, library: Library) -> DocumentInfo:
    header = item["header"]
    translation = header.get("translation")
    return DocumentInfo(
        index=item["index"],
        path=Path(item["path"]),
        document=header["document"],
        type=header["type"],
        data=LangScript(**header["data"]),
        translation=LangScript(**translation) if translation else None,
        description=header.get("description"),
        _library=library,
    )


def open(paths: str | Path | Iterable[str | Path] | None = None) -> Library:
    """Loads the data. Without `paths`, the directories of `PHRASEFORGE_PATH` (separated by the
    OS path separator) are used; the config file of the `ff` command is not read."""
    if paths is None:
        value = os.environ.get(PATH_VARIABLE, "")
        chosen: list[str | Path] = [part for part in value.split(os.pathsep) if part]
        if not chosen:
            raise NoDataPathError(
                f"no data path given: pass paths or set {PATH_VARIABLE} "
                "(the config file of the ff command is not read by this package)"
            )
        return Library(chosen)
    if isinstance(paths, (str, Path)):
        return Library([paths])
    return Library(paths)
