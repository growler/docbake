//! Generated Markdown inputs for the format check.
//!
//! `generate` puts leaf blocks and inline constructs in containers, to a
//! depth of 2. A seed always gives the same text.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::env::VarError;
use std::num::NonZeroU64;
use std::panic::AssertUnwindSafe;
use std::sync::Once;

use anyhow::Result;

use crate::fmt::check::{check_format, Problem};
use crate::fmt::fingerprint::block_fingerprints;

/// A small generator of pseudo-random numbers (SplitMix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a number in `lo..=hi`.
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next() % (hi - lo + 1) as u64) as usize
    }

    /// Returns true in `percent` of 100 calls.
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }

    /// Returns one item of `items`.
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.range(0, items.len() - 1)]
    }
}

/// The largest number of containers around a leaf block.
const MAX_DEPTH: usize = 2;

const PLAIN: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "word", "text", "line", "node", "a", "an", "the", "format",
    "parser", "block", "value", "column", "x", "engine", "output", "source",
];

/// Words that start a block at the start of a line.
pub(crate) const BLOCK_START: &[&str] = &[
    "-", "+", "1.", "#", ">", ":::", "---", "===", "[^x]:foo", "|pipe", "<div>",
];

const FOOTNOTE_LABELS: &[&str] = &["1", "n2", "long-label"];

const REFERENCE_LABELS: &[&str] = &["ref-1", "ref-2", "ref-3", "ref-4"];

/// Puts `first` before line 0 and `rest` before each other line. An empty
/// line gets the prefix without its trailing spaces.
pub(crate) fn prefix_lines(lines: Vec<String>, first: &str, rest: &str) -> Vec<String> {
    lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            let prefix = if index == 0 { first } else { rest };
            if line.is_empty() {
                prefix.trim_end_matches(' ').to_string()
            } else {
                format!("{prefix}{line}")
            }
        })
        .collect()
}

/// Returns `block` after a paragraph `Text.` and an empty line, at the top
/// level and in each container of the generator, with the name of the
/// container.
#[cfg(test)]
pub(crate) fn in_each_container(block: &[&str]) -> Vec<(&'static str, String)> {
    let mut children = vec!["Text.".to_string(), String::new()];
    children.extend(block.iter().map(|line| line.to_string()));
    containers(children)
}

/// Returns `block` and then an empty line and a paragraph `Text.`, at the
/// top level and in each container of the generator, with the name of the
/// container.
#[cfg(test)]
pub(crate) fn first_in_each_container(block: &[&str]) -> Vec<(&'static str, String)> {
    let mut children: Vec<String> = block.iter().map(|line| line.to_string()).collect();
    children.extend([String::new(), "Text.".to_string()]);
    containers(children)
}

/// Returns `children` at the top level and in each container of the
/// generator, with the name of the container.
#[cfg(test)]
fn containers(children: Vec<String>) -> Vec<(&'static str, String)> {
    let join = |lines: Vec<String>| lines.join("\n") + "\n";
    let prefixed = |first: &str, rest: &str| join(prefix_lines(children.clone(), first, rest));
    let mut definition = vec!["Term".to_string()];
    definition.extend(prefix_lines(children.clone(), ":   ", "    "));
    let mut div = vec!["::: note".to_string()];
    div.extend(children.iter().cloned());
    div.push(":::".to_string());
    vec![
        ("top level", join(children.clone())),
        ("block quote", prefixed("> ", "> ")),
        ("bullet list", prefixed("- ", "  ")),
        ("ordered list", prefixed("10. ", "    ")),
        ("task list", prefixed("- [ ] ", "  ")),
        ("footnote", prefixed("[^1]: ", "    ")),
        ("definition", join(definition)),
        ("fenced div", join(div)),
    ]
}

/// Returns the lines of the link reference definition of `label`.
fn reference_definition(label: &str) -> Vec<String> {
    match label {
        "ref-1" => vec!["[ref-1]: /url".into()],
        "ref-2" => vec!["[ref-2]: /path/to \"Title text\"".into()],
        "ref-3" => vec!["[ref-3]: <https://example.com/a b> 'single'".into()],
        _ => vec!["[ref-4]: /x".into(), "  \"title on next line\"".into()],
    }
}

