"""Text documents: sections with an optional title and plain lines."""

from __future__ import annotations

from dataclasses import dataclass, field

from .document import Document


@dataclass
class TextSection:
    id: str
    title: str | None = None
    lines: list[str] = field(default_factory=list)


@dataclass
class Text(Document):
    TYPE = "text"

    sections: list[TextSection] = field(default_factory=list)

    def add_section(
        self, id: str, title: str | None = None, lines: list[str] | None = None
    ) -> TextSection:
        section = TextSection(id, title, list(lines or []))
        self.sections.append(section)
        return section

    def _sections_json(self) -> list[dict]:
        return [
            {
                "id": section.id,
                "text": {
                    "title": None if section.title is None else {"value": section.title},
                    "lines": [{"value": line} for line in section.lines],
                },
            }
            for section in self.sections
        ]

    @classmethod
    def _from_sections_json(cls, sections: list[dict]) -> dict:
        return {
            "sections": [
                TextSection(
                    id=section["id"],
                    title=section["text"]["title"]["value"] if section["text"]["title"] else None,
                    lines=[line["value"] for line in section["text"]["lines"]],
                )
                for section in sections
            ]
        }
