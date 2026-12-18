"""Every document type: read a fixture, edit and save it, build one from scratch, write and read
it back, and refuse an invalid one. Offline; nothing outside tmp_path is written."""

import shutil
from pathlib import Path

import pytest

import ff

FIXTURES = Path(__file__).resolve().parents[2] / "ff-cli" / "tests" / "fixtures"

LANGUAGES = "type: language\nitems:\n  - { code: deu, name: German }\n  - { code: pol, name: Polish }\n"
SCRIPTS = "type: script\nitems:\n  - { code: latn, name: Latin }\n"
GRAMMAR = """\
type: grammar
language: deu
categories:
  - { tag: g, name: Gender, tests: [t], values: [ { tag: m, name: m, tests: [t] }, { tag: f, name: f, tests: [t] } ] }
classes:
  - { tag: N, name: Noun, kind: word, tests: [t], categories: [g] }
"""


@pytest.fixture
def german(tmp_path):
    (tmp_path / "languages.ff").write_text(LANGUAGES)
    (tmp_path / "scripts.ff").write_text(SCRIPTS)
    (tmp_path / "grammar.ff").write_text(GRAMMAR)
    return tmp_path


def header():
    return {"data": ("deu", "latn"), "translation": ("pol", "latn")}


def make_model():
    doc = ff.Model("m", **header())
    doc.add_section("m1").add("Ich habe ein Buch", translations=["Mam książkę"], notes=["pattern"])
    return doc


def make_text():
    doc = ff.Text("t", **header())
    doc.add_section("t1", "Title", ["First line.", "Second line."])
    doc.add_section("t2", lines=["No title."])
    return doc


def make_dialog():
    doc = ff.Dialog("d", **header())
    section = doc.add_section("d1", "At the market")
    section.add_narration("They meet.")
    section.add_turn("Anna", ["Hallo!", "Wie geht's?"], "Second paragraph.")
    section.add_turn(None, "Anonymous.")
    return doc


def make_inflection():
    doc = ff.Inflection("i", **header())
    entry = doc.add_entry("Hund", ff.Lemma("der Hund", tag="N", translations=["pies"]))
    entry.add_form("der Hund", tag="m")
    entry.add_form("die Hunde", block="m")
    entry.add_form("des Hundes", block="", tag="m", notes=["genitive"])
    return doc


def make_vocabulary():
    doc = ff.Vocabulary("v", **header())
    doc.add_section("v1").add("der Hund", grammar="N m", translations=["pies"])
    return doc


MAKERS = [make_vocabulary, make_model, make_text, make_dialog, make_inflection]


@pytest.mark.parametrize("make", MAKERS)
def test_a_document_built_from_scratch_is_written_and_read_back_equal(make, german):
    library = ff.open([german])
    doc = make()
    target = german / f"{doc.document}.ff"

    warnings = doc.write(target, library)

    assert not any(w.is_error for w in warnings)
    reread = ff.open([german]).document(doc.TYPE, doc.document)
    assert type(reread) is type(doc)
    assert reread == doc
    assert doc.path == target
    with pytest.raises(FileExistsError):
        doc.write(target, library)


@pytest.mark.parametrize("make", MAKERS)
def test_saving_after_an_edit_changes_the_file_and_reads_back(make, german):
    library = ff.open([german])
    doc = make()
    doc.write(german / f"{doc.document}.ff", library)
    doc.description = "edited"

    doc.save(library)

    assert ff.open([german]).document(doc.TYPE, doc.document).description == "edited"


def test_a_text_document_is_read_edited_and_saved(tmp_path):
    source = FIXTURES / "data" / "cmn-hans" / "demo-text-eng-latn.ff"
    copy = tmp_path / source.name
    shutil.copy(source, copy)
    doc = ff.open([tmp_path]).text("demo-cmn")
    assert doc.sections[0].lines

    doc.sections[0].lines.append("An added line.")
    doc.save()

    again = ff.open([tmp_path]).text("demo-cmn")
    assert again.sections[0].lines[-1] == "An added line."
    assert again == doc


def test_a_dialog_with_turns_and_narration_is_read(library_all):
    infos = library_all.documents("dialog")
    kinds = {type(item).__name__ for info in infos for s in info.load().sections for item in s.items}

    assert kinds == {"Turn", "Narration"}


def test_a_model_and_an_inflection_document_are_read(library_all):
    model = library_all.documents("model")[0].load()
    inflection = library_all.documents("inflection")[0].load()

    assert isinstance(model, ff.Model) and model.sections[0].entries
    assert isinstance(inflection, ff.Inflection)
    entry = inflection.entries[0]
    assert entry.lemma and entry.forms
    assert any(form.block for form in entry.forms)


@pytest.fixture
def library_all():
    return ff.open([FIXTURES / "data", FIXTURES / "export" / "inflection"])


def test_an_invalid_dialog_text_and_inflection_are_refused_and_not_written(german):
    library = ff.open([german])
    bad_text = ff.Text("bad-t", **header())
    bad_text.add_section("t1", lines=["# looks like a title"])
    bad_dialog = ff.Dialog("bad-d", **header())
    bad_dialog.add_section("d1").add_narration("@Anna:")
    bad_inflection = ff.Inflection("bad-i", **header())
    bad_inflection.add_entry("e", ff.Lemma("der Hund", tag="N zz"))

    for doc in (bad_text, bad_dialog, bad_inflection):
        target = german / f"{doc.document}.ff"
        with pytest.raises(ff.ValidationError) as raised:
            doc.write(target, library)
        assert raised.value.errors
        assert not target.exists()


def test_a_form_block_that_is_not_in_the_forms_is_not_part_of_the_document(german):
    doc = make_inflection()
    doc.write(german / "i.ff", ff.open([german]))

    text = (german / "i.ff").read_text()

    assert text.count("##") == 2
