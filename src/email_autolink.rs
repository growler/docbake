//! Email autolinks.
//!
//! The email scanner of rushdown 0.19 accepts any character except a
//! backtick as the first character of the local part, and it needs at
//! least two characters in the local part. Thus `x <ab@b.net>` becomes a
//! link to `mailto:<ab@b.net`, and `<a@b.net>` and `a@b.net` give no link.
//! This module supplies an email scanner that uses the local-part class for
//! all characters of the local part. The GFM linkify parser uses it, and an
//! inline parser for `<address>` uses it before the rushdown autolink parser.
//! The linkify parser does not accept a backtick as the first character, so
//! that `` `a@b.net` `` stays a code span.

use rushdown::ast::{Arena, Link, NodeRef, Text};
use rushdown::parser::{
    parser_extension, AnyInlineParser, Context, GfmOptions, InlineParser, LinkifyOptions,
    NoParserOptions, Parser, ParserExtension, PRIORITY_AUTO_LINK,
};
use rushdown::text::{self, Reader as _, Segment};

/// Maximum length of an email address: 64 bytes of local part, `@`, and a
/// domain of at most 255 bytes.
const EMAIL_SCAN_MAX: usize = 64 + 1 + 255;

fn is_local_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&c)
}

/// Returns the length of the domain label at the start of `buf`: an ASCII
/// letter or digit, then at most 62 letters, digits or hyphens, which end
/// with a letter or digit.
fn scan_label(buf: &[u8]) -> Option<usize> {
    if !buf.first()?.is_ascii_alphanumeric() {
        return None;
    }
    let mut end = 1;
    for (i, &c) in buf.iter().enumerate().take(63).skip(1) {
        if c.is_ascii_alphanumeric() {
            end = i + 1;
        } else if c != b'-' {
            break;
        }
    }
    Some(end)
}

/// Returns the length of the email address at the start of `buf`.
pub(crate) fn scan_email(buf: &[u8]) -> Option<usize> {
    let buf = &buf[..buf.len().min(EMAIL_SCAN_MAX)];
    let local = buf.iter().take_while(|&&c| is_local_char(c)).count();
    if local == 0 || buf.get(local) != Some(&b'@') {
        return None;
    }
    let mut end = local + 1;
    end += scan_label(&buf[end..])?;
    while buf.get(end) == Some(&b'.') {
        match scan_label(&buf[end + 1..]) {
            Some(n) => end += 1 + n,
            None => break,
        }
    }
    Some(end)
}

/// Returns the GFM options with the email scanner of this module.
pub(crate) fn gfm_options() -> GfmOptions {
    GfmOptions {
        linkify: LinkifyOptions {
            email_scanner: Box::new(|buf: &[u8]| match buf.first() {
                Some(b'`') => None,
                _ => scan_email(buf),
            }),
            ..Default::default()
        },
    }
}

/// Parses `<address>` email autolinks.
#[derive(Debug)]
struct EmailAutoLinkParser;

impl InlineParser for EmailAutoLinkParser {
    fn trigger(&self) -> &[u8] {
        b"<"
    }

    fn parse(
        &self,
        arena: &mut Arena,
        _parent_ref: NodeRef,
        reader: &mut text::BlockReader,
        _ctx: &mut Context,
    ) -> Option<NodeRef> {
        let (line, segment) = reader.peek_line_bytes()?;
        let p = scan_email(&line[1..])?;
        if line.get(p + 1) != Some(&b'>') {
            return None;
        }
        // SAFETY: the address has only ASCII bytes.
        let addr = unsafe { core::str::from_utf8_unchecked(&line[1..p + 1]) };
        let dest = format!("mailto:{addr}");
        let addr_seg: Segment = (segment.start() + 1, segment.start() + p + 1).into();
        let seg: Segment = (segment.start(), segment.start() + p + 2).into();
        reader.advance(p + 2);
        let node_ref = arena.new_node(Link::auto(dest, seg));
        let text_ref = arena.new_node(Text::new(addr_seg));
        node_ref.append_child(arena, text_ref);
        Some(node_ref)
    }
}

impl From<EmailAutoLinkParser> for AnyInlineParser {
    fn from(p: EmailAutoLinkParser) -> Self {
        AnyInlineParser::Extension(Box::new(p))
    }
}

/// Returns a parser extension that parses `<address>` email autolinks.
pub(crate) fn email_autolink_parser_extension() -> impl ParserExtension {
    parser_extension(|p: &mut Parser| {
        p.add_inline_parser(
            || EmailAutoLinkParser,
            NoParserOptions,
            PRIORITY_AUTO_LINK - 1,
        );
    })
}

// Tests {{{

#[cfg(test)]
mod tests {
    use rushdown::renderer::{self, html};

    fn render_html(source: &str) -> String {
        let parser = crate::markdown::markdown_parser();
        let (arena, doc_ref) = parser.parse(source, rushdown::parser::ParseOptions::default());
        let renderer = html::Renderer::with_options(html::Options::default());
        let mut output = String::new();
        renderer
            .render(
                &mut output,
                source,
                &arena,
                doc_ref,
                renderer::RenderOptions::default(),
            )
            .unwrap();
        output
    }

    #[test]
    fn angle_bracket_email_after_space() {
        assert_eq!(
            render_html("x <ab@b.net> y\n"),
            "<p>x <a href=\"mailto:ab@b.net\">ab@b.net</a> y</p>\n"
        );
    }

    #[test]
    fn angle_bracket_email_with_one_char_local_part() {
        assert_eq!(
            render_html("<a@b.net>\n"),
            "<p><a href=\"mailto:a@b.net\">a@b.net</a></p>\n"
        );
    }

    #[test]
    fn bare_email_with_one_char_local_part() {
        assert_eq!(
            render_html("x a@b.net y\n"),
            "<p>x <a href=\"mailto:a@b.net\">a@b.net</a> y</p>\n"
        );
    }

    #[test]
    fn email_in_code_span() {
        assert_eq!(
            render_html("x `a@b.net` y\n"),
            "<p>x <code>a@b.net</code> y</p>\n"
        );
    }

    #[test]
    fn bare_email_at_line_start() {
        assert_eq!(
            render_html("ab@b.net y\n"),
            "<p><a href=\"mailto:ab@b.net\">ab@b.net</a> y</p>\n"
        );
    }
}

// }}} Tests
