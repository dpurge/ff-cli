"""The Python samples of doc/library.md, run in order in an empty directory."""

import re
from pathlib import Path

GUIDE = Path(__file__).resolve().parents[3] / "doc" / "library.md"


def python_blocks():
    return re.findall(r"^```python\n(.*?)^```$", GUIDE.read_text(encoding="utf-8"), re.S | re.M)


def test_the_guide_has_a_python_sample_for_every_document_type():
    text = "\n".join(python_blocks())

    for cls in ["Vocabulary", "Model", "Text", "Dialog", "Inflection"]:
        assert f"ff.{cls}(" in text, cls


def test_every_python_sample_of_the_guide_runs(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    blocks = python_blocks()
    assert len(blocks) >= 7

    for number, block in enumerate(blocks, 1):
        try:
            exec(compile(block, f"library.md block {number}", "exec"), {"__name__": "__sample__"})
        except Exception as error:
            raise AssertionError(f"block {number} failed:\n{block}") from error

    printed = capsys.readouterr().out
    assert "der Hund" in printed and "Anna" in printed
    assert "undefined-language" in printed and "tag-unknown-value" in printed
