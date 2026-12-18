"""The Python package against the fixtures of the CLI tests. Offline; nothing outside tmp_path is
written."""

from pathlib import Path

import pytest

import ff

FIXTURES = Path(__file__).resolve().parents[2] / "ff-cli" / "tests" / "fixtures"
DATA = FIXTURES / "data"
DEFS = FIXTURES / "defs"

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
def library():
    return ff.open([DATA, DEFS])


@pytest.fixture
def german(tmp_path):
    """A data directory with definitions for German and Polish and a German grammar."""
    (tmp_path / "languages.ff").write_text(LANGUAGES)
    (tmp_path / "scripts.ff").write_text(SCRIPTS)
    (tmp_path / "grammar.ff").write_text(GRAMMAR)
    return tmp_path


def test_documents_are_found_by_type_language_and_id(library):
    every = library.documents()
    vocabularies = library.documents("vocabulary")
    mandarin = library.documents("vocabulary", language="cmn", translation="pol")

    assert len(every) > len(vocabularies) == 3
    assert {info.type for info in vocabularies} == {"vocabulary"}
    assert [(info.document, info.translation) for info in mandarin] == [
        ("demo-hsk", ff.LangScript("pol", "latn"))
    ]


def test_a_document_is_read_into_sections_and_entries(library):
    doc = library.vocabulary("demo-hsk", translation="pol")

    assert isinstance(doc, ff.Vocabulary)
    assert (doc.document, doc.data, doc.translation) == (
        "demo-hsk",
        ff.LangScript("cmn", "hans"),
        ff.LangScript("pol", "latn"),
    )
    assert doc.path.name == "demo-vocabulary-pol-latn.ff"
    assert [section.id for section in doc.sections] == ["v01"]
    assert doc.sections[0].entries[0] == ff.Entry(
        "你好", transcription="nǐ hǎo", translations=["cześć"]
    )
    assert doc.sections[0].entries[0].line is not None


def test_an_ambiguous_or_unknown_id_is_an_error_that_says_what_to_do(library):
    with pytest.raises(ff.AmbiguousDocumentError) as ambiguous:
        library.vocabulary("demo-hsk")
    with pytest.raises(ff.DocumentNotFoundError):
        library.vocabulary("no-such-document")

    assert len(ambiguous.value.paths) == 2
    assert "translation" in str(ambiguous.value)


def test_an_unknown_document_type_is_a_value_error(library):
    with pytest.raises(ValueError, match="unknown document type"):
        library.documents("poem")


def test_without_paths_the_variable_is_used(monkeypatch):
    monkeypatch.setenv("PHRASEFORGE_PATH", f"{DATA}{__import__('os').pathsep}{DEFS}")
    assert len(ff.open().documents("vocabulary")) == 3

    monkeypatch.delenv("PHRASEFORGE_PATH")
    with pytest.raises(ff.NoDataPathError, match="PHRASEFORGE_PATH"):
        ff.open()


def test_a_unreadable_directory_is_an_os_error(tmp_path):
    with pytest.raises(OSError):
        ff.open(tmp_path / "missing")


def test_editing_and_saving_changes_the_file_and_keeps_its_line_ending(tmp_path):
    source = DATA / "heb-hebr" / "demo-vocabulary-eng-latn.ff"
    copy = tmp_path / "heb" / source.name
    copy.parent.mkdir()
    copy.write_bytes(source.read_bytes())
    assert b"\r\n" in copy.read_bytes()
    doc = ff.open([tmp_path]).vocabulary("demo-heb")

    doc.sections[0].entries[0].translations = ["changed"]
    doc.save()

    again = ff.open([tmp_path]).vocabulary("demo-heb")
    assert again.sections[0].entries[0].translations == ["changed"]
    assert again == doc
    data = copy.read_bytes()
    assert data.count(b"\n") == data.count(b"\r\n")


def test_a_document_built_from_scratch_is_written_and_read_back(german, tmp_path):
    library = ff.open([german])
    doc = ff.Vocabulary("my-doc", data=("deu", "latn"), translation=("pol", "latn"))
    doc.add_section("lesson-1").add("der Hund", grammar="N m", translations=["pies"])
    target = german / "my-doc.ff"

    warnings = doc.write(target, library)

    assert warnings == []
    assert doc.path == target
    reread = ff.open([german]).vocabulary("my-doc")
    assert reread == doc
    with pytest.raises(FileExistsError):
        doc.write(target, library)
    doc.write(target, library, overwrite=True, line_ending="crlf")
    assert b"\r\n" in target.read_bytes()


def test_an_invalid_document_raises_with_the_diagnostics_of_ff_check_and_writes_nothing(german):
    library = ff.open([german])
    doc = ff.Vocabulary("bad", data=("deu", "latn"), translation=("xxx", "latn"))
    section = doc.add_section("a01")
    section.add("der Tisch", grammar="N zz", translations=["stol"])
    section.add("lonely")
    target = german / "bad.ff"

    with pytest.raises(ff.ValidationError) as raised:
        doc.write(target, library)

    codes = sorted(diagnostic.code for diagnostic in raised.value.errors)
    assert "undefined-language" in codes
    assert len(codes) == 2
    assert all(str(d).startswith(str(target)) for d in raised.value.diagnostics)
    assert not target.exists()
    assert doc.path is None
    assert [d.code for d in doc.check(library) if not d.is_error] == ["vocab-no-translation"]


def test_a_document_without_a_library_is_checked_for_structure_only():
    doc = ff.Vocabulary("x", data=("deu", "latn"))
    doc.add_section("a").add("p [broken", translations=["t"])

    codes = {diagnostic.code for diagnostic in doc.check()}

    assert {"unbalanced-bracket", "not-representable", "no-definition-files"} <= codes


def test_saving_a_document_that_has_no_path_is_a_value_error():
    with pytest.raises(ValueError, match="no path"):
        ff.Vocabulary("x", data=("deu", "latn")).save()


def test_the_python_package_has_no_format_rules():
    """The format lives in ff-core: the Python code builds no line, fence or split rule."""
    sources = (Path(__file__).resolve().parents[1] / "python" / "ff").glob("*.py")
    text = "\n".join(path.read_text() for path in sources)

    for marker in ['"==="', "'==='", '.split(";"', '.split("="', "import re", '" = "', "{grammar}\""]:
        assert marker not in text, marker
