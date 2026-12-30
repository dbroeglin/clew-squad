//! Front-matter splitting and YAML parsing with line numbers.

use serde::de::DeserializeOwned;

/// A Markdown item split into its front matter and body.
pub(crate) struct Document<'a> {
    pub yaml: &'a str,
    /// Line of the first YAML line in the file (1-based).
    pub yaml_line: usize,
    pub body: &'a str,
    /// Line of the first body line in the file (1-based).
    pub body_line: usize,
}

/// Splits `---` front matter from the body. Errors carry a 1-based line.
pub(crate) fn split(text: &str) -> Result<Document<'_>, (usize, String)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut offset = 0;
    let mut yaml_start = None;
    for (index, raw) in text.split_inclusive('\n').enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
        let next = offset + raw.len();
        match yaml_start {
            None if line == "---" => yaml_start = Some(next),
            None => {
                return Err((
                    1,
                    "the file must start with a `---` front-matter block".into(),
                ));
            }
            Some(start) if line == "---" => {
                return Ok(Document {
                    yaml: &text[start..offset],
                    yaml_line: 2,
                    body: &text[next..],
                    body_line: index + 2,
                });
            }
            Some(_) => {}
        }
        offset = next;
    }
    match yaml_start {
        None => Err((
            1,
            "the file must start with a `---` front-matter block".into(),
        )),
        Some(_) => Err((1, "the front matter is not closed by a `---` line".into())),
    }
}

/// Parses YAML whose first line is `first_line` in its file. Errors carry a 1-based line.
pub(crate) fn parse<T: DeserializeOwned>(
    yaml: &str,
    first_line: usize,
) -> Result<T, (usize, String)> {
    serde_yaml_ng::from_str(yaml).map_err(|error| {
        let line = error
            .location()
            .map_or(first_line, |location| first_line + location.line() - 1);
        let mut message = error.to_string();
        if let Some(at) = message.rfind(" at line ") {
            message.truncate(at);
        }
        (line, message)
    })
}

/// Line of the top-level `key:` in `yaml`, or `first_line` if it is not found.
pub(crate) fn key_line(yaml: &str, first_line: usize, key: &str) -> usize {
    yaml.lines()
        .position(|line| {
            line.strip_prefix(key)
                .is_some_and(|rest| rest.trim_start().starts_with(':'))
        })
        .map_or(first_line, |index| first_line + index)
}

/// Line of the list entry whose `id:` is `id` in `yaml`, or `first_line` if it is not found.
pub(crate) fn entry_line(yaml: &str, first_line: usize, id: &str) -> usize {
    yaml.lines()
        .position(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix('-').unwrap_or(line).trim_start();
            line.strip_prefix("id")
                .and_then(|rest| rest.trim_start().strip_prefix(':'))
                .is_some_and(|value| value.trim().trim_matches(['\'', '"']) == id)
        })
        .map_or(first_line, |index| first_line + index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_front_matter_and_counts_lines() {
        let doc = split("---\nid: a\n---\n# Title\n").unwrap();
        assert_eq!(doc.yaml, "id: a\n");
        assert_eq!(doc.yaml_line, 2);
        assert_eq!(doc.body, "# Title\n");
        assert_eq!(doc.body_line, 4);
    }

    #[test]
    fn rejects_missing_or_unclosed_front_matter() {
        assert!(split("# Title\n").is_err());
        assert!(split("---\nid: a\n# Title\n").is_err());
    }

    #[test]
    fn finds_key_and_entry_lines() {
        let yaml = "skills:\n  - id: a\n    label: A\n  - id: 'b'\n";
        assert_eq!(key_line(yaml, 2, "skills"), 2);
        assert_eq!(entry_line(yaml, 1, "a"), 2);
        assert_eq!(entry_line(yaml, 1, "b"), 4);
    }
}