/// The state of one generated document.
struct Generator {
    rng: Rng,
    /// Footnote labels with a reference.
    footnotes_used: BTreeSet<&'static str>,
    /// Footnote labels with a definition.
    footnotes_defined: BTreeSet<&'static str>,
    /// Link labels with a reference.
    references_used: BTreeSet<&'static str>,
    /// Link labels with a definition.
    references_defined: BTreeSet<&'static str>,
}

impl Generator {
    /// Returns the lines between two sibling blocks.
    fn separator(&mut self) -> Vec<String> {
        match self.rng.range(0, 99) {
            0..=74 => vec![String::new()],
            75..=89 => vec![String::new(), String::new()],
            _ => vec![" ".repeat(self.rng.range(1, 3))],
        }
    }

    /// Returns `count` sibling blocks at `depth`. With `paragraph_first`,
    /// the first block is a paragraph.
    fn blocks(&mut self, depth: usize, count: usize, paragraph_first: bool) -> Vec<String> {
        let mut out = Vec::new();
        for index in 0..count {
            if index > 0 {
                out.extend(self.separator());
            }
            if index == 0 && paragraph_first {
                out.extend(self.paragraph());
            } else {
                out.extend(self.block(depth, index == 0));
            }
        }
        out
    }

    /// Returns a container or a leaf block. `first` tells that the block is
    /// the first block of its parent.
    fn block(&mut self, depth: usize, first: bool) -> Vec<String> {
        let percent = if depth == 0 { 45 } else { 30 };
        if depth < MAX_DEPTH && self.rng.chance(percent) {
            self.container(depth + 1)
        } else {
            self.leaf(first)
        }
    }

    /// Returns a container with children at `depth`.
    fn container(&mut self, depth: usize) -> Vec<String> {
        match self.rng.range(0, 6) {
            0 => {
                let count = self.rng.range(1, 3);
                let children = self.blocks(depth, count, false);
                prefix_lines(children, "> ", "> ")
            }
            1 => {
                let marker = self.rng.pick(&["-", "*", "+"]);
                self.list(depth, |_, _| format!("{marker} "), "  ", false)
            }
            2 => self.list(depth, |index, _| format!("{}. ", 10 + index), "    ", false),
            3 => self.list(
                depth,
                |_, rng| rng.pick(&["- [ ] ", "- [x] "]).to_string(),
                "  ",
                true,
            ),
            4 => {
                let label = self.rng.pick(FOOTNOTE_LABELS);
                self.footnotes_defined.insert(label);
                let count = self.rng.range(1, 3);
                let children = self.blocks(depth, count, true);
                prefix_lines(children, &format!("[^{label}]: "), "    ")
            }
            5 => {
                let (first, rest) = if self.rng.chance(75) {
                    (":   ", "    ")
                } else {
                    (": ", "  ")
                };
                let mut out = vec![self.plain_words(1, 3)];
                if self.rng.chance(20) {
                    out.push(String::new());
                }
                let count = self.rng.range(1, 3);
                let children = self.blocks(depth, count, false);
                out.extend(prefix_lines(children, first, rest));
                out
            }
            _ => {
                let opener = self
                    .rng
                    .pick(&["::: note", ":::warning", "::: {.note #div-1}"]);
                let mut out = vec![opener.to_string()];
                let count = self.rng.range(1, 3);
                out.extend(self.blocks(depth, count, false));
                out.push(":::".to_string());
                out
            }
        }
    }

    /// Returns a list of 1 to 3 items with children at `depth`. `marker`
    /// gives the marker of an item from its index. `rest` is the prefix of
    /// the other lines of an item.
    fn list(
        &mut self,
        depth: usize,
        marker: impl Fn(usize, &mut Rng) -> String,
        rest: &str,
        task: bool,
    ) -> Vec<String> {
        let items = self.rng.range(1, 3);
        let loose = self.rng.chance(50);
        let mut out = Vec::new();
        for index in 0..items {
            if index > 0 && loose {
                out.push(String::new());
            }
            let count = self.rng.range(1, 2);
            let children = self.blocks(depth, count, task);
            let first = marker(index, &mut self.rng);
            out.extend(prefix_lines(children, &first, rest));
        }
        out
    }

