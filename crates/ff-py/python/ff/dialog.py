"""Dialog documents: sections of turns (a speaker, or none, and paragraphs of lines) and narration."""

from __future__ import annotations

from dataclasses import dataclass, field

from .document import Document


@dataclass
class Turn:
    """What one speaker says; `speaker` is None for an anonymous turn. `paragraphs` is a list of
    paragraphs, each a list of lines."""

    speaker: str | None
    paragraphs: list[list[str]] = field(default_factory=list)


@dataclass
class Narration:
    """A line outside any turn."""

    text: str


@dataclass
class DialogSection:
    id: str
    title: str | None = None
    items: list[Turn | Narration] = field(default_factory=list)

    def add_turn(self, speaker: str | None, *paragraphs: list[str] | str) -> Turn:
        """Adds a turn. Each paragraph is a list of lines, or one line as a string."""
        turn = Turn(
            speaker, [[p] if isinstance(p, str) else list(p) for p in paragraphs]
        )
        self.items.append(turn)
        return turn

    def add_narration(self, text: str) -> Narration:
        narration = Narration(text)
        self.items.append(narration)
        return narration


@dataclass
class Dialog(Document):
    TYPE = "dialog"

    sections: list[DialogSection] = field(default_factory=list)

    def add_section(self, id: str, title: str | None = None) -> DialogSection:
        section = DialogSection(id, title)
        self.sections.append(section)
        return section

    def _sections_json(self) -> list[dict]:
        def item(value: Turn | Narration) -> dict:
            if isinstance(value, Narration):
                return {"kind": "narration", "value": value.text}
            return {
                "kind": "turn",
                "speaker": value.speaker,
                "paragraphs": [[{"value": line} for line in p] for p in value.paragraphs],
            }

        return [
            {
                "id": section.id,
                "dialog": {
                    "title": None if section.title is None else {"value": section.title},
                    "items": [item(value) for value in section.items],
                },
            }
            for section in self.sections
        ]

    @classmethod
    def _from_sections_json(cls, sections: list[dict]) -> dict:
        def item(value: dict) -> Turn | Narration:
            if value["kind"] == "narration":
                return Narration(value["value"])
            return Turn(
                value["speaker"],
                [[line["value"] for line in p] for p in value["paragraphs"]],
            )

        return {
            "sections": [
                DialogSection(
                    id=section["id"],
                    title=section["dialog"]["title"]["value"]
                    if section["dialog"]["title"]
                    else None,
                    items=[item(value) for value in section["dialog"]["items"]],
                )
                for section in sections
            ]
        }
