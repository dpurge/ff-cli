use crate::model::{HeaderLines, LangScriptLines};

const DATA_KEY: &str = "data";
const TRANSLATION_KEY: &str = "translation";
const LANGUAGE_PREFIX: &str = "language:";
const SCRIPT_PREFIX: &str = "script:";

/// The top-level block a line of the header belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    Data,
    Translation,
    Other,
}

/// Finds the lines of `language:` and `script:` inside the `data:` and `translation:` blocks of
/// header text (BOM already removed). A text scan is enough because the header was already parsed
/// as YAML; it only has to tell the two blocks apart.
pub fn scan_header_lines(header_text: &str) -> HeaderLines {
    let mut found = HeaderLines::default();
    let mut block = Block::Other;
    for (index, line) in header_text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let content = line.trim();
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            if let Some(lines) = lines_of(&mut found, block) {
                record_field(lines, content, number);
            }
        } else {
            block = block_started_by(content);
            if let Some(lines) = lines_of(&mut found, block) {
                // Flow style (`data: {language: a, script: b}`) has no lines of its own.
                *lines = LangScriptLines {
                    language: Some(number),
                    script: Some(number),
                };
            }
        }
    }
    found
}

fn lines_of(found: &mut HeaderLines, block: Block) -> Option<&mut LangScriptLines> {
    match block {
        Block::Data => Some(&mut found.data),
        Block::Translation => Some(&mut found.translation),
        Block::Other => None,
    }
}

fn block_started_by(top_level_line: &str) -> Block {
    let key = top_level_line
        .split_once(':')
        .map_or(top_level_line, |(key, _)| key.trim_end());
    match key {
        DATA_KEY => Block::Data,
        TRANSLATION_KEY => Block::Translation,
        _ => Block::Other,
    }
}

fn record_field(lines: &mut LangScriptLines, content: &str, number: u32) {
    if content.starts_with(LANGUAGE_PREFIX) {
        lines.language = Some(number);
    } else if content.starts_with(SCRIPT_PREFIX) {
        lines.script = Some(number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(language: u32, script: u32) -> LangScriptLines {
        LangScriptLines {
            language: Some(language),
            script: Some(script),
        }
    }

    const HEADER: &str = "document: demo\ntype: vocabulary\ndata:\n  language: heb\n  script: hebr\ntranslation:\n  language: eng\n  script: latn\n";

    #[test]
    fn finds_each_field_in_its_own_block() {
        let found = scan_header_lines(HEADER);
        assert_eq!(found.data, lines(4, 5));
        assert_eq!(found.translation, lines(7, 8));
    }

    #[test]
    fn order_of_blocks_and_fields_does_not_matter() {
        let text = "translation:\n  script: latn\n  language: eng\ndata:\n  script: hebr\n  language: heb\n";
        let found = scan_header_lines(text);
        assert_eq!(found.translation, lines(3, 2));
        assert_eq!(found.data, lines(6, 5));
    }

    #[test]
    fn crlf_endings_give_the_same_lines() {
        let found = scan_header_lines(&HEADER.replace('\n', "\r\n"));
        assert_eq!(found.data, lines(4, 5));
        assert_eq!(found.translation, lines(7, 8));
    }

    #[test]
    fn document_without_translation_has_no_translation_lines() {
        let found = scan_header_lines("data:\n  language: a\n  script: b\n");
        assert_eq!(found.translation, LangScriptLines::default());
    }

    #[test]
    fn fields_of_other_blocks_and_comments_are_ignored() {
        let text = "description: |\n  language: not-this\ndata:\n  # language: nor-this\n  language: a\n  script: b\n";
        let found = scan_header_lines(text);
        assert_eq!(found.data, lines(5, 6));
    }

    #[test]
    fn flow_style_falls_back_to_the_line_of_the_block() {
        let found = scan_header_lines("type: text\ndata: {language: a, script: b}\n");
        assert_eq!(found.data, lines(2, 2));
    }
}
