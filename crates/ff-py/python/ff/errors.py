"""Diagnostics and the errors of the `ff` package."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Diagnostic:
    """A problem found in a document; `str()` is the line `ff check` prints for it."""

    severity: str
    path: str
    line: int | None
    code: str
    message: str
    text: str

    def __str__(self) -> str:
        return self.text

    @property
    def is_error(self) -> bool:
        return self.severity == "error"

    @classmethod
    def from_json(cls, data: dict) -> Diagnostic:
        return cls(
            severity=data["severity"],
            path=data["path"],
            line=data["line"],
            code=data["code"],
            message=data["message"],
            text=data["text"],
        )


class ValidationError(Exception):
    """The document is not valid, so nothing was written. `diagnostics` holds every finding."""

    def __init__(self, message: str, diagnostics: list[Diagnostic]) -> None:
        super().__init__(message)
        self.diagnostics = diagnostics

    @property
    def errors(self) -> list[Diagnostic]:
        return [diagnostic for diagnostic in self.diagnostics if diagnostic.is_error]


class NoDataPathError(Exception):
    """`open()` got no paths and `PHRASEFORGE_PATH` is not set."""


class DocumentNotFoundError(LookupError):
    """No document matches the given fields."""


class AmbiguousDocumentError(LookupError):
    """Several documents match; `paths` lists them. Document ids are not unique, so narrow the
    lookup with `language`, `translation` or `script`."""

    def __init__(self, message: str, paths: list[str]) -> None:
        super().__init__(message)
        self.paths = paths