    /// Returns a leaf block. The first block of a parent is not an indented
    /// code block.
    fn leaf(&mut self, first: bool) -> Vec<String> {
        loop {
            return match self.rng.range(0, 99) {
                0..=34 => self.paragraph(),
                35..=42 => self.fenced_code(),
                43..=48 if first => continue,
                43..=48 => self.indented_code(),
                49..=54 => self.html(),
                55..=62 => self.pipe_table(!first),
                63..=67 => self.grid_table(),
                68..=72 => {
                    let rule = ["***", "---", "___", "* * *", "- - -", "_____"];
                    vec![self.rng.pick(&rule).to_string()]
                }
                73..=79 => self.atx_heading(),
                80..=85 => self.setext_heading(),
                86..=91 => {
                    let label = self.rng.pick(REFERENCE_LABELS);
                    self.references_defined.insert(label);
                    reference_definition(label)
                }
                _ => self.caption(),
            };
        }
    }

    fn plain_words(&mut self, lo: usize, hi: usize) -> String {
        let count = self.rng.range(lo, hi);
        let words: Vec<&str> = (0..count).map(|_| self.rng.pick(PLAIN)).collect();
        words.join(" ")
    }

    /// Returns a word of a paragraph, and true when the word can start a
    /// line.
    fn word(&mut self) -> (String, bool) {
        let word = match self.rng.range(0, 99) {
            0..=45 => self.rng.pick(PLAIN).to_string(),
            46..=57 => return (self.rng.pick(BLOCK_START).to_string(), false),
            58..=60 => "` code span `".to_string(),
            61..=63 => "`a  b`".to_string(),
            64..=66 => "[link text](/a/b \"Link title\")".to_string(),
            67..=68 => self
                .rng
                .pick(&[
                    "[link](/a \"first\nsecond\")",
                    "[link](/a \"first  \nsecond\")",
                ])
                .to_string(),
            69..=71 => self
                .rng
                .pick(&[
                    "![alt text](img.png){width=50%}",
                    "![alt](img.png){#fig-1 .wide}",
                ])
                .to_string(),
            72..=74 => "<span class=\"a b\">x</span>".to_string(),
            75..=76 => self
                .rng
                .pick(&["<https://example.com/x>", "<a@example.org>"])
                .to_string(),
            77..=79 => {
                let label = self.rng.pick(FOOTNOTE_LABELS);
                self.footnotes_used.insert(label);
                format!("[^{label}]")
            }
            80..=82 => "[span words]{.cls}".to_string(),
            83..=85 => "non\u{a0}break".to_string(),
            86..=87 => "*two words*".to_string(),
            88..=89 => "**strong**".to_string(),
            90..=91 => "~~gone~~".to_string(),
            92..=94 => {
                let label = self.rng.pick(REFERENCE_LABELS);
                self.references_used.insert(label);
                format!("[ref text][{label}]")
            }
            _ => "dir\\".to_string(),
        };
        (word, true)
    }

    /// Returns a paragraph of 5 to 40 words. Its first word is a plain word.
    fn paragraph(&mut self) -> Vec<String> {
        let count = self.rng.range(5, 40);
        let mut text = self.rng.pick(PLAIN).to_string();
        let mut after_backslash = false;
        for index in 1..count {
            let (word, line_start) = self.word();
            let last = index + 1 == count;
            let separator = if after_backslash || !line_start {
                if self.rng.chance(5) {
                    "\t"
                } else {
                    " "
                }
            } else {
                match self.rng.range(0, 99) {
                    0..=71 => " ",
                    72..=76 => self.rng.pick(&["  ", "   "]),
                    77..=81 => "\t",
                    82..=93 => "\n",
                    94..=96 if !last => "  \n",
                    97..=99 if !last => "\\\n",
                    _ => " ",
                }
            };
            text.push_str(separator);
            after_backslash = word.ends_with('\\');
            text.push_str(&word);
        }
        text.split('\n').map(str::to_string).collect()
    }

