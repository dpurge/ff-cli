"""Vocabulary documents: lines of `phrase {grammar} [transcription] = translations (notes)`."""

from __future__ import annotations

from dataclasses import dataclass, field

from .document import Document


@dataclass
class Entry:
    phrase: str
    grammar: str | None = None
    transcription: str | None = None
    translations: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)
    # The line the entry was read from; not part of its content.
    line: int | None = field(default=None, compare=False, repr=False)


@dataclass
class Section:
    """The entries under one section line."""

    id: str
    entries: list[Entry] = field(default_factory=list)
    line: int | None = field(default=None, compare=False, repr=False)

    def add(
        self,
        phrase: str,
        *,
        grammar: str | None = None,
        transcription: str | None = None,
        translations: list[str] | None = None,
        notes: list[str] | None = None,
    ) -> Entry:
        entry = Entry(phrase, grammar, transcription, list(translations or []), list(notes or []))
        self.entries.append(entry)
        return entry


@dataclass
class Vocabulary(Document):
    TYPE = "vocabulary"

    sections: list[Section] = field(default_factory=list)

    def add_section(self, id: str) -> Section:
        section = Section(id)
        self.sections.append(section)
        return section

    def _sections_json(self) -> list[dict]:
        return [
            {
                "id": section.id,
                "items": [
                    {
                        "phrase": entry.phrase,
                        "grammar": entry.grammar,
                        "transcription": entry.transcription,
                        "translations": list(entry.translations),
                        "notes": list(entry.notes),
                    }
                    for entry in section.entries
                ],
            }
            for section in self.sections
        ]

    @classmethod
    def _from_sections_json(cls, sections: list[dict]) -> dict:
        return {
            "sections": [
                Section(
                    id=section["id"],
                    line=section["line"],
                    entries=[
                        Entry(
                            phrase=item["phrase"],
                            grammar=item["grammar"],
                            transcription=item["transcription"],
                            translations=item["translations"],
                            notes=item["notes"],
                            line=item["line"],
                        )
                        for item in section["items"]
                    ],
                )
                for section in sections
            ]
        }
