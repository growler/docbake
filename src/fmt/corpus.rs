//! Markdown inputs for the format check.
//!
//! Each case is an input of a test of the formatter or of its paragraph and
//! table scanners, byte for byte. A case for a time test has a short input.
//! When a test compares the first format output with an expected text, that
//! text is a case too, in a group with the name `<name>, formatted`.

use std::collections::HashMap;

use anyhow::Result;

use crate::fmt::check::{check_format, Problem};

/// The expected result of a case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Expect {
    /// The output is the same document, and a second format gives the same
    /// text.
    Same,
    /// The format gives an error and no output. The error text contains
    /// this text.
    Error(&'static str),
    /// The case does not run, because the parser has a defect. The text is
    /// the reason.
    Skip(&'static str),
}

/// One input and its expected result.
#[derive(Debug)]
pub(crate) struct Case {
    pub(crate) name: String,
    pub(crate) input: String,
    pub(crate) expect: Expect,
}

/// Collects cases. An input that is already in the corpus is not added again.
/// Its expected result must be the same.
#[derive(Default)]
struct Corpus {
    cases: Vec<Case>,
    inputs: HashMap<String, Expect>,
}

impl Corpus {
    /// Adds one case for each input. With more than one input, each case
    /// name is `name` followed by ` #1`, ` #2`, and so on. The number is the
    /// position in `inputs`, also when an input before it is not added.
    fn add<S: Into<String>>(
        &mut self,
        name: &str,
        expect: Expect,
        inputs: impl IntoIterator<Item = S>,
    ) {
        let inputs: Vec<String> = inputs.into_iter().map(Into::into).collect();
        let numbered = inputs.len() > 1;
        for (index, input) in inputs.into_iter().enumerate() {
            if let Some(&known) = self.inputs.get(&input) {
                assert_eq!(known, expect, "{name}: {input:?}");
                continue;
            }
            self.inputs.insert(input.clone(), expect);
            let name = if numbered {
                format!("{name} #{}", index + 1)
            } else {
                name.to_string()
            };
            self.cases.push(Case {
                name,
                input,
                expect,
            });
        }
    }

    fn same<S: Into<String>>(&mut self, name: &str, inputs: impl IntoIterator<Item = S>) {
        self.add(name, Expect::Same, inputs);
    }

    fn error<S: Into<String>>(
        &mut self,
        name: &str,
        message: &'static str,
        inputs: impl IntoIterator<Item = S>,
    ) {
        self.add(name, Expect::Error(message), inputs);
    }

    /// Adds the expected first outputs of the inputs of group `name`.
    fn formatted<S: Into<String>>(&mut self, name: &str, outputs: impl IntoIterator<Item = S>) {
        self.same(&format!("{name}, formatted"), outputs);
    }

    /// Adds each input of `pairs` to group `name`, and each expected first
    /// output with `formatted`.
    fn pairs<S: Into<String>, T: Into<String>>(
        &mut self,
        name: &str,
        pairs: impl IntoIterator<Item = (S, T)>,
    ) {
        let (inputs, outputs): (Vec<String>, Vec<String>) = pairs
            .into_iter()
            .map(|(input, output)| (input.into(), output.into()))
            .unzip();
        self.same(name, inputs);
        self.formatted(name, outputs);
    }
}

const UNICODE_SPACES: [char; 3] = ['\u{a0}', '\u{202f}', '\u{2009}'];

/// Returns `n` times `a`.
fn a(n: usize) -> String {
    "a".repeat(n)
}

/// Returns `n` times `word`, with one space between.
fn words(n: usize) -> String {
    vec!["word"; n].join(" ")
}

/// Returns `src` as the content of a list item and of a block quote.
fn in_containers(src: &str) -> [String; 2] {
    let item = src
        .lines()
        .enumerate()
        .map(|(index, line)| match (index, line) {
            (0, _) => format!("- {line}\n"),
            (_, "") => "\n".to_string(),
            _ => format!("  {line}\n"),
        })
        .collect();
    let quote = src
        .lines()
        .map(|line| match line {
            "" => ">\n".to_string(),
            _ => format!("> {line}\n"),
        })
        .collect();
    [item, quote]
}

/// Returns `src`, then `src` in a list item and in a block quote.
fn with_containers(src: &str) -> [String; 3] {
    let [item, quote] = in_containers(src);
    [src.to_string(), item, quote]
}

/// Returns each pair at the top level, in a list item, and in a block quote.
fn pairs_in_containers<S: AsRef<str>, T: AsRef<str>>(
    pairs: impl IntoIterator<Item = (S, T)>,
) -> Vec<(String, String)> {
    pairs
        .into_iter()
        .flat_map(|(input, output)| {
            with_containers(input.as_ref())
                .into_iter()
                .zip(with_containers(output.as_ref()))
        })
        .collect()
}

/// Returns all cases.
pub(crate) fn cases() -> Vec<Case> {
    let mut c = Corpus::default();
    block_cases(&mut c);
    wrap_cases(&mut c);
    footnote_cases(&mut c);
    inline_cases(&mut c);
    unicode_space_cases(&mut c);
    value_cases(&mut c);
    attribute_cases(&mut c);
    raw_html_cases(&mut c);
    late_block_cases(&mut c);
    paragraph_scan_cases(&mut c);
    table_cases(&mut c);
    table_rule_cases(&mut c);
    command_cases(&mut c);
    graph_output_cases(&mut c);
    c.cases
}

fn block_cases(c: &mut Corpus) {
    c.same(
        "30 words with trailing spaces and no line end",
        ["word ".repeat(30)],
    );
    c.same(
        "pipe table with a right-aligned column",
        ["| A | Long value |\n|---|---:|\n|1|2|\n"],
    );
    c.same(
        "pipe table without edge pipes",
        ["A | Long value\n---|---:\n1|2\n"],
    );
    c.same(
        "pipe table without edge pipes, left and right alignment",
        ["Item | Cost\n:-------|----:\nSRV-001 | 100\nSRV-002 | 200\n"],
    );
    c.same(
        "tight task list",
        ["- [x] Done\n- [ ] Pending\n- [ ] Next\n"],
    );
    c.same(
        "loose task list",
        ["- [x] Done\n\n- [ ] Pending\n\n- [ ] Next\n"],
    );
    c.same(
        "bullet list with asterisks",
        ["* Item 1\n* Item 2\n* Item 3\n"],
    );
    c.same("task list with plus signs", ["+ [x] Done\n+ [ ] Pending\n"]);
    c.same(
        "nested ordered list with the same number on each item",
        ["1) Item 1\n   1) Item 1.1\n   1) Item 1.2\n1) Item 2\n"],
    );
    c.same(
        "ordered list that starts at 0",
        ["0. zero\n1. one\n2. two\n"],
    );
    c.same(
        "two definitions with a colon and two spaces",
        ["Term\n:  Definition\n\nTerm\n:  Definition\n"],
    );
    c.same(
        "definition with two terms",
        [
            "Apple\nPear\n: A fruit.\n",
            "Apple\nPear\n\n: A fruit.\n\nPlum\n\n: Another.\n",
        ],
    );
    c.same(
        "task item with a later block",
        [
            "- [ ] task\n\n  More text.\n",
            "- [x] done\n\n  More text.\n",
            "- [ ] task\n  - [x] nested\n",
            "1. [ ] one\n2. [x] two\n",
            "1. [ ] task\n\n   More text.\n",
        ],
    );
    c.same(
        "loose definition with indented fenced code",
        ["Term\n\n:  Definition\n\n    ```\n    code example\n    ```\n"],
    );
    c.same(
        "front matter with trailing spaces and a long paragraph",
        ["---\ntitle:  Test  \n---\nSome paragraph with enough text to require line wrapping and trimming.\n"],
    );
    c.error(
        "first line of only dashes",
        "exactly `---`",
        [
            "-\nfoo\n",
            "-\n- b\n\nMore text.\n",
            "-\n",
            "  -  \nfoo\n",
            "---\n\ntext\n",
            "---\ntitle: x\n\nmore\n",
            "----\ntitle: x\n----\nmore\n",
            "----\r\ntitle: x\r\n----\r\nmore\r\n",
            "-----------\n  Head\n-----------\nrow\n-----------\n",
        ],
    );
    c.same(
        "front matter and a dash thematic break",
        [
            "---\na: 1\n---\n---\n\ntext\n",
            "---\na: 1\n---\n----\n\ntext\n",
        ],
    );
    c.pairs(
        "thematic break at the start",
        [
            ("***\n\nfoo\n", "***\n\nfoo\n"),
            ("\n---\n\nfoo\n", "***\n\nfoo\n"),
            ("___\n\nfoo\n", "***\n\nfoo\n"),
            ("***", "***\n"),
        ],
    );
    c.same(
        "long paragraph that starts with three dashes and a space",
        [format!("--- {}\n", a(90))],
    );
    c.same(
        "tilde fence with info and attributes",
        ["~~~rust {.example}\nfn main() {}\n~~~\n"],
    );
    c.same(
        "backslash hard breaks and escapes",
        ["\\*not italic\\*\\\n\\# not a heading\\\n\\[not a link\\]\n"],
    );
    c.same(
        "two-space hard breaks",
        ["line one  \nline two  \nline three\n"],
    );
    c.same(
        "reference and shortcut links",
        ["See [RFC 7763][rfc]. Also see [Builder].\n\n[rfc]: https://example.com\n[Builder]: builder/index.md\n"],
    );
    c.same(
        "URL and email autolinks",
        ["<https://example.com>\n<someone@somewhere.net>\n"],
    );
    c.same(
        "angle-bracket destinations with spaces",
        [concat!(
            "[Architecture](<../../assets/High Level Design.drawio>)\n\n",
            "![Architecture](<../../assets/High Level Design.drawio>)\n",
        )],
    );
    c.same(
        "fenced div with a space after the fence",
        ["::: important\nText\n:::\n"],
    );
    c.same(
        "fenced div with a longer closing fence",
        [":::: {.confluence}\nText\n\n:::::\n"],
    );
    c.same(
        "two fenced divs with two empty lines between",
        [concat!(
            ":::alpha\n",
            "One\n",
            ":::\n",
            "\n",
            "\n",
            ":::beta\n",
            "Two\n",
            ":::\n",
        )],
    );
    c.same(
        "nested fenced div right after a paragraph line",
        [concat!(
            ":::: {.confluence}\n",
            "This is text\n",
            ":::warning\n",
            "Warning\n",
            ":::\n",
            ":::::::::::::::::::::::::::::::::::::::::\n",
        )],
    );
    c.same(
        "lowercase table caption",
        ["table: Example\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n"],
    );
    c.same(
        "include block with headings",
        [":::include\n## [One](one.md)\n## [Two](two.md)\n:::\n"],
    );
    c.same(
        "long tight list item",
        [concat!(
            "- This is a very long tight list item that should still wrap according to the paragraph width ",
            "without turning into a loose list item or collapsing into one overlong line.\n",
            "- Second item\n"
        )],
    );
    c.same(
        "long definition with a colon and two spaces",
        [concat!(
            "`lang`\n",
            ":  The document language in RFC 5646 format, with a description that is long ",
            "enough to wrap to the next line by the line length rule of the formatter.\n"
        )],
    );
    c.same(
        "padded code span with punctuation",
        ["`` \\ ` * _ { } [ ] ( ) # + - . ! | ~ ``\n"],
    );
    c.same(
        "code span with space runs",
        ["The separator line `+              +    +` shows that.\n"],
    );
    c.same(
        "code span with space runs at the wrap column",
        [concat!(
            "This paragraph has words before the code span to push it over ",
            "the limit: `+              +    +` and more words after it.\n",
        )],
    );
    c.same(
        "image alt text with a soft break",
        [concat!(
            "![Una persona en las\n",
            "montañas](../../assets/illustration-small.png){height=\"3cm\"}\n",
        )],
    );
    c.same(
        "tilde fence in a loose list item",
        ["* Item 1\n\n* Item 2\n\n  ~~~\n  code\n  ~~~\n\n* Item 3\n"],
    );
    c.same(
        "tilde fence on a definition marker line",
        [concat!(
            "`project/index.md`\n\n",
            ":  ~~~markdown\n",
            "   # System purpose\n\n",
            "     :::include\n",
            "   # [HLD](hld/index.md)\n",
            "   :::\n",
            "   ~~~\n",
        )],
    );
    c.same(
        "fenced code with a 4-space indent in a list item",
        ["- Point\n\n    ~~~\n  code\n    ~~~\n"],
    );
    c.same(
        "wrapped definition with a colon and three spaces",
        [concat!(
            "Orange\n",
            ":   A fruit of evergreen trees of the genus Citrus. The fruit has an orange skin\n",
            "    and a round shape.\n",
        )],
    );
    c.same(
        "indented code after a definition paragraph",
        [
            ":ru-RU\n:   Some text\n\n        verbatim\n",
            "Term\n:  Text\n\n       code\n",
            "Term\n:   Text\n\n          extra\n        base\n",
            "Term\n:   Text\n\n        code\n\n    After.\n",
            "Term\n:   One\n\n    Two\n\n        code\n",
            "> Term\n> :   Text\n>\n>         code\n",
            "Term\n:   First\n\nTerm2\n: Second\n\n      code\n",
            "Term\n:   First\n:  Second\n\n       code\n",
            "- Term\n  :   Text\n\n          code\n",
            "Term\n:        Text\n\n          code\n",
            "Term\n:       Text\n\n            code\n",
        ],
    );
    c.same(
        "long definition and indented code",
        [concat!(
            "Term\n",
            ":   The formatter wraps this long line of words at the line width, ",
            "and the code block that follows the paragraph keeps its own indent ",
            "after each run.\n\n",
            "        verbatim\n",
        )],
    );
    let name = "definition list in a list item";
    c.same(
        name,
        [
            "- Item\n\n  Term\n  :   Text\n",
            "- Item\n\n  Term\n  :   Text\n- Next\n",
            "1. Item\n\n   Term\n   :   Text\n",
            "- Item\n  - sub\n\n  Term\n  :   Text\n",
            "- > q\n\n  Term\n  :   Text\n",
            "- # H\n  Term\n  :   Text\n",
        ],
    );
    c.formatted(name, ["- # H\n\n  Term\n  :   Text\n"]);
    c.same(
        "definition that starts with indented code",
        [
            "Term\n:         code\n",
            "Term\n:           code\n",
            "Term\n:         code\n          more\n",
            "Term\n:         code\n\n      Para\n",
            "> Term\n> :         code\n",
        ],
    );
    c.pairs(
        "empty definition marker line and indented code",
        [("Term\n:   \n        code\n", "Term\n:         code\n")],
    );
    c.pairs(
        "definition marker with a tab",
        [
            ("Term\n:\tText\n\n\tpara\n", "Term\n:   Text\n\n    para\n"),
            (
                "Term\n:\tText\n\n\t    code\n",
                "Term\n:   Text\n\n        code\n",
            ),
            ("Term\n: \tText\n", "Term\n:   Text\n"),
            ("Term\n:\t\tText\n", "Term\n:       Text\n"),
            (
                "> Term\n> :\tText\n>\n>     para\n",
                "> Term\n> :   Text\n>\n>     para\n",
            ),
        ],
    );
    c.same(
        "later block of a definition in a block quote",
        [
            "> Term\n> :   Text\n>\n>     Para two\n",
            "> Term\n> :   Text\n>\n>     - item\n",
            "> Term\n> :   Text\n>\n>     > quote\n",
            "> - Term\n>   :   Text\n>\n>       Para two\n",
        ],
    );
    c.same(
        "footnote definition with block content",
        [concat!(
            "Text with a footnote[^fn2].\n\n",
            "[^fn2]:\n",
            "    This is a footnote with more than one paragraph.\n\n",
            "    Indent each paragraph with four spaces.\n",
        )],
    );
    c.same(
        "footnote-like line in fenced code",
        ["```markdown\n[^fake]: not a footnote definition\n```\n"],
    );
    c.same(
        "admonition in a list item and a block quote",
        [
            "- Item\n\n  :::note\n  Text.\n  :::\n\n- Next\n",
            "> :::warning\n> Text.\n> :::\n>\n> After.\n",
        ],
    );
    c.same(
        "reference link text on two lines in a container",
        [
            "Term\n: Some words before a [reference link text that is\n  broken][label] here.\n\n[label]: https://example.com\n",
            "- Some words before a [reference link text that is\n  broken][label] here.\n\n[label]: https://example.com\n",
            "> Some words before a [reference link text that is\n> broken][label] here.\n\n[label]: https://example.com\n",
        ],
    );
    c.same(
        "hard break or quote marker in reference link text",
        [
            "- A [text\\\n  broken][label] here.\n\n[label]: https://example.com\n",
            "> A [text  \n> broken][label] here.\n\n[label]: https://example.com\n",
            "> A [text\n>     > b][label] here.\n\n[label]: https://example.com\n",
        ],
    );
    c.same(
        "admonition in a list item and a footnote",
        [
            "- Item\n\n  :::note\n  Text.\n  :::\n\n- Next\n",
            "Text.[^1]\n\n[^1]: Note.\n\n    :::note\n    Body.\n    :::\n",
        ],
    );
    let marker = "@@FMT_PRESERVE_BLANK_RUN@@";
    c.same(
        "text with an at-sign marker word",
        [format!("> {marker}\n\n```\n> {marker}\n  {marker}\n```\n")],
    );
}

fn wrap_cases(c: &mut Corpus) {
    c.same(
        "code span with a list marker at the wrap column",
        ["-", "+"].map(|marker| format!("{} `a {marker} b` tail.\n", a(76))),
    );
    let markers = [
        "-", "+", "*", "#", ">", "1.", "1)", "2.", "```", "~~~", "<div>", "</DIV>", "<p/>",
        "<script>", "<!--", "<?php", ":", ":::", "::::",
    ]
    .into_iter()
    .chain(["<div class=\"x\">", "<pre class=\"x\">", "</div >"]);
    c.same(
        "block-start word at the wrap column",
        markers.map(|marker| format!("{} {marker} x y.\n", a(79))),
    );
    let prefix = a(79);
    c.pairs(
        "inline HTML word at the wrap column",
        ["<length>", "<https://example.com>", "<span>", "<divx>"].map(|word| {
            (
                format!("{prefix} {word} x\n"),
                format!("{prefix}\n{word} x\n"),
            )
        }),
    );
    c.same(
        "block-start word as the last word",
        ["-", "---", "===", "***", "|---|---|", ":::"]
            .map(|marker| format!("{} {marker}\n", a(79))),
    );

    let a72 = a(72);
    let a75 = a(75);
    let a76 = a(76);
    let a77 = a(77);
    let contained = in_containers(&format!("{a75} ::: more\n"))
        .into_iter()
        .zip(in_containers(&format!("{a75} :::\nmore\n")));
    c.pairs(
        "fenced div fence word at the wrap column",
        [
            (format!("{a77} ::: more\n"), format!("{a77} :::\nmore\n")),
            (format!("{a77} :::foo\n"), format!("{a77} :::foo\n")),
            (format!("{a76} :::: more\n"), format!("{a76} ::::\nmore\n")),
            (
                format!("{a77} ::: {{.x}}\n"),
                format!("{a77} :::\n{{.x}}\n"),
            ),
            (
                format!("::: note\n\n{a77} :::\n\n:::\n"),
                format!("::: note\n{a77} :::\n:::\n"),
            ),
            (
                format!("x[^x]\n\n[^x]: {a72} ::: more\n"),
                format!("x[^x]\n\n[^x]: {a72} :::\n    more\n"),
            ),
            (
                format!(":::: outer\n::: inner\n{a77} ::: more\n:::\n::::\n"),
                format!(":::: outer\n::: inner\n{a77} :::\nmore\n:::\n::::\n"),
            ),
        ]
        .into_iter()
        .chain(contained),
    );

    let mut inputs = Vec::new();
    for word in ["a\\", "a\\\\\\", "\\"] {
        for n in 66..=80 {
            let before = a(n);
            inputs.extend([
                format!("{before} {word} b more words\n"),
                format!("- {before} {word} b more words\n"),
                format!("> {before} {word} b more words\n"),
                format!(":::note\n{before} {word} b more words\n:::\n"),
                format!("Text[^1].\n\n[^1]: {before} {word} b more words\n"),
                format!("Term\n:   {before} {word} b more words\n"),
            ]);
        }
    }
    c.same("word with a trailing backslash at the wrap column", inputs);

    let short = ["a"; 120].join(" ");
    c.same(
        "120 short words in a container",
        [
            format!("{short}\n"),
            format!(":::note\n{short}\n:::\n"),
            format!("- {short}\n- x\n"),
            format!("- {short}\n\n- x\n"),
            format!("> {short}\n"),
            format!("Term\n:  {short}\n"),
            format!("10. {short}\n"),
            format!("- x\n  - {short}\n"),
            format!("> > {short}\n"),
            format!("> - {short}\n"),
            format!("- [ ] {short}\n"),
            format!("Text[^1].\n\n[^1]: {short}\n"),
            format!("Text[^long-label].\n\n[^long-label]: {short}\n"),
            format!("Term\n:  x\n\n   {short}\n"),
            format!("- x\n\n  {short}\n"),
            format!("Text[^1].\n\n[^1]:\n    {short}\n"),
        ],
    );
    c.same(
        "40 words in 45 nested block quotes",
        [format!("{}{}\n", "> ".repeat(45), words(40))],
    );
}

fn footnote_cases(c: &mut Corpus) {
    c.same(
        "footnote label word in a paragraph",
        [format!("{} [^z]: tail\n", words(16))],
    );
    c.same(
        "footnote label word in a list item",
        [format!("- {} [^z]: tail\n", words(15))],
    );
    let a76 = a(76);
    c.pairs(
        "footnote label word with text after the colon at the wrap column",
        [(
            format!("{a76} [^x]:foo more\n\n[^x]: note\n"),
            format!("{a76} [^x]:foo\nmore\n\n[^x]: note\n"),
        )],
    );
    c.same(
        "HTML block on a footnote marker line",
        [
            "Text[^1].\n\n[^1]: <div> x\n",
            "Text[^1].\n\n[^1]:   <div> x\n",
            "Text[^1].\n\n[^1]: <div>\n    x\n    </div>\n",
            "Text[^1].\n\n[^1]: <!-- c -->\n",
            "Text[^1].\n\n[^1]: <script>\n    var a;\n    </script>\n",
            "Text[^1].\n\n[^1]: <?x ?>\n",
            "Text[^1].\n\n[^1]:\n    <div> x\n",
        ],
    );
    c.pairs(
        "HTML block right after the footnote colon",
        [(
            "Text[^1].\n\n[^1]:<div> x\n",
            "Text[^1].\n\n[^1]: <div> x\n",
        )],
    );
    c.same(
        "indented code on a footnote marker line",
        [
            "Text[^1].\n\n[^1]:    <div> x\n",
            "Text[^1].\n\n[^1]:     code\n",
            "Text[^1].\n\n[^1]:     code\n        more\n",
        ],
    );
    c.pairs(
        "tab-indented code on a footnote marker line",
        [(
            "Text[^1].\n\n[^1]:\t\tcode\n",
            "Text[^1].\n\n[^1]:       code\n",
        )],
    );
    let name = "HTML block in a list item";
    c.same(name, ["- <div> x\n", "1. <div> x\n", "-   <div> x\n"]);
    c.formatted(name, ["- <div> x\n"]);
    c.same(
        "HTML block in a block quote",
        ["> <div> x\n", ">  <div> x\n", ">   <div> x\n"],
    );
    c.same(
        "footnote with an HTML block in a container",
        [
            "- Text[^1].\n\n  [^1]: <div> x\n",
            "> Text[^1].\n>\n> [^1]: <div> x\n",
        ],
    );
    c.pairs(
        "fenced code on a footnote marker line",
        pairs_in_containers([
            (
                "Text[^1].\n\n[^1]: ```python\n    def f():\n        return 1\n    ```\n",
                "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n       return 1\n    ```\n",
            ),
            (
                "Text[^1].\n\n[^1]: ~~~python\n    def f():\n        return 1\n    ~~~\n",
                "Text[^1].\n\n[^1]:\n    ~~~python\n    def f():\n       return 1\n    ~~~\n",
            ),
            (
                "Text[^1].\n\n[^1]:```python\n    def f():\n        return 1\n    ```\n",
                "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n        return 1\n    ```\n",
            ),
            (
                "Text[^1].\n\n[^1]: ```mermaid\n    graph TD\n        A --> B\n    ```\n",
                "Text[^1].\n\n[^1]:\n    ```mermaid\n    graph TD\n       A --> B\n    ```\n",
            ),
        ]),
    );
    c.pairs(
        "list on a footnote marker line",
        pairs_in_containers([
            (
                "Text[^1].\n\n[^1]: - a\n       - nested\n",
                "Text[^1].\n\n[^1]:\n    - a\n      - nested\n",
            ),
            (
                "Text[^1].\n\n[^1]: - a\n\n       b\n",
                "Text[^1].\n\n[^1]:\n    - a\n\n      b\n",
            ),
            (
                "Text[^1].\n\n[^1]: 1. a\n\n        b\n",
                "Text[^1].\n\n[^1]:\n    1. a\n\n       b\n",
            ),
        ]),
    );
    c.same(
        "list with an empty first item on a footnote marker line",
        ["Text[^1].\n\n[^1]: -\n\n    - b\n"],
    );
    c.pairs(
        "fenced div on a footnote marker line",
        pairs_in_containers([(
            "Text[^d].\n\n[^d]::::note\n    inside\n    :::\n",
            "Text[^d].\n\n[^d]:\n    :::note\n    inside\n    :::\n",
        )]),
    );
    c.pairs(
        "captioned fenced code on a footnote marker line",
        [(
            "Text[^1].\n\n[^1]: ```python\n    def f():\n        return 1\n    ```\n\n    Listing: cap\n",
            "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n       return 1\n    ```\n\n    Listing: cap\n",
        )],
    );
    c.same(
        "footnote with other first blocks",
        [
            "Text[^1].\n\n[^1]: > quote\n\n    para\n",
            "Text[^1].\n\n[^1]: # Heading\n\n    para\n",
            "Text[^1].\n\n[^1]: Listing: cap\n\n    ```python\n    code\n    ```\n",
            "Text[^1].\n\n[^1]: para\n\n    ```python\n    code\n    ```\n",
            "Text[^1].\n\n[^1]: para\n\n    - a\n\n      b\n",
            "Text[^1].\n\n[^1]:\n    ```python\n    def f():\n        return 1\n    ```\n",
            "Text[^1].\n\n[^1]:\n    - a\n      - nested\n",
            "Text[^d].\n\n[^d]:\n    :::note\n    inside\n    :::\n",
        ],
    );
    c.pairs(
        "nested footnote definitions",
        [
            ("Text[^1][^2].\n\n[^1]: [^2]: <div> x\n", None),
            ("Text[^1][^2].\n\n[^1]: [^2]: x\n", None),
            ("Text[^1][^2][^3].\n\n[^1]: [^2]: [^3]: x\n", None),
            ("Text[^1][^2].\n\n[^1]:\n    [^2]: x\n", None),
            ("Text[^1][^2].\n\n[^1]: text\n\n    [^2]: para\n", None),
            ("Text[^1][^2].\n\n[^1]:\n    - [^2]: x\n", None),
            ("Text[^1][^2].\n\n> [^1]: [^2]: x\n", None),
            ("Text[^1][^2].\n\n[^1]: > [^2]: x\n", None),
            ("Text[^1].\n\n[^1]: [^1]: x\n", None),
            ("Text[^1][^2].\n\n[^1]: [^2]: x\n\n[^2]: y\n", None),
            (
                "Text[^1][^2].\r\n\r\n[^1]: [^2]: x\r\n",
                Some("Text[^1][^2].\n\n[^1]: [^2]: x\n"),
            ),
            (
                "Text[^1][^2].\r\n\r\n[^1]:\r\n    [^2]: x\r\n",
                Some("Text[^1][^2].\n\n[^1]:\n    [^2]: x\n"),
            ),
            (
                "Text[^1][^2].\n\n[^1]: - [^2]: x\n",
                Some("Text[^1][^2].\n\n[^1]:\n    - [^2]: x\n"),
            ),
            (
                "Text[^1][^2].\n\n[^1]:\t[^2]: x\n",
                Some("Text[^1][^2].\n\n[^1]: [^2]: x\n"),
            ),
        ]
        .map(|(src, want)| (src, want.unwrap_or(src))),
    );
}

fn inline_cases(c: &mut Corpus) {
    let prefix = a(60);
    c.same(
        "link or image title at the wrap column",
        [
            "[l](http://x \"title words here and more\")",
            "![i](img.png \"title words here and more\")",
            "[l](http://x 'title words here and more')",
            "[l](http://x (title words here and more))",
        ]
        .map(|inline| format!("{prefix} {inline} end\n")),
    );
    let mut inputs = Vec::new();
    for title in [
        r#""a \"b\" c \\ d""#,
        r#"'a "b" \'c\' \\ d'"#,
        r#"(a "b" \(c\) \\ d)"#,
        r#""e &quot;q&quot; \' \)""#,
        r#"'e &#34;q&#34; "r"'"#,
        r#"'f \\"g'"#,
        r#"'h \"i'"#,
        r#"(a "\\)"#,
        "'a\\\n\"b'",
    ] {
        inputs.extend([
            format!("[l](http://x {title})\n"),
            format!("![i](x.png {title})\n"),
            format!("See [r].\n\n[r]: http://y {title}\n"),
        ]);
    }
    c.same("title with backslash escapes", inputs);
    c.same(
        "double-quoted titles with escaped quotes",
        [concat!(
            "[l](http://x \"a \\\"b\\\" c \\\\ d\")\n\n",
            "![i](x.png \"a \\\"b\\\"\")\n\n",
            "See [r].\n\n",
            "[r]: http://y \"q \\\"z\\\"\"\n",
        )],
    );
    c.same(
        "angle-bracket destination at the wrap column",
        [format!("{} [l](<a b c d e f g h>) end\n", a(70))],
    );
    let title = vec!["title"; 16].join(" ");
    c.pairs(
        "link title longer than the line width",
        [(
            format!("Some words before [l](http://x \"{title}\") and after.\n"),
            format!("Some words before\n[l](http://x \"{title}\")\nand after.\n"),
        )],
    );
    c.same(
        "link-like text in code spans and after an escaped bracket",
        [
            format!("{prefix} `x](y \"a b c\")` and `[l](y \"a b\")` end\n"),
            format!("{prefix} \\[l](x \"a b c d e\") end\n"),
            format!("{prefix} l\\](x \"a b c d e\") end\n"),
        ],
    );
    c.same(
        "link title at the wrap column in a container",
        ["- ", "> "].map(|marker| {
            format!("{marker}{prefix} [l](http://x \"title words here and more\") end\n")
        }),
    );
    c.same(
        "space runs before a link-like title",
        [
            format!("{} a](  \"b c d e\") end\n", a(70)),
            format!("{} a](x  \"b c d e\") end\n", a(70)),
            format!("{} [l](  \"b c d e f g h\") end\n", a(60)),
            format!("{} a](x\t\"b c d e\") end\n", a(70)),
        ],
    );
    let w20 = words(20);
    c.pairs(
        "line break in a link title",
        [(
            format!("{w20} [link](http://x \"a title\nthat spans\") {w20}\n"),
            concat!(
                "word word word word word word word word word word word word word word word word\n",
                "word word word word [link](http://x \"a title\n",
                "that spans\") word word word word word word word word word word word word word\n",
                "word word word word word word word\n",
            ),
        )],
    );
    let mut inputs = Vec::new();
    for n in 0..=40 {
        let before = words(n);
        inputs.extend([
            format!("{before} [link](http://x \"a title\nthat spans\") {w20}\n"),
            format!("{before} ![img](img.png \"a title\nthat spans\") {w20}\n"),
            format!("- {before} [link](http://x \"a title\n  that spans\") {w20}\n"),
            format!("> {before} [link](http://x \"a title\n> that spans\") {w20}\n"),
        ]);
    }
    c.same("line break in a link title at each position", inputs);
    c.same(
        "code span on two lines",
        ["`code\nspan`", "`code  x\n  span`"].map(|code| format!("{w20} {code} {w20}\n")),
    );
    c.same(
        "long paragraph with a fixed line break",
        [
            format!("{w20} word\\\nsecond {w20}\n"),
            format!("{w20} word  \nsecond {w20}\n"),
            format!("{w20} [link](http://x \"a title\nthat spans\") word\\\nsecond {w20}\n"),
            format!("{w20} <span\nclass=\"x\">t</span> word\\\nsecond {w20}\n"),
            format!("{w20} \\[a](b \"c\\\nd\") {w20}\n"),
            format!("{w20} [a](b \"c\\\nd\") {w20}\n"),
            format!("{w20} a](b \"c  \nd\") {w20}\n"),
            format!("{w20} a](b\\\n\"c\") {w20}\n"),
        ],
    );
}

fn unicode_space_cases(c: &mut Corpus) {
    let mut inputs = Vec::new();
    for s in UNICODE_SPACES {
        inputs.extend([
            format!("x{s}y\n"),
            format!("a {s}b\n"),
            format!("{s}y{s}\n"),
            format!("- x{s}\n"),
            format!("> x{s}y\n"),
            format!("`a{s}b` c\n"),
            format!("x\n\n{s}\n\ny\n"),
        ]);
    }
    c.same("Unicode space in a paragraph", inputs);
    c.pairs(
        "soft break next to a Unicode space",
        UNICODE_SPACES.map(|s| (format!("a{s}\n{s}b\n"), format!("a{s} {s}b\n"))),
    );
    let prefix = a(10);
    c.pairs(
        "words joined by Unicode spaces",
        UNICODE_SPACES.map(|s| {
            let word = vec!["word"; 20].join(&s.to_string());
            (format!("{prefix} {word}\n"), format!("{prefix}\n{word}\n"))
        }),
    );
    let name = "Unicode space before a link-like title";
    let prefix = a(70);
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for s in UNICODE_SPACES {
        inputs.push(format!("{prefix} a](x{s}\"b c d e\") end\n"));
        outputs.push(format!("{prefix} a](x{s}\"b c\nd e\") end\n"));
        inputs.push(format!("{} [l](x{s}\"b c d e f g h\") end\n", a(60)));
    }
    c.same(name, inputs);
    c.formatted(name, outputs);
    let prefix = a(76);
    c.pairs(
        "footnote label word and a Unicode space at the wrap column",
        UNICODE_SPACES.map(|s| {
            (
                format!("{prefix} [^x]:{s}foo more\n\n[^x]: note\n"),
                format!("{prefix} [^x]:{s}foo\nmore\n\n[^x]: note\n"),
            )
        }),
    );
    c.pairs(
        "Unicode space before grid-like lines",
        UNICODE_SPACES.map(|s| {
            (
                format!("x\n\n{s}+---+\n| a |\n+---+\n"),
                format!("x\n\n{s}+---+ | a | +---+\n"),
            )
        }),
    );
    let mut pairs = Vec::new();
    for s in UNICODE_SPACES {
        for (src, want) in [
            ("[a{s}\nb][r]", "[a{s} b][r]"),
            ("[a\n{s}b][r]", "[a {s}b][r]"),
            ("[a{s}  \nb][r]", "[a{s}  \nb][r]"),
            ("> [a\n> {s}b][r]", "> [a {s}b][r]"),
        ] {
            let src = src.replace("{s}", &s.to_string());
            let want = want.replace("{s}", &s.to_string());
            pairs.push((
                format!("{src}\n\n[r]: /u\n"),
                format!("{want}\n\n[r]: /u\n"),
            ));
        }
    }
    pairs.push((
        "[x\r\ny][r]\r\n\r\n[r]: /u\r\n".to_string(),
        "[x y][r]\n\n[r]: /u\n".to_string(),
    ));
    c.pairs(
        "Unicode space at a line break in reference link text",
        pairs,
    );
    c.same(
        "Unicode space paragraph after a fenced div",
        UNICODE_SPACES.map(|s| format!(":::note\nx\n:::\n\n{s}\n\ny\n")),
    );
    let mut inputs = Vec::new();
    for s in UNICODE_SPACES {
        inputs.extend([
            format!("Text[^1].\n\n[^1]: x{s}\n"),
            format!("Text[^1].\n\n[^1]: {s}\n"),
        ]);
    }
    c.same("Unicode space in a footnote", inputs);
    let name = "Unicode space at table cell ends";
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    for s in UNICODE_SPACES {
        inputs.push(format!("| a{s} | b |\n| - | - |\n| {s}c | d |\n"));
        outputs.push(format!("| a{s}  | b   |\n| --- | --- |\n| {s}c  | d   |\n"));
        inputs.push(format!(
            "+-----+-----+\n| a{s}  | b   |\n+-----+-----+\n| {s}c  | d   |\n+-----+-----+\n"
        ));
    }
    c.same(name, inputs);
    c.formatted(name, outputs);
    let mut pairs = Vec::new();
    for s in UNICODE_SPACES.into_iter().chain(['\u{c}']) {
        for src in [
            format!("[x]{{.a{s}b}}\n"),
            format!("[x]{{class=\"a{s}b\"}}\n"),
        ] {
            pairs.push((src, format!("[x]{{.a{s}b}}\n")));
        }
        pairs.push((
            format!("> :::{{class=\"a{s}b\"}}\n> x\n> :::\n"),
            format!("> :::a{s}b\n> x\n> :::\n"),
        ));
        pairs.push((
            format!("- :::{{class=\"a{s}b\"}}\n  x\n  :::\n"),
            format!("- :::a{s}b\n  x\n  :::\n"),
        ));
    }
    c.pairs("Unicode space in a class value", pairs);
    let mut inputs = Vec::new();
    for s in UNICODE_SPACES {
        inputs.extend([format!("` {s} ` x\n"), format!("`  {s}  ` x\n")]);
    }
    c.same("padded code span with a Unicode space", inputs);
    c.same(
        "code span of spaces and a tab",
        ["` \t ` x\n", "`  \t  ` x\n"],
    );
    let mut inputs = Vec::new();
    for s in UNICODE_SPACES {
        inputs.extend([
            format!("Table: cap{s}\n\n| a   |\n| --- |\n| b   |\n"),
            format!("| a   |\n| --- |\n| b   |\n\nTable: cap{s}\n"),
        ]);
    }
    c.same("Unicode space at a caption end", inputs);
}

fn value_cases(c: &mut Corpus) {
    c.same(
        "code block with trailing spaces and empty lines in a container",
        [
            "A[^c].\n\n[^c]: Code:\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: Code:\n\n    ~~~\n    one   \n\n\n    two\n    ~~~\n",
            "A[^c].\n\n[^c]:\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: Code:\n\n        one   \n\n\n        two\n\n    End.\n",
            "A[^c].\n\n[^c]: Code:\n\n        one\n\n\n        two   \n",
            "A[^c].\n\n[^c]:     one   \n\n\n        two\n\n    End.\n",
            "A[^c].\n\n[^c]: Note:\n\n    :::note\n    ```\n    one   \n\n\n    two\n    ```\n    :::\n",
            "A[^c].\n\n[^c]: Quote:\n\n    > ```\n    > one   \n    >\n    >\n    > two\n    > ```\n",
            "A[^c].\n\n[^c]: Code:\n\n    Listing: L\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "A[^c].\n\n[^c]: D:\n\n    ```mermaid\n    graph TD\n\n\n    A-->B   \n    ```\n",
            "- T[^1].\n\n  [^1]: Code:\n\n      ```\n      one   \n\n\n      two\n      ```\n",
            "- a\n  - b\n    ```\n    one   \n\n\n    two\n    ```\n",
            "10. a\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "Term\n:   ```\n    one   \n\n\n    two\n    ```\n",
            "Term\n:   Text\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "- a\n\n  Term\n  :   ```\n      one   \n\n\n      two\n      ```\n",
            "> ```\n> one   \n>\n>\n> two\n> ```\n",
            "- a\n\n  > ```\n  > one   \n  >\n  >\n  > two\n  > ```\n",
            "- a\n\n      one   \n\n\n      two\n",
        ],
    );
    c.same(
        "code and pre blocks with empty lines",
        [
            "```\none   \n\n\ntwo\n```\n",
            "Para\n\n    one   \n\n\n    two\n",
            "<pre>\none   \n\n\ntwo\n</pre>\n",
        ]
        .into_iter()
        .flat_map(with_containers),
    );
    c.same(
        "code line of only spaces",
        ["```\none\n  \ntwo\n```\n", "<pre>\none\n  \ntwo\n</pre>\n"],
    );
    c.same(
        "code line of only spaces in a container",
        [
            "A[^c].\n\n[^c]: Code:\n\n    ```\n    one\n      \n    two\n    ```\n",
            "A[^c].\n\n[^c]: Code:\n\n        one\n          \n        two\n",
            "Term\n:   ```\n    one\n      \n    two\n    ```\n",
            "> A[^c].\n>\n> [^c]: Code:\n>\n>     ```\n>     one\n>       \n>     two\n>     ```\n",
        ],
    );
    c.same(
        "pre block with trailing spaces in a container",
        [
            "A[^c].\n\n[^c]: Code:\n\n    <pre>\n    one   \n\n\n    two\n    </pre>\n",
            "A[^c].\n\n[^c]: Code:\n\n    <pre>\n    one\n\n\n    two   \n    </pre>   \n",
            "A[^c].\n\n[^c]: <pre>\n    one   \n\n\n    two\n    </pre>\n",
            "- a\n\n  <pre>\n  one   \n\n\n  two\n  </pre>\n",
            "> <pre>\n> one   \n>\n>\n> two\n> </pre>\n",
            "Term\n:   <pre>\n    one   \n\n\n    two\n    </pre>\n",
            "- <pre>   \n  one\n  </pre>\n",
            "A[^c].\n\n[^c]: <pre>   \n    one\n    </pre>\n",
            "Term\n:   <pre>   \n    one\n    </pre>\n",
            "> <pre>   \n> one\n> </pre>\n",
        ],
    );
    c.same(
        "HTML block that ends with empty lines in a container",
        [
            "- <pre>\n  one\n\n\n- b\n",
            "- <pre>\n  one\n\n- b\n",
            "- <!--\n  one\n\n\n- b\n",
            "- a\n\n  <script>\n  x\n\n\n\nafter\n",
            "- <pre>\n  one\n\n\n",
            "> - <pre>\n>   one\n>\n>\n> - b\n",
            "- a\n\n  > <pre>\n  > one\n  >\n  >\n\n- b\n",
            "A[^c] B[^d].\n\n[^c]: <pre>\n    one\n\n\n[^d]: x\n",
            "A[^c].\n\n[^c]: Code:\n\n    <pre>\n    one\n\n\nafter\n",
            "A[^c].\n\n[^c]: <pre>\n    one\n\n\n",
            "Term\n:   <pre>\n    one\n\n\nTerm2\n:   x\n",
            "Term\n:   <pre>\n    one\n\n\nafter\n",
        ],
    );
    c.same(
        "fenced code in a loose nested list",
        ["- a\n  - b\n\n    ```\n    one   \n\n\n    two\n    ```\n"],
    );
    let marker = "@@FMT_CODE_LINE@@";
    c.same(
        "fenced code with an at-sign marker word",
        [format!("```\n{marker}x  \n  {marker}\n```\n")],
    );
}

fn attribute_cases(c: &mut Corpus) {
    c.same(
        "attribute block of an inline link",
        ["See [l](http://x){.cls title=\"a b c d\"} here.\n"],
    );
    c.same(
        "attribute blocks of reference links",
        ["See [l][r]{.c1} and [r][]{#i2} and [r]{.c3} here.\n\n[r]: http://r\n"],
    );
    c.same(
        "attribute block of an autolink",
        ["See <http://a.b>{.c} here.\n"],
    );
    c.pairs(
        "attribute block after a link title",
        [(
            "[l](http://x \"T t\"){#id1 .cls data-x=y}\n",
            "[l](http://x \"T t\"){#id1 .cls data-x=\"y\"}\n",
        )],
    );
    c.same(
        "single-quoted attribute value with a double quote",
        [
            "[l](http://x){title='a \"b\" c'} and ![i](x.png){t=\"it's\"}\n",
            "# Head {title='a \"b\"'}\n",
            "| a   |\n| --- |\n| b   |\n\nTable: Cap {#t title='a \"b\"'}\n",
        ],
    );
    c.same(
        "unquoted attribute value with both quote kinds",
        ["[l](http://x){data-x=a\"b'c} and ![i](x.png){data-x=a\"b'c}\n"],
    );
    let name = "link attribute block in a heading";
    c.same(
        name,
        [
            "# Head [l](http://x){.c} more\n",
            "# H [l](http://x){.c} {#h}\n",
            "# Head [l](http://x){#anc .c}\n",
        ],
    );
    c.formatted(name, ["# Head [l](http://x) {#anc .c}\n"]);
    c.pairs(
        "link attribute block in a table cell",
        [(
            "| a | b |\n|---|---|\n| [l](http://x){.tc} | c |\n",
            "| a                  | b   |\n| ------------------ | --- |\n| [l](http://x){.tc} | c   |\n",
        )],
    );
    let a58 = a(58);
    let a52 = a(52);
    let block = "{title=\"value words here and more\"}";
    let mut pairs = pairs_in_containers([
        (
            format!("{a58} [span]{block} end\n"),
            format!("{a58}\n[span]{block} end\n"),
        ),
        (
            format!("{a52} ![i](x.png){block} end\n"),
            format!("{a52}\n![i](x.png){block} end\n"),
        ),
        (
            format!("{a52} [l](http://x){block} end\n"),
            format!("{a52}\n[l](http://x){block} end\n"),
        ),
        (
            format!("{a52} <http://x.y>{block} end\n"),
            format!("{a52}\n<http://x.y>{block} end\n"),
        ),
    ]);
    pairs.push((
        format!("{a52} [r][ref]{block} end\n\n[ref]: http://y\n"),
        format!("{a52}\n[r][ref]{block} end\n\n[ref]: http://y\n"),
    ));
    c.pairs("attribute block at the wrap column", pairs);
    let name = "tab in an attribute value";
    c.same(
        name,
        [
            "x [s]{title=\"a\tb\"} y ![i](x.png){title=\"a\tb\"} [l](http://x){title=\"a\tb\"}\n"
                .to_string(),
            format!("{a52} [s]{{title=\"a\tb c d e f g h i j k l\"}} end\n"),
        ],
    );
    c.formatted(
        name,
        [format!(
            "{a52}\n[s]{{title=\"a\tb c d e f g h i j k l\"}} end\n"
        )],
    );
    let a40 = a(40);
    c.pairs(
        "attribute value with a brace or a quote at the wrap column",
        [
            (&a52, "[s]{title=\"a } b {c} d e f g\"}"),
            (&a52, "[s]{title='say \"hi there\" now'}"),
            (
                &a40,
                "[s]{data-x=a\"b'c title=\"value words here and more\"}",
            ),
        ]
        .map(|(prefix, unit)| {
            (
                format!("{prefix} {unit} end\n"),
                format!("{prefix}\n{unit} end\n"),
            )
        }),
    );
    let w18 = words(18);
    c.pairs(
        "attribute block longer than the line width",
        [(
            format!("x [s]{{title=\"{w18}\"}} y\n"),
            format!("x\n[s]{{title=\"{w18}\"}}\ny\n"),
        )],
    );
    c.pairs(
        "brace text that is no attribute block",
        ["[s] {x=\"value words", "s\\]{x=\"value words"].map(|text| {
            (
                format!("{a58} {text} here and more\"}} end\n"),
                format!("{a58} {text}\nhere and more\"}} end\n"),
            )
        }),
    );
    let mut inputs = Vec::new();
    for n in 50..80 {
        let b = "b".repeat(n);
        inputs.push(format!(
            "x [s]{{title=\"p\nq\"}} {b} <span title=\"x y\">t</span> end\n"
        ));
    }
    for n in 20..80 {
        let before = a(n);
        inputs.push(format!(
            "{before} <!-- c d ]{{k=\"p\nq\"}} e f --> end more words here\n"
        ));
    }
    c.same("line break in an attribute value before raw HTML", inputs);
    let a70 = a(70);
    c.pairs(
        "line break in an attribute value",
        pairs_in_containers(
            [
                "[l](http://x){title=\"p\nq\"}",
                "![i](x.png){title=\"p\nq\"}",
                "[s]{title=\"p\nq\"}",
            ]
            .map(|unit| {
                (
                    format!("{a70} {unit} c d\n"),
                    format!("{a70}\n{unit} c d\n"),
                )
            }),
        ),
    );
}

fn raw_html_cases(c: &mut Corpus) {
    let mut inputs = Vec::new();
    for n in 20..80 {
        let before = a(n);
        for html in [
            "<span data-x=\"1\" title=\"a>{k='p\nq'}\">t</span>",
            "<span title=\"a]{k='p\nq'}\">t</span>",
        ] {
            inputs.push(format!("{before} {html} end more words here\n"));
        }
    }
    c.same("attribute-like text in a raw HTML tag", inputs);
    let mut inputs = Vec::new();
    for n in 20..80 {
        let before = a(n);
        for unit in [
            "[s]{title=\"p  \nq\"}",
            "[s]{title=\"p\r\nq\"}",
            "[l](http://x){title=\"p\r\nq r\"} x",
            "[l](http://x \"p  \nq\")",
            "<span title=\"a   \nb\">t</span>",
            "<span  \nclass=\"a\">t</span>",
            "<!-- a\t\nb -->",
        ] {
            inputs.push(format!("{before} {unit} end more words here\n"));
        }
    }
    c.same(
        "space or CR before a line break in a title, an attribute, or a tag",
        inputs,
    );
    let a60 = a(60);
    let mut pairs = Vec::new();
    for tag in [
        "<span title=\"value words here and more\">x</span>",
        "<span  title=\"a b c d e f g h\">x</span>",
    ] {
        pairs.push((format!("{a60} {tag} end\n"), format!("{a60}\n{tag} end\n")));
    }
    for html in [
        "<!-- a b c d e f g h i j -->",
        "<? a b c d e f g h i j ?>",
        "<!DOC a b c d e f g h i j>",
        "<![CDATA[ a b c d e f g h ]]>",
    ] {
        pairs.push((
            format!("{a60} {html} end\n"),
            format!("{a60} {html}\nend\n"),
        ));
    }
    c.pairs("raw HTML at the wrap column", pairs_in_containers(pairs));
    let w20 = words(20);
    let mut inputs = Vec::new();
    for n in 0..=40 {
        let before = words(n);
        for unit in [
            "<span\nclass=\"x\">text</span>",
            "<span title=\"a\nb\">t</span>",
            "c <!-- a\nb -->",
        ] {
            let src = format!("{before} {unit} {w20}\n");
            let src = src.trim_start();
            inputs.push(src.to_string());
            inputs.extend(in_containers(src));
        }
    }
    c.same("line break in raw HTML at each position", inputs);
    c.same(
        "div tag with a line break",
        (1..=40).map(|n| format!("{} <div\nclass=\"x\">y</div> {w20}\n", words(n))),
    );
    let mut inputs = Vec::new();
    for n in 1..=40 {
        let before = words(n);
        for tag in ["<div", "<pre"] {
            inputs.push(format!("{before} {tag}\r\nclass=\"x\">y</div> {w20}\r\n"));
        }
    }
    c.same("div or pre tag with CRLF", inputs);
    let mut inputs = Vec::new();
    for n in 40..80 {
        let before = a(n);
        for link in [
            "[a <http://x/]> b](y \"p q r s\")",
            "[x <http://a.b/]]> y](z \"p q r s\")",
        ] {
            inputs.push(format!("{before} {link} end more words here\n"));
        }
    }
    c.same("closing bracket in an autolink in link text", inputs);
    c.same(
        "code span after link-like text",
        [
            "x a](x \"`  \") b  c` d\n",
            "x f(){`a}  b` end\n",
            "x a]{`b}  c` d\n",
            "x a >{`b}  c` d\n",
            "x [l](u \"](`  b` c\n",
            "x <?_>{a`b}  c` end\n",
            "x <b>>{a`b}  c` end\n",
            "x <a:b>{`x}  y` z\n",
            "x <a\\@>{`x}  y` z\n",
            "x [s]{t=\"`\"<'p  q'`} end\n",
            "x [s]{a= \"`\"} and `x  y` end\n",
        ],
    );
    let a70 = a(70);
    let tag = "<span title='](x \"a\nb\")'>t</span>";
    c.pairs(
        "link-like title in a raw HTML attribute",
        pairs_in_containers([(format!("{a70} {tag} end\n"), format!("{a70}\n{tag} end\n"))]),
    );
    let a50 = a(50);
    c.same(
        "backtick in an attribute or a title before a code span",
        [
            "x <a title=\"`\">t</a> and `x  y` end\n".to_string(),
            "x [s]{title=\"`\"} and `x  y` end\n".to_string(),
            format!("{w20} [l](http://x \"a`b\") {w20} `d  e` end\n"),
            format!("<b title=\"`\">{a50} [l](http://x \"t t t t t t t t\") `c` end\n"),
        ],
    );
}

fn late_block_cases(c: &mut Corpus) {
    c.pairs(
        "pipe table without edge pipes and an aligned first column",
        pairs_in_containers([
            (
                "a | bbbbbb\n--: | -\nxxxxx | y\n",
                "a     | bbbbbb\n----: | ------\nxxxxx | y\n",
            ),
            (
                "a | b\n:-: | -\nxxxxxxxxx | y\n",
                "a         | b\n:-------: | ---\nxxxxxxxxx | y\n",
            ),
            (
                "T[^n].\n\n[^n]: a | bbbbbb\n    --: | -\n    xxxxx | y\n",
                "T[^n].\n\n[^n]: a     | bbbbbb\n    ----: | ------\n    xxxxx | y\n",
            ),
            (
                "T[^n].\n\n[^n]: a | b\n    :-: | -\n    xxxxxxxxx | y\n",
                "T[^n].\n\n[^n]: a         | b\n    :-------: | ---\n    xxxxxxxxx | y\n",
            ),
            (
                "aaaaaaaa | b\n--: | -\nx | y\n",
                "aaaaaaaa | b\n-------: | ---\n       x | y\n",
            ),
            (
                "a | b\n--: | -\nxxxx | y\n",
                "   a | b\n---: | ---\nxxxx | y\n",
            ),
            (
                "a | b | c\n--: | :-: | --:\nxxxxx | yyyyyyyyy | zzzzz\n",
                "a     |     b     |     c\n----: | :-------: | ----:\nxxxxx | yyyyyyyyy | zzzzz\n",
            ),
        ]),
    );
    c.pairs(
        "indented code after a list",
        [
            ("   - b\n\n    code2\n", "- b\n\n```\ncode2\n```\n"),
            ("  1. b\n\n    code\n", "1. b\n\n```\ncode\n```\n"),
            (" 10. b\n\n    code\n", "10. b\n\n```\ncode\n```\n"),
            ("100. b\n\n    code\n", "100. b\n\n```\ncode\n```\n"),
            ("-    b\n\n    code\n", "- b\n\n```\ncode\n```\n"),
            (
                "   - a\n\n   - b\n\n    code\n\n      more\n",
                "- a\n\n- b\n\n```\ncode\n\n  more\n```\n",
            ),
            (
                "- a\n     - b\n\n      code\n",
                "- a\n\n  - b\n\n  ```\n  code\n  ```\n",
            ),
            (
                ">    - b\n>\n>     code\n",
                "> - b\n>\n> ```\n> code\n> ```\n",
            ),
            (
                "T[^1].\n\n[^1]: text\n\n       - b\n\n        code\n",
                "T[^1].\n\n[^1]: text\n\n    - b\n\n    ```\n    code\n    ```\n",
            ),
            (
                "   - b\n\n    ```\n    code\n",
                "- b\n\n````\n```\ncode\n````\n",
            ),
            (
                "   - b\n\n    code\n\nListing: cap\n",
                "- b\n\n```\ncode\n```\n\nListing: cap\n",
            ),
            ("   - [ ] b\n\n    code\n", "- [ ] b\n\n```\ncode\n```\n"),
            (
                "   - b\n\n    ~~~\n    code\n",
                "- b\n\n```\n~~~\ncode\n```\n",
            ),
            (
                "   - b\n\n    a\n      \n    b\n",
                "- b\n\n```\na\n  \nb\n```\n",
            ),
            (
                "::: note\n   - b\n\n    code\n\nEnd.\n:::\n",
                "::: note\n- b\n\n```\ncode\n```\n\nEnd.\n:::\n",
            ),
            (
                "Term\n\n:   text\n\n       - b\n\n        code\n",
                "Term\n\n:   text\n\n       - b\n\n    ```\n    code\n    ```\n",
            ),
        ],
    );
    c.same(
        "indented code after a block that is no list",
        [
            "Para\n\n    code\n",
            "- a\n\n<!-- -->\n\n    code\n",
            "- a\n\nPara\n\n    code\n",
            "- b\n\nListing: cap\n\n    code\n",
        ],
    );
    c.pairs(
        "tab before a block marker in a term",
        [
            (
                "[^1]: \t- a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\- a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t+ a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\+ a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t* a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\* a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t1. a\n    :   Def\n\nText[^1].\n",
                "[^1]: 1\\. a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t2) a\n    :   Def\n\nText[^1].\n",
                "[^1]: 2\\) a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t\\- a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\- a\n    :   Def\n\nText[^1].\n",
            ),
            (
                "[^1]: \t::: a\n    :   Def\n\nText[^1].\n",
                "[^1]: \\::: a\n    :   Def\n\nText[^1].\n",
            ),
            ("> \t- a\n> :   Def\n", "> \\- a\n> :   Def\n"),
            ("> \t::: a\n> :   Def\n", "> \\::: a\n> :   Def\n"),
            (
                "> a\n> :   Def\n>\n> \t- b\n> :   Def2\n",
                "> a\n> :   Def\n>\n> \\- b\n> :   Def2\n",
            ),
        ],
    );
    let name = "block marker in a later term line";
    c.same(
        name,
        [
            "a\n    - b\n:   Def\n",
            "a\n    1. b\n:   Def\n",
            "a\n    # b\n:   Def\n",
            "a\n    > b\n:   Def\n",
            "a\n    ::: b\n:   Def\n",
            "a\n    ***\n:   Def\n",
            "a\n    ===\n:   Def\n",
            "a\n    : b\n:   Def\n",
            "a\n    <div> b\n:   Def\n",
            "a\n    ```\n:   Def\n",
            "a\n    [^x]: b\n:   Def\n",
            "> a\n>     - b\n> :   Def\n",
            "[^1]: a\n        - b\n    :   Def\n\nText[^1].\n",
            "- a\n      # b\n  :   Def\n",
            "a\n\t- b\n:   Def\n",
            "a\n      - b\n:   Def\n",
            "[^1]: a\n    \t- b\n    :   Def\n\nText[^1].\n",
        ],
    );
    c.formatted(
        name,
        [
            "a\n    - b\n:   Def\n",
            "a\n    - b\n:   Def\n",
            "[^1]: a\n        - b\n    :   Def\n\nText[^1].\n",
        ],
    );
}

fn paragraph_scan_cases(c: &mut Corpus) {
    c.same(
        "link tail text in a paragraph",
        [
            r#"[l](http://x "a \"b\" c") end"#,
            r#"[l](http://x "a b \\") end"#,
            r#"[l](<a\>b c> "t") end"#,
            r#"[l](http://x/a(b)c "t t") end"#,
            r#"[a](x) and ![b](y "c d")."#,
            r#"`[l](x "a b")` end"#,
            r#"[l](http://x "a b"#,
            "[l](http://x \"a\nb\") end",
            r#"[a\]b](x "t t") end"#,
            r#"\](x "a b") end"#,
            "[l](<a\nb>) x",
            r#"[l](<x>"a b") end"#,
            r#"[l](a\)b "t t") end"#,
            r#"[l](a\)) end"#,
            r#"[l](a\) end"#,
            r#"[l](x  "a b") end"#,
            "[l](x\t\"a b\") end",
            "[l](x\n\"a b\") end",
            r#"[l](x "a b" ) end"#,
            "[l](x \"a b\"\n) end",
            "[l](x \"a\\\nb\") end",
            "[l](x \"a\\\\\nb\") end",
            "[l](x \"a@@FMT_HARD_BREAK_SPACE@@\nb\") end",
            r#"a](x "t t") end"#,
            r#"[l] a](x "t t") end"#,
        ],
    );
    c.same(
        "attribute block text in a paragraph",
        [
            r#"[s]{.k title="a b"} x"#,
            r#"![i](x.png){title="a b"} x"#,
            r#"<http://x>{.c t="a b"} x"#,
            r#"[s]{t="a } b"} x"#,
            r#"[s]{t='a "b" c'} x"#,
            r#"[s]{d=a"b'c t="x y"} z"#,
            r#"[s]{k=a="b'} x "y z} w"#,
            r#"[s]{k=a="b'} x"#,
            r#"`[s]{t="a b"}` x"#,
            r#"\]{t="a b"} x"#,
            r#"[s] {t="a b"} x"#,
            r#"[s]{t="a b" x"#,
            "[s]{t=\"a\nb\"} x",
            "[s]{.a\n.b} x",
            "[s]{t=\"a@@FMT_HARD_BREAK_SPACE@@\nb\"} x",
            r#"[s]{t="a\" .k} x"#,
            r#"[a](x){t="p q"} and [b]{u="r s"}"#,
            "[s]{t=\"a\tb\"} x",
            r#"[s]{t='a } "b c"'} x"#,
            r#"<b x="]{k='p q'}">t"#,
            r#"<!-- ]{k="p q"} -->"#,
            "<b>{.a b=c}",
            "[s]{t=\"`\"} `x  y`",
            r#"a]{t="x y"} b){t="x y"} c >{t="x y"}"#,
            r#"[s] a]{t="x y"}"#,
            r#"<?a>{t="x y"} <b>>{t="x y"}"#,
            r#"<a@b.c>{t="x y"}"#,
            r#"<ab:c>{t="x y"} <@a@b>{t="x y"}"#,
            r#"<a:b>{t="x y"} <a\@>{t="x y"} <(@b>{t="x y"} <((a@b>{t="x y"}"#,
            r#"<a@-b>{t="x y"} <a@b->{t="x y"} <a@b..c>{t="x y"}"#,
            r#"<1a:b>{t="x y"} <@b>{t="x y"}"#,
            r#"[s]{a= "x y"} z"#,
            r#"[s]{a "b"} [t]{a/b} [u]{t="x"<y} [v]{a'b} [w]{a>b} z"#,
        ],
    );
    c.same(
        "repeated attribute block start without an end",
        ["]{a ", "){t=\"a b\" ", ">{a ", "]{t='a ", "]{a="]
            .map(|start| format!("x{}", start.repeat(3))),
    );
    c.same(
        "raw HTML text in a paragraph",
        [
            r#"x <span title="a b">y"#,
            "<span\nclass=\"x\">",
            "<a b='c d'>",
            "<a b=c d>",
            "<a b=c`d>",
            "<a\r\nb>",
            "<a _b :c>",
            "<a x:y.z_w>",
            "<a b= \"c\" d e>",
            r#"<a b="c>"#,
            "<a b=>",
            r#"<a b="c"d="e">"#,
            r#"<a b = "c"d="e">"#,
            "<a />",
            "<a\n/>",
            "<a/ >",
            "<a-1>",
            "<1a>",
            "</span >",
            "</span x>",
            "</a/>",
            "<!--> a -->",
            "<!---> a -->",
            "<!-- c\nd -->",
            "<!---- f",
            "<?> a ?>",
            "<? a ?>",
            "<!DOCTYPE html>",
            "<![CDATA[ a ]]>",
            "<!1 a>",
            "<http://x.y> <a@b.c>",
            r#"`<a b="c">`"#,
            r#"\<a b="c">"#,
            "<span title='](x \"a\nb\")'>t",
            r#"[<b c="](x)">](y)"#,
            r#"[l](x "a <b c>")"#,
            "<a title=\"`\">t</a> `y  z`",
            "<!-- a --> <!-- b <? c ?>",
        ],
    );
    c.same(
        "code span after a backtick in another construct",
        [
            "`a  b` c",
            "x <a title=\"`\">t</a> and `x  y` end",
            "x [s]{title=\"`\"} and `x  y` end",
            "x [l](http://x \"a`b\") and `d  e` end",
            "x <!-- ` --> and `d  e` end",
            "`<a b=\"`\">`",
            "[<b c=\"](x)\">](y)",
        ],
    );
    c.same(
        "repeated raw HTML start without an end",
        [
            "<!-- ",
            "<? ",
            "<!a ",
            "<![CDATA[ ",
            "<a b=\"x ",
            "<a b='x ",
        ]
        .map(|start| format!("x{}", start.repeat(3))),
    );
    c.same(
        "Unicode space and code span words",
        [
            "x\u{a0}y",
            "x\u{202f}y x\u{2009}y",
            "a \u{a0} b",
            "a \u{a0}b",
            "a\tb\nc",
            "`a\u{a0} b` c",
            "`a  b` c",
            "a](x\u{a0}\"b c\") end",
            "a [s]{t=\"b\tc d\"} e",
        ],
    );
    c.same(
        "backslash run at the wrap column",
        [
            format!("{} a\\ b c", a(76)),
            format!("{} a\\\\ b c", a(76)),
            format!("{} a\\\\\\ b c", a(74)),
            format!("{} \\ \\ b c", a(76)),
            format!("<span title=\"`\">x</span> {} a\\ b c `", a(76)),
        ],
    );
    c.same(
        "Unicode space at the paragraph ends",
        [" \u{a0}x\u{2009}\t\n", "\u{202f}"],
    );
}

fn table_cases(c: &mut Corpus) {
    c.same(
        "pipe table with upper-case headers",
        ["| A | B |\n|---|---|\n| 1 | 2 |\n"],
    );
    c.pairs(
        "pipe table in a container",
        [
            (
                "> | a | b |\n> |---|---|\n> | 1 | 2 |\n",
                "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "- | a | b |\n  |---|---|\n  | 1 | 2 |\n",
                "- | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "> - | a | b |\n>   |---|---|\n>   | 1 | 2 |\n",
                "> - | a   | b   |\n>   | --- | --- |\n>   | 1   | 2   |\n",
            ),
            (
                "x[^a]\n\n[^a]: | a | b |\n    |---|---|\n    | 1 | 2 |\n",
                "x[^a]\n\n[^a]: | a   | b   |\n    | --- | --- |\n    | 1   | 2   |\n",
            ),
            (
                "> a | b\n> ---|---\n> 1 | 2\n",
                "> a   | b\n> --- | ---\n> 1   | 2\n",
            ),
            (
                "- a | b\n  ---|---\n  1 | 2\n",
                "- a   | b\n  --- | ---\n  1   | 2\n",
            ),
            (
                "> - a | b\n>   ---|---\n>   1 | 2\n",
                "> - a   | b\n>   --- | ---\n>   1   | 2\n",
            ),
            (
                "x[^a]\n\n[^a]: a | b\n    ---|---\n    1 | 2\n",
                "x[^a]\n\n[^a]: a   | b\n    --- | ---\n    1   | 2\n",
            ),
            (
                "> | | b |\n> |---|---|\n> | 1 | 2 |\n",
                "> |     | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "- | | b |\n  |---|---|\n  | 1 | 2 |\n",
                "- |     | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "> q\n|---|---|\n| 1 | 2 |\n",
                "> | q   |     |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "- q\n  |---|---|\n  | 1 | 2 |\n",
                "- | q   |     |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "Term\n: | a | b |\n  |---|---|\n  | 1 | 2 |\n",
                "Term\n: | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                ">\t| a | b |\n>\t|---|---|\n>\t| 1 | 2 |\n",
                "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "-\t| a | b |\n\t|---|---|\n\t| 1 | 2 |\n",
                "- | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n",
            ),
            (
                "> | a | b |\n|---|---|\n| 1 | 2 |\n",
                "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "> | a | b |\n> |---|---|\n| 1 | 2 |\n",
                "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
            (
                "> | a | b |\n> |---|---|\n1 | 2\n",
                "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   |\n",
            ),
        ],
    );
    c.same(
        "escaped pipe in a pipe table cell",
        [
            "`a\\|b`",
            "*`a\\|b`*",
            "**`a\\|b`**",
            "[`a\\|b`](#t)",
            "`a\\\\\\|b`",
            "a\\|b",
        ]
        .map(|cell| format!("| A | B |\n|---|---|\n| {cell} | x |\n")),
    );
    c.same(
        "multiline table with a header",
        ["\
# Heading

-------------------------------------------------------------------
  Centered    Default          Right Left
  Header      Aligned       Aligned Aligned
------------ --------- ------- ------------------------------------
   First     row          12.0 Example of a row that spans
                               two physical lines.

   Second    row           5.0 Another row.
-------------------------------------------------------------------
"],
    );
    c.same(
        "multiline table without a header",
        ["\
# Heading

------------ ----------- ------- ------------------------------------
First        row            12.0 First-row content that wraps onto
                                 two physical lines.

Second       row             5.0 Another row.
------------ ----------- ------- ------------------------------------
"],
    );
    c.same(
        "multiline table with one-line rows",
        ["\
# Heading

-----------------
  Name    Value
-------- --------
 alpha     one

  beta     two
-----------------
"],
    );
    c.same(
        "multiline table with Cyrillic cells",
        ["\
# Heading

-------------------------------------------------------------------
  Выровнен   По         Вправо Влево
  по центру  умолчанию
------------ --------- ------- ------------------------------------
   Первая    строка       12.0 Пример строки, которая
                               занимает несколько физических строк.

   Вторая    строка        5.0 Ещё одна строка.
-------------------------------------------------------------------
"],
    );
    c.same(
        "multiline table and a pipe table",
        ["\
# Heading

------------ --------- ------- ------------------------------------
First        row          12.0 Single line.
------------ --------- ------- ------------------------------------

| A | B |
|---|---|
| 1 | 2 |
"],
    );
    c.same(
        "grid table with a header",
        ["\
# Heading

+----------+----------+
| Header 1 | Header 2 |
+==========+==========+
| a        | b        |
+----------+----------+
| c        | d        |
+----------+----------+
"],
    );
    c.same(
        "grid table with alignment and no header",
        ["\
# Heading

+:----+----:+:--:+
| a   | b   | c  |
+-----+-----+----+
| d   | e   | f  |
+-----+-----+----+
"],
    );
    c.same(
        "grid table with a column span in the header",
        ["\
# Heading

+------+------+------+
| Group 1     | Solo |
+======+======+======+
| a    | b    | c    |
+------+------+------+
"],
    );
    c.same(
        "grid table with a column span in the body",
        ["\
+------+------+------+
| Hdr1 | Hdr2 | Hdr3 |
+======+======+======+
| both columns | x   |
+------+------+------+
| a    | b    | c    |
+------+------+------+
"],
    );
    c.same(
        "grid table with a row span",
        ["\
+------+------+
| A    | B    |
+      +------+
|      | C    |
+------+------+
"],
    );
    c.same(
        "grid table with a row and column span",
        ["\
+----+----+----+
| Big     | X  |
+    +    +----+
|         | Y  |
+----+----+----+
| a  | b  | c  |
+----+----+----+
"],
    );
    c.same(
        "grid table with multi-line cells",
        ["\
+--------------+----------+
| spans        | single   |
| multiple     |          |
+==============+==========+
| also wraps   | fits one |
| across lines |          |
+--------------+----------+
"],
    );
    c.same(
        "multiline table with wide column rules",
        ["\
# Heading

-------------------------------------------------------------------
  A          B               C    D
------------ --------- ------- ------------------------------------
   x         y                z    w
-------------------------------------------------------------------
"],
    );
    c.same(
        "multiline table cell with a trailing backslash",
        ["\
# Heading

-----------  -----------
 First       Second
 line\\       cell text
 continued   here
-----------  -----------
"],
    );
    c.same(
        "multiline table cell with `<br>`",
        ["\
# Heading

-----------  -----------
 First       Second
 a<br>b      cell text
-----------  -----------
"],
    );
    c.same(
        "pipe table cell with `<br>`",
        ["# Heading\n\n| A | B |\n|---|---|\n| a<br>b | c |\n"],
    );
    c.same(
        "hard break backslash in a multiline table cell",
        ["\
# Heading

-----------  -----------
 First       Second
 line\\       cell text
 continued   here
-----------  -----------
"],
    );
    c.same(
        "multiline table cell line that ends with `<br>`",
        ["\
# Heading

-----------  -----------
 one<br>     cell text
 more        here
-----------  -----------
"],
    );
    c.same(
        "grid table cell line that ends with `<br>`",
        ["\
+------------+-------+
| one<br>    | x     |
| more       | y     |
+------------+-------+
"],
    );
    c.same(
        "malformed grid table",
        ["\
+-----+------+
| A   | B    |
+=====+======+
| 1   | 2    |
+-----+------+
| x |
+-----+------+
"],
    );
    c.same(
        "malformed grid table in a list item",
        ["\
- +-----+------+
  | A   | B    |
  +-----+------+
  | x |
  +-----+------+
"],
    );
    c.same(
        "malformed grid table in a block quote",
        ["\
> +-----+------+
> | A   | B    |
> +-----+------+
> | x |
> +-----+------+
"],
    );
}

fn table_rule_cases(c: &mut Corpus) {
    c.same(
        "grid table with unequal column widths",
        ["+----+--------+\n| a  | b      |\n+----+--------+\n"],
    );
    c.same(
        "grid table in a block quote",
        ["> +--+------+\n> | a | b   |\n> +--+------+\n"],
    );
    c.error(
        "multiline table at the first line",
        "exactly `---`",
        ["\
--------------------
Name      Value
------    ----------
one       1

two       2
--------------------
"],
    );
    c.same(
        "multiline table without a header at the first line",
        ["---  ------\none  1\n---  ------\n"],
    );
    c.error(
        "dash line, empty line, and a column rule",
        "exactly `---`",
        ["\
-----

---  ------
"],
    );
    c.same(
        "multiline table in a block quote",
        [
            "\
> -------------------
> Name   Value
> -----  -----------
> one    1
> -------------------
",
            "\
> -------------------
>Name   Value
>-----  -----------
>one    1
> -------------------
",
            "\
> > -------------------
>> Name   Value
> >-----  -----------
> > one    1
> > -------------------
",
        ],
    );
    c.same(
        "multiline table in an ordered list item",
        ["\
1.  Ordered item

    -------------------
    Name   Value
    -----  -----------
    one    1
    -------------------
"],
    );
    c.same(
        "multiline table in a definition",
        ["\
Term
:   Definition.

    -------------------
    Name   Value
    -----  -----------
    one    1
    -------------------
"],
    );
    c.same(
        "multiline table rule after a short container prefix",
        [
            "\
1.  Ordered item

    -------------------
   Name   Value
    -----  -----------
",
            "\
> -------------------
Name   Value
> -----  -----------
",
        ],
    );
    c.same(
        "pipe table without padding",
        ["| a | b |\n|---|---|\n| 1 | 2 |\n"],
    );
}

fn command_cases(c: &mut Corpus) {
    c.same(
        "long paragraph on one line",
        ["This is a very long paragraph that should be wrapped by the formatter because it exceeds the configured width and needs normalization.\n"],
    );
    c.same(
        "short line with trailing spaces",
        ["A short line with trailing spaces.   \n"],
    );
    let name = "translated file with front matter and a long paragraph";
    c.same(
        name,
        ["---\nlang: ru-RU\nsource: ../en/a.md c5c7abaa935ff78e15cfd37a55c6ccbc9137a8c0\n---\n# Привет\n\nШлюз принимает запросы клиентов и отправляет каждый запрос в службу, которая владеет этим путём.\n"],
    );
    c.formatted(
        name,
        ["---\nlang: ru-RU\nsource: ../en/a.md c5c7abaa935ff78e15cfd37a55c6ccbc9137a8c0\n---\n# Привет\n\nШлюз принимает запросы клиентов и отправляет каждый запрос в службу, которая\nвладеет этим путём.\n"],
    );
}

fn graph_output_cases(c: &mut Corpus) {
    c.same(
        "markdown build output: reference link title at the wrap column",
        ["# Root {#root}\n\naaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n[link](http://x \"title words here and more\") end of the text.\n"],
    );
    c.same(
        "markdown build output: footnotes of a repeated include",
        ["# Root {#root}\n\nOne[^a] two[^b].\n\n## Part {#part}\n\nPart[^p].\n\n## Part {#part-1}\n\nPart[^p-2].\n\n[^a]: First note.\n\n[^b]: Second note.\n\n    Second paragraph of the second note.\n\n[^p]: Part note.\n\n[^p-2]: Part note.\n"],
    );
    c.same(
        "markdown build output: code block lines in a footnote",
        [
            "# Root {#root}\n\nA[^c].\n\n[^c]: Code:\n\n    ```\n    one   \n\n\n    two\n    ```\n",
            "# Root {#root}\n\nA[^c].\n\n[^c]: Code:\n\n        one\n\n\n        two   \n",
            "# Root {#root}\n\nA[^c].\n\n[^c]: Code:\n\n    <pre>\n    one\n\n\n    two   \n",
        ],
    );
    c.same(
        "markdown build output: pipe table in a footnote",
        ["# Root {#root}\n\nA[^a] B[^b].\n\n[^a]: | a   | b   |\n    | --- | --- |\n    | 1   | 2   |\n\n[^b]: B.\n"],
    );
    c.same(
        "markdown build output: HTML block that ends with empty lines",
        [
            "# Root {#root}\n\n- <pre>\n  one\n\n\n- b\n",
            "# Root {#root}\n\nA[^c] B[^d].\n\n[^c]: <pre>\n    one\n\n\n[^d]: x\n",
            "# Root {#root}\n\nTerm\n:   <pre>\n    one\n\n\nTerm2\n:   x\n",
        ],
    );
    c.same(
        "markdown build output: blocks below a footnote marker line",
        ["# Root {#root}\n\nText[^f][^l][^d][^i][^c][^v][^p].\n\n[^f]:\n    ```python\n    def f():\n        return 1\n    ```\n\n[^l]:\n    - a\n\n      b\n\n    - c\n\n      - nested\n\n[^d]:\n    :::{if-format=\"markdown\"}\n    md only\n    :::\n\n    shared\n\n[^i]:\n    - a\n      - nested\n\n[^c]:\n    ```python\n    def f():\n       return 1\n    ```\n\n[^v]:\n    :::note\n    inside\n    :::\n\n[^p]: Plain note.\n"],
    );
    c.same(
        "markdown build output: footnote form from the first written block",
        ["# Root {#root}\n\nText[^r][^h][^c] [a](http://x).\n\n[^r]:\n    ```\n    code\n      more\n    ```\n\n[^h]: shared\n\n[^c]:\n    ```\n    code\n      more\n    ```\n"],
    );
    c.same(
        "markdown build output: thematic break at the start",
        [
            "***\n\nfoo\n",
            "***\n",
            "***\n\nfoo [r](http://u)\n",
            "***\n\nchild\n",
            "***\n\nchild\n",
        ],
    );
    c.same(
        "markdown build output: Unicode space at a footnote end",
        [
            "# Root {#root}\n\nText[^a].\n\n[^a]: x\u{a0}\n",
            "# Root {#root}\n\nText[^a].\n\n[^a]: x\u{202f}\n",
            "# Root {#root}\n\nText[^a].\n\n[^a]: x\u{2009}\n",
        ],
    );
    c.same(
        "markdown build output: fenced code after a list",
        ["# Root {#root}\n\n- b\n\n```\ncode\n```\n"],
    );
    c.same(
        "markdown build output: container with a child without output",
        [
            ":::note\nText[^a].\n:::\n\nAfter.\n\n[^a]: Note in div.\n",
            ":::note\nText [r](http://u).\n:::\n",
            ":::note\nText.\n:::\n",
            "x[^a] [r](http://u)\n\n:::note\n:::\n\n[^a]: Note.\n",
            "x[^a]\n\n:::note\nIn.\n:::\n\n[^a]: N.\n",
            "x [r](http://u)\n\n:::note\n# A\n# B {#b}\n:::\n",
            "> :::note\n> Text [r](http://u).\n> :::\n",
            "> :::note\n> In [r](http://u).\n>\n> More.\n> :::\n",
            "- :::note\n  Text [r](http://u).\n  :::\n- b\n",
            "> Text[^a].\n\n[^a]: Note.\n",
            "- Text[^a].\n\n- b\n\n[^a]: Note.\n",
            "x [r](http://u)\n\n> - a\n>\n>   c\n>\n> - b\n",
            "x [r](http://u)\n\n> - a\n>\n> - Text.\n",
            "x [r](http://u)\n\n- a\n- Term\n  :   def\n- b\n",
            "x [r](http://u)\n\n> Term\n> :   Text.\n>\n>     More.\n",
            "Term\n:   :::note\n    In [r](http://u).\n    :::\n",
        ],
    );
}

/// Runs each case that is not skipped. Returns the number of cases that ran
/// and the failed cases with their problems.
pub(crate) fn run(format: impl Fn(&str) -> Result<String>) -> (usize, Vec<(Case, Vec<Problem>)>) {
    run_cases(cases(), format)
}

fn run_cases(
    cases: Vec<Case>,
    format: impl Fn(&str) -> Result<String>,
) -> (usize, Vec<(Case, Vec<Problem>)>) {
    let mut ran = 0;
    let mut failed = Vec::new();
    for case in cases {
        if let Expect::Skip(_) = case.expect {
            continue;
        }
        ran += 1;
        let problems = check_format(&case.input, &format);
        let passed = match case.expect {
            Expect::Error(message) => matches!(
                problems.as_slice(),
                [Problem::FormatError(error)] if error.contains(message)
            ),
            _ => problems.is_empty(),
        };
        if !passed {
            failed.push((case, problems));
        }
    }
    (ran, failed)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashSet;

    use anyhow::bail;

    use super::{cases, run, run_cases, Case, Corpus, Expect};
    use crate::fmt::check::check_format;

    #[test]
    fn case_names_are_unique() {
        let cases = cases();
        let names: HashSet<&str> = cases.iter().map(|case| case.name.as_str()).collect();
        assert_eq!(names.len(), cases.len());
    }

    #[test]
    fn each_same_input_gives_fingerprints() {
        for case in cases() {
            if case.expect != Expect::Same {
                continue;
            }
            let problems = check_format(&case.input, |s| Ok(s.to_string()));
            assert!(problems.is_empty(), "{}: {problems:?}", case.name);
        }
    }

    #[test]
    fn skipped_case_does_not_run() {
        let calls = Cell::new(0);
        let case = Case {
            name: "skipped".to_string(),
            input: "Text.\n".to_string(),
            expect: Expect::Skip("parser defect"),
        };
        let (ran, failed) = run_cases(vec![case], |s| {
            calls.set(calls.get() + 1);
            Ok(s.to_string())
        });
        assert_eq!((ran, failed.len(), calls.get()), (0, 0, 0));
    }

    #[test]
    fn error_case_needs_the_expected_message() {
        let case = |message| Case {
            name: "error".to_string(),
            input: "Text.\n".to_string(),
            expect: Expect::Error(message),
        };
        let format = |_: &str| -> anyhow::Result<String> { bail!("needs exactly `---`") };
        let (_, failed) = run_cases(vec![case("exactly `---`")], format);
        assert!(failed.is_empty(), "{failed:?}");
        let (_, failed) = run_cases(vec![case("other text")], format);
        assert_eq!(failed.len(), 1);
    }

    #[test]
    #[should_panic(expected = "second")]
    fn duplicate_input_needs_the_same_expected_result() {
        let mut corpus = Corpus::default();
        corpus.same("first", ["Text.\n"]);
        corpus.error("second", "x", ["Text.\n"]);
    }

    #[test]
    #[ignore = "prints the problem count of the current formatter"]
    fn current_formatter_corpus_problems() {
        for case in cases() {
            if let Expect::Skip(reason) = case.expect {
                eprintln!("skipped: {}: {reason}", case.name);
            }
        }
        let (ran, failed) = run(crate::fmt::engine::print_markdown);
        for (case, problems) in &failed {
            eprintln!("{}: {:?}", case.name, case.input);
            for problem in problems {
                eprintln!("  {problem}");
            }
        }
        println!("corpus: {} of {ran} cases have a problem", failed.len());
    }
}