    fn fenced_code(&mut self) -> Vec<String> {
        let fence = self.rng.pick(&["```", "~~~", "````"]);
        let info = self.rng.pick(&["", "rust", "text {#code-1}", "sh"]);
        let count = self.rng.range(1, 3);
        let mut body: Vec<String> = (0..count)
            .map(|_| {
                let line = ["let x = 1;", "  indented()", "a  b", "}"];
                self.rng.pick(&line).to_string()
            })
            .collect();
        if self.rng.chance(70) {
            let at = self.rng.range(0, body.len());
            body.insert(at, String::new());
        }
        if self.rng.chance(70) {
            let at = self.rng.range(0, body.len());
            let spaces = " ".repeat(self.rng.range(1, 3));
            body.insert(at, spaces);
        }
        let mut out = vec![format!("{fence}{info}")];
        out.extend(body);
        out.push(fence.to_string());
        out
    }

    fn indented_code(&mut self) -> Vec<String> {
        let count = self.rng.range(1, 3);
        let mut out: Vec<String> = (0..count)
            .map(|_| format!("    {}", self.rng.pick(&["code line", "x = 1", "  deeper"])))
            .collect();
        if out.len() > 1 && self.rng.chance(50) {
            let fill = if self.rng.chance(50) { "" } else { "      " };
            out.insert(1, fill.to_string());
        }
        out
    }

    fn html(&mut self) -> Vec<String> {
        let lines: &[&str] = match self.rng.range(0, 2) {
            0 => &["<div class=\"box\">", "html text", "</div>"],
            1 => &["<pre>", "keep  this", "", "   ", "</pre>"],
            _ => &["<!-- a comment -->"],
        };
        lines.iter().map(|line| line.to_string()).collect()
    }

    /// Returns a body cell of column `column`. `leading` tells that the row
    /// has a leading pipe.
    fn table_cell(&mut self, column: usize, leading: bool) -> String {
        let bare = column == 0 && !leading;
        let texts: &[&str] = if bare {
            &["a", "long cell text", "`code`", "x \\| y"]
        } else {
            &["a", "long cell text", "`code`", "x \\| y", ""]
        };
        let text = self.rng.pick(texts);
        let before = " ".repeat(self.rng.range(0, 2));
        let after = " ".repeat(self.rng.range(0, 2));
        if bare {
            format!("{text}{after}")
        } else {
            format!("{before}{text}{after}")
        }
    }

    /// Returns a pipe table. Each row other than the delimiter row can get
    /// 1 to 3 spaces before it. The header row gets them only with
    /// `indent_header`: on the line of a list marker, they change the
    /// content column of the item.
    fn pipe_table(&mut self, indent_header: bool) -> Vec<String> {
        let columns = self.rng.range(2, 3);
        let (leading, trailing) = match self.rng.range(0, 3) {
            0 | 1 => (true, true),
            2 => (false, false),
            _ => (true, false),
        };
        let row = |cells: Vec<String>| {
            let mut row = cells.join("|");
            if leading {
                row.insert(0, '|');
            }
            if trailing {
                row.push('|');
            }
            row
        };
        let header: Vec<String> = (0..columns)
            .map(|column| {
                let text = self.rng.pick(&["h", "head", "column"]);
                if column == 0 && !leading {
                    format!("{text} ")
                } else {
                    format!(" {text} ")
                }
            })
            .collect();
        let delimiter: Vec<String> = (0..columns)
            .map(|_| {
                let dashes = "-".repeat(self.rng.range(1, 5));
                match self.rng.range(0, 3) {
                    0 => dashes,
                    1 => format!(":{dashes}"),
                    2 => format!("{dashes}:"),
                    _ => format!(":{dashes}:"),
                }
            })
            .collect();
        let mut out = vec![row(header), row(delimiter)];
        for _ in 0..self.rng.range(1, 3) {
            let count = if self.rng.chance(10) {
                columns - 1
            } else {
                columns
            };
            let cells: Vec<String> = (0..count)
                .map(|column| self.table_cell(column, leading))
                .collect();
            out.push(row(cells));
        }
        for (index, line) in out.iter_mut().enumerate() {
            if index != 1 && (index > 0 || indent_header) && self.rng.chance(15) {
                line.insert_str(0, &" ".repeat(self.rng.range(1, 3)));
            }
        }
        out
    }

