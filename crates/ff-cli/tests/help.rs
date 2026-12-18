//! Pins the wording of `--help` where it explains how the arguments fit together.

use std::process::Command;

fn help_of(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_ff"))
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "ff {args:?} --help failed: {output:?}"
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn top_level_about_names_what_the_tool_does() {
    let help = help_of(&[]);

    assert!(help.starts_with("List, check, export to CSV and edit PhraseForge data files\n"));
    assert!(!help.contains("Inspect"));
}

#[test]
fn export_explains_leaving_out_the_document() {
    let help = help_of(&["export"]);

    assert!(
        help.contains("leave it out to export ALL documents of the TYPE that match the filters")
    );
    assert!(help.contains("which needs -o DIR/"));
    assert!(help.contains("Document type; comes first: ff export TYPE [DOCUMENT]"));
}

#[test]
fn edit_shows_the_document_as_required() {
    let help = help_of(&["edit"]);

    assert!(
        help.contains("ff edit [OPTIONS] <vocabulary|text|dialog|model|inflection> <DOCUMENT>")
    );
    assert!(help.contains("Document id (required; same as --document)"));
    assert!(help.contains("Document type; comes first: ff edit TYPE DOCUMENT"));
}

#[test]
fn completions_describes_the_shell_argument() {
    let help = help_of(&["completions"]);

    assert!(help.contains("Shell to print the script for: bash or powershell"));
}
