//! Structural scan of a Markdown body: root-level ATX headings and their annotations.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The annotation on a heading line (pack format § 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Annotation {
    None,
    /// Syntactically valid `key=value` pairs, in order.
    Valid(Vec<(String, String)>),
    /// A malformed annotation; the scan already reported it.
    Invalid,
}

/// A root-level ATX heading.
#[derive(Debug, Clone)]
pub(crate) struct Heading {
    pub level: u8,
    /// 1-based line in the file.
    pub line: usize,
    /// Byte offset of the heading line in the body.
    pub start: usize,
    /// Byte offset just after the heading line in the body.
    pub end: usize,
    /// Heading text as Markdown, without `#` markers or a trailing comment.
    pub title: String,
    pub annotation: Annotation,
}

/// Result of scanning a body. `errors` are `(line, message)` structural or annotation errors.
pub(crate) struct Scan {
    pub headings: Vec<Heading>,
    pub structure_errors: Vec<(usize, String)>,
    pub annotation_errors: Vec<(usize, String)>,
}

const RAW_HTML: &str =
    "raw HTML is not allowed (only HTML comments); write `<` in prose as `&lt;` or inside math";

pub(crate) fn line_of(body: &str, first_line: usize, offset: usize) -> usize {
    first_line + body[..offset].matches('\n').count()
}