    fn grid_table(&mut self) -> Vec<String> {
        let columns = self.rng.range(2, 3);
        let rows = 1 + self.rng.range(1, 2);
        let texts: Vec<Vec<&str>> = (0..rows)
            .map(|_| {
                (0..columns)
                    .map(|_| self.rng.pick(&["g1", "cell", "long text"]))
                    .collect()
            })
            .collect();
        let widths: Vec<usize> = (0..columns)
            .map(|column| {
                let longest = texts.iter().map(|row| row[column].len()).max();
                longest.unwrap_or(0) + 2 + self.rng.range(0, 2)
            })
            .collect();
        let rule = |fill: &str| {
            let mut line = String::from("+");
            for width in &widths {
                line.push_str(&fill.repeat(*width));
                line.push('+');
            }
            line
        };
        let mut out = vec![rule("-")];
        for (index, row) in texts.iter().enumerate() {
            let mut line = String::from("|");
            for (text, width) in row.iter().zip(&widths) {
                line.push_str(&format!(" {text:<w$}|", w = width - 1));
            }
            out.push(line);
            out.push(rule(if index == 0 { "=" } else { "-" }));
        }
        out
    }

    fn atx_heading(&mut self) -> Vec<String> {
        let level = self.rng.range(1, 6);
        let mut line = format!("{} {}", "#".repeat(level), self.plain_words(1, 5));
        if self.rng.chance(20) {
            line.push_str(" `code`");
        }
        if self.rng.chance(25) {
            line.push_str(" {#head-1}");
        }
        if self.rng.chance(15) {
            line.push_str(" ##");
        }
        if self.rng.chance(30) {
            line.push_str(self.rng.pick(&["  ", " \t", "   "]));
        }
        vec![line]
    }

    fn setext_heading(&mut self) -> Vec<String> {
        let mut out = vec![self.plain_words(2, 6)];
        if self.rng.chance(30) {
            out.push(self.plain_words(1, 4));
        }
        let underline = ["===", "=", "---", "--", "======"];
        out.push(self.rng.pick(&underline).to_string());
        out
    }

    /// Returns a caption and its block, in either order.
    fn caption(&mut self) -> Vec<String> {
        let mut text = self.plain_words(2, 6);
        if self.rng.chance(30) {
            text.push_str(" {#cap-1}");
        }
        let (word, block) = match self.rng.range(0, 2) {
            0 => ("Table:", self.pipe_table(true)),
            1 => ("Listing:", self.fenced_code()),
            _ => ("Figure:", vec!["![alt](img.png)".to_string()]),
        };
        let caption = format!("{word} {text}");
        let mut out = Vec::new();
        if self.rng.chance(80) {
            out.push(caption);
            out.push(String::new());
            out.extend(block);
        } else {
            out.extend(block);
            out.push(String::new());
            out.push(caption);
        }
        out
    }
}

/// Returns `line` without the container prefix at its start: a block quote
/// marker, a list marker, or a footnote label, with the space after it.
fn container_prefix(line: &str) -> Option<&str> {
    if let Some(rest) = line.strip_prefix('>') {
        return Some(rest);
    }
    let end = if line.starts_with(['-', '*', '+']) {
        1
    } else if line.starts_with("[^") {
        line.find("]:")? + 2
    } else {
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || !line[digits..].starts_with('.') {
            return None;
        }
        digits + 1
    };
    let rest = &line[end..];
    rest.starts_with([' ', '\t']).then_some(rest)
}

/// Returns true when `line` can open a metadata block as line 0: after its
/// container prefixes, the line is only `-`.
fn opens_metadata(line: &str) -> bool {
    let mut rest = line.trim_start_matches([' ', '\t']);
    while let Some(next) = container_prefix(rest) {
        rest = next.trim_start_matches([' ', '\t']);
    }
    let rest = rest.trim_end_matches([' ', '\t']);
    !rest.is_empty() && rest.bytes().all(|b| b == b'-')
}

