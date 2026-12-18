---
version: 2
status: approved
updated: 2026-12-18
---

# Mission

## Problem

PhraseForge is a personal language-learning data set: vocabulary, text, dialog and model entries, stored as about 157 `.ff` files under `dat/<lang>-<script>/`. Each file is a YAML header followed by sections separated by `=== chunk-id ===` lines. The operations on this data (import, list, export, translate) live in an existing Python tool, backed by DuckDB and an LLM. That tool hardcodes language and script codes as enums and parses grammar tags as free text, so nothing verifies that the data is consistent.

## Users

The owner of the data set, working from a terminal on Windows, Linux and Android (Termux), and the scripts of the same person.

## Value proposition

`ff-cli` builds a single binary, `ff`, that replaces the operations of the Python tool and manages PhraseForge data files directly. Language and script codes are declared in definition files instead of being hardcoded, and the data can be checked for consistency. The same data library is usable from Rust and Python, so scripts can read, translate and write the data.

Over time the tool is meant to verify the consistency of the data; export it to csv, yaml, json, markdown, html and pdf; normalize and deduplicate it when aggregating; and move, merge and delete data between files. More goals are expected later.

## Non-goals

- Parsing legacy `.txt` files. They exist next to the data but are ignored; only `.ff` files are parsed.
- The old selector syntax of the Python tool. `ff-cli` uses subcommands and filters.