/// Scans `body`, whose first line is `first_line` in its file.
pub(crate) fn scan(body: &str, first_line: usize) -> Scan {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM;
    let mut result = Scan {
        headings: Vec::new(),
        structure_errors: Vec::new(),
        annotation_errors: Vec::new(),
    };
    let mut depth = 0usize;
    // (level, source range, range of a trailing comment candidate)
    let mut current: Option<(u8, std::ops::Range<usize>, Option<std::ops::Range<usize>>)> = None;

    for (event, range) in Parser::new_ext(body, options).into_offset_iter() {
        if let Some((_, _, trailing)) = current.as_mut() {
            match event {
                Event::End(TagEnd::Heading(_)) if depth == 1 => {
                    let (level, source, trailing) = current.take().expect("heading in progress");
                    depth = 0;
                    finish_heading(body, first_line, level, source, trailing, &mut result);
                    continue;
                }
                Event::InlineHtml(ref html) if html.starts_with("<!--") => {
                    *trailing = Some(range.clone());
                }
                Event::Text(ref text) if text.trim().is_empty() => {}
                _ => *trailing = None,
            }
        }
        match event {
            Event::Start(Tag::Heading { level, .. }) if depth == 0 => {
                current = Some((level as u8, range, None));
                depth += 1;
            }
            Event::Start(Tag::HtmlBlock) => {
                // A comment block runs to the end of the line holding `-->`, so check all of it.
                if let Some(offset) = first_unclaimed(&body[range.clone()]) {
                    result.structure_errors.push((
                        line_of(body, first_line, range.start + offset),
                        RAW_HTML.into(),
                    ));
                }
                depth += 1;
            }
            Event::InlineHtml(ref html) if !html.starts_with("<!--") => {
                result
                    .structure_errors
                    .push((line_of(body, first_line, range.start), RAW_HTML.into()));
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    result
}

fn finish_heading(
    body: &str,
    first_line: usize,
    level: u8,
    source: std::ops::Range<usize>,
    trailing: Option<std::ops::Range<usize>>,
    result: &mut Scan,
) {
    let start = source.start;
    let line = line_of(body, first_line, start);
    let line_end = body[start..].find('\n').map_or(body.len(), |i| start + i);
    let end = (line_end + 1).min(body.len());
    let text = &body[start..line_end];
    let indent = text.len() - text.trim_start_matches(' ').len();
    let hashes = text[indent..].bytes().take_while(|&b| b == b'#').count();
    let is_atx = (1..=6).contains(&hashes)
        && text[indent + hashes..]
            .chars()
            .next()
            .is_none_or(|c| c == ' ' || c == '\t')
        && !body[source].trim_end().contains('\n');
    if !is_atx {
        result.structure_errors.push((
            line,
            "setext headings (underlined with `===` or `---`) are not allowed; use an ATX heading (`#`)".into(),
        ));
        return;
    }
    let content_start = start + indent + hashes;

    let mut content_end = line_end;
    let mut annotation = Annotation::None;
    if let Some(comment) = trailing
        && body[comment.end..line_end].trim().is_empty()
    {
        content_end = comment.start;
        let inner = body[comment.clone()]
            .trim_start_matches("<!--")
            .trim_end_matches("-->");
        match parse_annotation(inner) {
            Some(Ok(pairs)) => annotation = Annotation::Valid(pairs),
            Some(Err(message)) => {
                result.annotation_errors.push((line, message));
                annotation = Annotation::Invalid;
            }
            None => {}
        }
    }

    result.headings.push(Heading {
        level,
        line,
        start,
        end,
        title: heading_title(&body[content_start..content_end]),
        annotation,
    });
}

fn heading_title(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_closing = trimmed.trim_end_matches('#');
    if without_closing.len() < trimmed.len()
        && (without_closing.is_empty() || without_closing.ends_with([' ', '\t']))
    {
        without_closing.trim_end().to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parses an HTML comment's inner text. `None` means it is an author note, not an annotation.
fn parse_annotation(inner: &str) -> Option<Result<Vec<(String, String)>, String>> {
    let first = inner.split_whitespace().next()?;
    let (key, _) = first.split_once('=')?;
    if !is_key(key) {
        return None;
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    for token in inner.split_whitespace() {
        let Some((key, value)) = token.split_once('=') else {
            return Some(Err(format!(
                "annotation token `{token}` is not a `key=value` pair"
            )));
        };
        if !is_key(key) {
            return Some(Err(format!(
                "annotation key `{key}` must be lowercase letters"
            )));
        }
        if value.is_empty()
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Some(Err(format!(
                "annotation value `{value}` for `{key}` must match `[A-Za-z0-9-]+`"
            )));
        }
        if pairs.iter().any(|(k, _)| k == key) {
            return Some(Err(format!(
                "annotation key `{key}` appears more than once"
            )));
        }
        pairs.push((key.to_string(), value.to_string()));
    }
    Some(Ok(pairs))
}

fn is_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase())
}

/// Offset of the first content in `text` that is neither blank nor an HTML comment.
pub(crate) fn first_unclaimed(text: &str) -> Option<usize> {
    let mut offset = 0;
    loop {
        let rest = &text[offset..];
        let trimmed = rest.trim_start();
        offset += rest.len() - trimmed.len();
        if trimmed.is_empty() {
            return None;
        }
        match trimmed
            .strip_prefix("<!--")
            .and_then(|after| after.find("-->"))
        {
            Some(close) => offset += 4 + close + 3,
            None => return Some(offset),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_root_atx_headings_with_annotations_and_notes() {
        let body = "# Title\n\n> # Quoted\n\n## Part `x` <!-- id=q1 -->\n\n## Other <!-- a note -->\n\n### Deep ###\n";
        let scan = scan(body, 5);
        let summary: Vec<_> = scan
            .headings
            .iter()
            .map(|h| (h.level, h.line, h.title.as_str(), h.annotation.clone()))
            .collect();
        assert_eq!(
            summary,
            vec![
                (1, 5, "Title", Annotation::None),
                (
                    2,
                    9,
                    "Part `x`",
                    Annotation::Valid(vec![("id".into(), "q1".into())])
                ),
                (2, 11, "Other", Annotation::None),
                (3, 13, "Deep", Annotation::None),
            ]
        );
        assert!(scan.structure_errors.is_empty());
        assert!(scan.annotation_errors.is_empty());
    }

    #[test]
    fn ignores_headings_in_code_and_math() {
        let body = "# T\n\n```\n# not a heading\n```\n\n$$\nx\n$$\n";
        assert_eq!(scan(body, 1).headings.len(), 1);
    }

    #[test]
    fn reports_setext_and_malformed_annotations() {
        let scan = scan(
            "Title\n=====\n\n## A <!-- id=q1 id=q2 -->\n\n#hash\n---\n",
            1,
        );
        let setext_lines: Vec<_> = scan.structure_errors.iter().map(|e| e.0).collect();
        assert_eq!(setext_lines, [1, 6]);
        assert_eq!(scan.annotation_errors[0].0, 4);
        assert_eq!(scan.headings[0].annotation, Annotation::Invalid);
    }

    #[test]
    fn reports_raw_html_but_not_comments() {
        let body = "# T <!-- note -->\n\nText <b>bold</b> and a < b.\n\n<div>\nblock\n</div>\n\n<!-- a\nblock note -->\n\nInline <!-- a\nnote --> end, <https://example.org>, $a<b$, `<i>`.\n\n```\n<p>code</p>\n```\n\n<!-- c\n--><b>x</b>\n";
        let lines: Vec<_> = scan(body, 1).structure_errors.iter().map(|e| e.0).collect();
        assert_eq!(lines, [3, 3, 5, 20]);
    }

    #[test]
    fn detects_unclaimed_content() {
        assert_eq!(first_unclaimed("\n<!-- note -->\n\n"), None);
        assert_eq!(first_unclaimed("\n<!-- note -->\ntext\n"), Some(15));
        assert_eq!(first_unclaimed("<!-- open\n"), Some(0));
    }
}
