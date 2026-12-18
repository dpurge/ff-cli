"""Inflection documents: several words per file, each with a lemma line and tagged forms."""

from __future__ import annotations

from dataclasses import dataclass, field

from .document import Document


@dataclass
class Lemma:
    phrase: str
    tag: str | None = None
    transcription: str | None = None
    translations: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)


@dataclass
class Form:
    """One form of a word. `block` is the value tags in force for it (the `##` line above it in
    the file); the complete tag is the lemma tag, the block and the form's own tag."""

    text: str
    tag: str | None = None
    block: str = ""
    transcription: str | None = None
    notes: list[str] = field(default_factory=list)


@dataclass
class InflectionEntry:
    id: str
    lemma: Lemma | None = None
    forms: list[Form] = field(default_factory=list)

    def add_form(
        self,
        text: str,
        *,
        tag: str | None = None,
        block: str = "",
        transcription: str | None = None,
        notes: list[str] | None = None,
    ) -> Form:
        form = Form(text, tag, block, transcription, list(notes or []))
        self.forms.append(form)
        return form


@dataclass
class Inflection(Document):
    TYPE = "inflection"

    entries: list[InflectionEntry] = field(default_factory=list)

    def add_entry(self, id: str, lemma: Lemma) -> InflectionEntry:
        entry = InflectionEntry(id, lemma)
        self.entries.append(entry)
        return entry

    def _sections_json(self) -> list[dict]:
        return [
            {
                "id": entry.id,
                "lemma": None
                if entry.lemma is None
                else {
                    "phrase": entry.lemma.phrase,
                    "tag": entry.lemma.tag,
                    "transcription": entry.lemma.transcription,
                    "translations": list(entry.lemma.translations),
                    "notes": list(entry.lemma.notes),
                },
                "blocks": [],
                "forms": [
                    {
                        "text": form.text,
                        "tag": form.tag,
                        "block_tags": form.block,
                        "transcription": form.transcription,
                        "notes": list(form.notes),
                    }
                    for form in entry.forms
                ],
            }
            for entry in self.entries
        ]

    @classmethod
    def _from_sections_json(cls, sections: list[dict]) -> dict:
        def lemma(value: dict | None) -> Lemma | None:
            if value is None:
                return None
            return Lemma(
                value["phrase"],
                value["tag"],
                value["transcription"],
                value["translations"],
                value["notes"],
            )

        return {
            "entries": [
                InflectionEntry(
                    id=entry["id"],
                    lemma=lemma(entry["lemma"]),
                    forms=[
                        Form(
                            text=form["text"],
                            tag=form["tag"],
                            block=form["block_tags"],
                            transcription=form["transcription"],
                            notes=form["notes"],
                        )
                        for form in entry["forms"]
                    ],
                )
                for entry in sections
            ]
        }