/// Returns a Markdown document for `seed`.
pub(crate) fn generate(seed: u64) -> String {
    let mut generator = Generator {
        rng: Rng(seed),
        footnotes_used: BTreeSet::new(),
        footnotes_defined: BTreeSet::new(),
        references_used: BTreeSet::new(),
        references_defined: BTreeSet::new(),
    };
    let count = generator.rng.range(2, 6);
    let mut lines = generator.blocks(0, count, false);
    for label in generator
        .footnotes_used
        .difference(&generator.footnotes_defined)
    {
        lines.push(String::new());
        lines.push(format!("[^{label}]: Note text."));
    }
    for label in generator
        .references_used
        .difference(&generator.references_defined)
    {
        lines.push(String::new());
        lines.extend(reference_definition(label));
    }
    if opens_metadata(&lines[0]) {
        lines.insert(0, String::new());
        lines.insert(0, "Text.".to_string());
    }
    let mut out = lines.join("\n");
    out.push('\n');
    if generator.rng.chance(10) {
        out = out.replace('\n', "\r\n");
    }
    let line_end = if out.contains("\r\n") { "\r\n" } else { "\n" };
    if generator.rng.chance(10) {
        let blank = generator.rng.pick(&["", "  ", "\t"]);
        out.insert_str(0, &format!("{blank}{line_end}"));
    }
    if generator.rng.chance(10) {
        out.insert_str(0, &format!("---{line_end}title: x{line_end}---{line_end}"));
    }
    out
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
    static MESSAGE: RefCell<Option<String>> = const { RefCell::new(None) };
}

static HOOK: Once = Once::new();

/// Runs `f`. Returns the panic message when `f` panics. The message does not
/// go to stderr.
fn catch_panic<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if QUIET.with(Cell::get) {
                MESSAGE.with(|message| *message.borrow_mut() = Some(info.to_string()));
            } else {
                previous(info);
            }
        }));
    });
    QUIET.with(|quiet| quiet.set(true));
    let result = std::panic::catch_unwind(AssertUnwindSafe(f));
    QUIET.with(|quiet| quiet.set(false));
    result.map_err(|_| {
        MESSAGE
            .with(|message| message.borrow_mut().take())
            .unwrap_or_default()
    })
}

/// The number of seeds of the generator test when `DOCBAKE_FMT_CASES` is not
/// set.
const DEFAULT_CASES: u64 = 500;

/// Returns the value of `DOCBAKE_FMT_CASES`, or `DEFAULT_CASES`.
pub(crate) fn case_count() -> u64 {
    cases(std::env::var("DOCBAKE_FMT_CASES"))
}

/// Returns the number in `value`, or `DEFAULT_CASES` when the variable is
/// not set. Panics when the value is not UTF-8 or not a number above 0.
fn cases(value: Result<String, VarError>) -> u64 {
    match value {
        Ok(value) => value
            .parse::<NonZeroU64>()
            .unwrap_or_else(|_| panic!("DOCBAKE_FMT_CASES is not a number above 0: {value:?}"))
            .get(),
        Err(VarError::NotPresent) => DEFAULT_CASES,
        Err(VarError::NotUnicode(value)) => {
            panic!("DOCBAKE_FMT_CASES is not UTF-8: {value:?}")
        }
    }
}

/// The result of a run of seeds.
#[derive(Default)]
pub(crate) struct Report {
    /// The number of seeds that ran.
    pub(crate) seeds: u64,
    /// Seeds whose input makes the parser panic, with the message.
    pub(crate) parser_panics: Vec<(u64, String)>,
    /// Seeds with a problem: the seed, the input, and one line for each
    /// problem.
    pub(crate) failed: Vec<(u64, String, Vec<String>)>,
    /// The number of problems of each kind.
    pub(crate) kinds: BTreeMap<&'static str, usize>,
}

/// Returns the kind name of `problem`.
fn problem_kind(problem: &Problem) -> &'static str {
    match problem {
        Problem::FormatError(_) => "format error",
        Problem::Changed { .. } => "changed",
        Problem::SecondFormatError(_) => "second format error",
        Problem::Unstable { .. } => "unstable",
    }
}

/// Runs `check_format` with `format` on the inputs of seeds `0..count`.
pub(crate) fn run_seeds(count: u64, format: impl Fn(&str) -> Result<String>) -> Report {
    let mut report = Report::default();
    for seed in 0..count {
        report.seeds += 1;
        let input = generate(seed);
        if let Err(message) = catch_panic(|| block_fingerprints(&input)) {
            report.parser_panics.push((seed, message));
            continue;
        }
        let problems = match catch_panic(|| check_format(&input, &format)) {
            Ok(problems) => {
                for problem in &problems {
                    *report.kinds.entry(problem_kind(problem)).or_default() += 1;
                }
                problems.iter().map(ToString::to_string).collect()
            }
            Err(message) => {
                *report.kinds.entry("panic").or_default() += 1;
                vec![format!("panic: {message}")]
            }
        };
        if !problems.is_empty() {
            report.failed.push((seed, input, problems));
        }
    }
    report
}

