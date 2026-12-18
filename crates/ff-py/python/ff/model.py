"""Model documents: lines of `phrase [transcription] = translations (notes)`, without grammar."""

from __future__ import annotations

from dataclasses import dataclass, field

from .document import Document


@dataclass
class ModelEntry:
    phrase: str
    transcription: str | None = None
    translations: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)
    line: int | None = field(default=None, compare=False, repr=False)


@dataclass
class ModelSection:
    id: str
    entries: list[ModelEntry] = field(default_factory=list)
    line: int | None = field(default=None, compare=False, repr=False)

    def add(
        self,
        phrase: str,
        *,
        transcription: str | None = None,
        translations: list[str] | None = None,
        notes: list[str] | None = None,
    ) -> ModelEntry:
        entry = ModelEntry(phrase, transcription, list(translations or []), list(notes or []))
        self.entries.append(entry)
        return entry


@dataclass
class Model(Document):
    TYPE = "model"

    sections: list[ModelSection] = field(default_factory=list)

    def add_section(self, id: str) -> ModelSection:
        section = ModelSection(id)
        self.sections.append(section)
        return section

    def _sections_json(self) -> list[dict]:
        return [
            {
                "id": section.id,
                "items": [
                    {
                        "phrase": entry.phrase,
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
                ModelSection(
                    id=section["id"],
                    line=section["line"],
                    entries=[
                        ModelEntry(
                            phrase=item["phrase"],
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