/// Prints each parser panic and each failed seed with its problems. Prints
/// the input (`{:?}`) of the first `inputs` failed seeds.
fn print_report(report: &Report, inputs: usize) {
    for (seed, message) in &report.parser_panics {
        eprintln!("seed {seed}: parser panic: {message}");
    }
    for (index, (seed, input, problems)) in report.failed.iter().enumerate() {
        eprintln!("seed {seed}:");
        if index < inputs {
            eprintln!("  input {input:?}");
        }
        for problem in problems {
            eprintln!("  {problem}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::env::VarError;
    use std::ffi::OsString;

    use anyhow::ensure;

    use super::{
        case_count, cases, catch_panic, generate, opens_metadata, print_report, run_seeds,
        DEFAULT_CASES,
    };
    use crate::fmt::edit::{LF_PARSE, NOT_ONE_PARAGRAPH};
    use crate::fmt::fingerprint::block_fingerprints;
    use crate::graph::build::split_front_matter;

    #[test]
    fn same_seed_gives_same_input() {
        assert_eq!(generate(7), generate(7));
        assert_ne!(generate(7), generate(8));
    }

    /// Returns true when a fingerprint of `input` has a metadata block.
    fn has_metadata(input: &str) -> bool {
        block_fingerprints(input)
            .iter()
            .flat_map(|fingerprint| fingerprint.lines())
            .any(|line| line.trim_start().starts_with("MetaBlock"))
    }

    #[test]
    fn metadata_line_in_a_container_is_found() {
        for line in [
            "---",
            "* ---",
            "> ---",
            "+ [^n2]: ---",
            "10. ---",
            "[^1]: ---",
        ] {
            assert!(has_metadata(&format!("{line}\nkey: 1\n---\n")), "{line}");
            assert!(opens_metadata(line), "{line}");
        }
        for line in ["alpha ---", "> alpha", ":::", "[^1]: alpha"] {
            assert!(!opens_metadata(line), "{line}");
        }
    }

    /// The front matter lines are empty lines for the parse, as in the
    /// format.
    #[test]
    fn generated_inputs_have_no_metadata_block() {
        for seed in 0..3000 {
            let input = generate(seed);
            let (front_matter, body) = split_front_matter(&input);
            let lines = front_matter.map_or(0, |text| text.matches('\n').count());
            let body = "\n".repeat(lines) + body;
            assert!(!has_metadata(&body), "seed {seed}: {input:?}");
        }
    }

    #[test]
    fn generated_inputs_have_each_construct() {
        let mut inputs = String::new();
        let mut fingerprints = String::new();
        let (mut front_matter, mut blank_first_line) = (false, false);
        for seed in 0..200 {
            let input = generate(seed);
            fingerprints.extend(block_fingerprints(&input));
            inputs.push_str(&input);
            front_matter |= split_front_matter(&input).0.is_some();
            blank_first_line |= input
                .lines()
                .next()
                .is_some_and(|line| line.trim_matches([' ', '\t', '\r']).is_empty());
        }
        let kinds: BTreeSet<&str> = fingerprints
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        let mut missing = Vec::new();
        for kind in [
            "Blockquote",
            "List",
            "ListItem",
            "FootnoteDefinition",
            "DefinitionList",
            "FencedDiv",
            "Paragraph",
            "CodeBlock",
            "HtmlBlock",
            "Table",
            "ThematicBreak",
            "Heading",
            "LinkReferenceDefinition",
            "Caption",
            "CodeSpan",
            "Link",
            "Image",
            "RawHtml",
            "FootnoteReference",
            "BracketedSpan",
            "HardBreak",
            "Emphasis",
            "Strong",
            "Strikethrough",
        ] {
            if !kinds.contains(kind) {
                missing.push(kind.to_string());
            }
        }
        for data in [
            "start=10",
            "task=Some(",
            " auto",
            "destination=\"/url\"",
            "destination=\"/path/to\"",
            "destination=\"https://example.com/a b\"",
            "destination=\"/x\"",
            "RawHtml value=\"<span class=\\\"a b\\\">\"",
            "@width=\"50%\"",
        ] {
            if !fingerprints.contains(data) {
                missing.push(data.to_string());
            }
        }
        let lines: Vec<&str> = fingerprints.lines().map(str::trim_start).collect();
        let grid_cell = lines
            .windows(2)
            .any(|pair| pair[0].starts_with("TableCell") && pair[1] == "Text \"g1\"");
        if !grid_cell {
            missing.push("grid table cell".to_string());
        }
        let indented_code = ["value=\"code line", "value=\"x = 1"]
            .iter()
            .any(|value| fingerprints.contains(&format!("CodeBlock info=\"\" {value}")));
        if !indented_code {
            missing.push("indented code block".to_string());
        }
        if !front_matter {
            missing.push("front matter".to_string());
        }
        if !blank_first_line {
            missing.push("blank first line".to_string());
        }
        // A table row with 1 or 3 spaces before it. No container of the
        // generator has this indent.
        let indented_row = inputs
            .lines()
            .any(|line| line.starts_with(" |") || line.starts_with("   |"));
        if !indented_row {
            missing.push("indented table row".to_string());
        }
        // A hard break that is not of two spaces ends an input line with a
        // backslash.
        let hard_breaks = lines.iter().filter(|line| **line == "HardBreak").count();
        let backslash_ends = inputs.lines().filter(|line| line.ends_with('\\')).count();
        if hard_breaks <= backslash_ends {
            missing.push("hard break of two spaces".to_string());
        }
        for text in ["\t", "\u{a0}", "\\\n", "\n===", "\r\n"] {
            if !inputs.contains(text) {
                missing.push(format!("{text:?}"));
            }
        }
        assert!(missing.is_empty(), "missing: {missing:?}");
    }

    #[test]
    fn case_count_rejects_a_bad_value() {
        assert_eq!(cases(Err(VarError::NotPresent)), DEFAULT_CASES);
        assert_eq!(cases(Ok("20".to_string())), 20);
        for value in [
            Ok("0".to_string()),
            Ok("x".to_string()),
            Err(VarError::NotUnicode(OsString::from("x"))),
        ] {
            let message = catch_panic(|| cases(value)).unwrap_err();
            assert!(message.contains("DOCBAKE_FMT_CASES"), "{message}");
        }
    }

    #[test]
    fn catch_panic_returns_value() {
        assert_eq!(catch_panic(|| 3), Ok(3));
    }

    #[test]
    fn catch_panic_returns_message() {
        let message = catch_panic(|| -> u32 { panic!("test panic {}", 1) }).unwrap_err();
        assert!(message.contains("test panic 1"), "{message}");
    }

    /// A block that is not formatted fails the check, except a paragraph
    /// with the reason LF_PARSE or NOT_ONE_PARAGRAPH. A pipe table in a file
    /// with CRLF line ends parses as a paragraph. Its LF form is a table
    /// (LF_PARSE). When the delimiter row is the last line, the content
    /// without its last line end is a table (NOT_ONE_PARAGRAPH). A list item
    /// that closes too early leaves its content as a paragraph at the top
    /// level, and that content alone is a block of other kind
    /// (NOT_ONE_PARAGRAPH).
    #[test]
    fn generated_inputs_pass_the_check() {
        let report = run_seeds(case_count(), |s| {
            let formatted = crate::fmt::format_markdown(s)?;
            ensure!(
                formatted
                    .not_formatted
                    .iter()
                    .all(|block| block.reason == LF_PARSE || block.reason == NOT_ONE_PARAGRAPH),
                "blocks are not formatted: {:?}",
                formatted.not_formatted
            );
            Ok(formatted.text)
        });
        print_report(&report, usize::MAX);
        assert!(
            report.failed.is_empty(),
            "{} of {} seeds have a problem",
            report.failed.len(),
            report.seeds
        );
    }

    #[test]
    #[ignore = "prints the problem count of the current formatter"]
    fn current_formatter_generated_problems() {
        let report = run_seeds(case_count(), crate::fmt::engine::print_markdown);
        print_report(&report, 10);
        for (kind, count) in &report.kinds {
            println!("generated: {count} problems of kind {kind}");
        }
        println!(
            "generated: {} seeds, {} with a problem, {} parser panics",
            report.seeds,
            report.failed.len(),
            report.parser_panics.len()
        );
    }
}
