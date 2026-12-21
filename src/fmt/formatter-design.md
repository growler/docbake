# Formatter Design

## Goals and Scope

The formatter applies a small set of layout rules to Markdown source files. It
processes one Markdown file or all `.md` files under a directory. It does not
expand includes and does not resolve links. Each file is formatted alone.

`docbake fmt` writes the formatted files. `docbake fmt --check` writes no file.
It prints a diff for each file that needs a format. `docbake translate` formats
each target file that it writes with the same function,
`format_markdown_with_warnings` (`src/fmt/mod.rs`). This function writes the
caption warnings to stderr. The public library function `format_markdown` gives
the same result and writes nothing to stderr.

## Principles

1. The output is the source with a list of edits. The engine copies each byte
   that no edit covers.
2. A rule changes only the text that it owns. Each rule gets its positions from
   the AST of the parser. No rule finds Markdown syntax with its own scan.
3. Each rule is a list of permitted changes. A construct that a rule does not
   know stays as it is in the source.
4. The parser is the judge. The engine parses its output and compares it with
   the source. If a block is different, the engine removes the edits of that
   block.

Thus an unknown case gives a block that stays as it is in the source.

## Terms

edit
:   A byte range of the source and the text that replaces it.

rule
:   A function that reads the source and its AST and gives edits.

unit
:   A top-level block of the document, with all lines up to the first line of
    the next top-level block. The lines before the first block are part of the
    first unit. Each edit is in one unit.

protected line
:   A source line that no whitespace rule changes: a front matter line, a line
    of a code block, an HTML block, a metadata block, a diagram, or a table of
    each kind, and a paragraph line.

## Engine Steps

`format_source` (`src/fmt/edit/mod.rs`) formats one file in these steps:

1. Divide the input into front matter and body (`split_front_matter`).
2. Parse the text with the front matter bytes as spaces, with
   `crate::markdown::markdown_parser()` and `CaptionAstTransformer`. Thus each
   front matter line is a blank line, and each offset is a source offset.
3. Stop with an error when the body starts with a metadata block, or when the
   start lines of the top-level blocks do not increase.
4. Find the units and the protected lines.
5. Run each rule. Two edits must not cover the same byte, and an edit must not
   be in two units.
6. Apply the edits to the source. The result is the candidate.
7. Do the document check on the candidate.
8. When the check finds bad units, remove their edits and go to step 6.
9. Give the candidate and the list of blocks that are not formatted.

The engine copies the front matter bytes and the line ends. A new line break
gets the line end of the first line of the file, or LF when the file has no line
end. A file with CRLF line ends keeps them.

All parses use one thread-local parser (`PARSER` in `fmt::fingerprint`, through
`parse` and `parse_with_warnings`).

## Rules

final-line-end
:   The output ends with one line end. Blank lines at the end of the file are
    removed when they are not protected. This is the one rule that can change a
    protected line.

blank-line
:   A line of only spaces and tabs becomes an empty line. A run of two or more
    such lines becomes one empty line. The run from the start of the body to the
    first block is removed. The body starts after the front matter, or at the
    start of the file. In a file without front matter, the run stays one empty
    line when the text from the first block parses to other blocks: a first line
    of `-` characters starts front matter or a metadata block.

trailing-space
:   Spaces and tabs at the end of an ATX heading line are removed.

reflow
:   A paragraph is wrapped at 80 columns (`src/fmt/edit/reflow.rs`). The rule
    divides the paragraph into words, wrap points, and fixed breaks. A wrap
    point is a run of spaces and tabs in a Text node, or a soft line break, and
    becomes one space or one line break. A fixed break is a hard line break, or
    a line end in a code span, raw HTML, a link title, or an attribute value. It
    stays. Each continuation line gets the prefix of its containers. The rule
    asks the parser about each new line start, and parses the old and the new
    paragraph content before it makes the edit.

table
:   A pipe table is aligned (`src/fmt/edit/table.rs`). The rule pads each cell
    to the column width and writes the delimiter row from the column alignment.
    It copies the raw cell text. It removes the spaces and tabs before a row
    that come after the prefix of the delimiter row, when a parse of the
    document shows that the table stays the same. Grid tables and multiline
    tables get no edit.

The reflow rule and the table rule write lines without trailing spaces.

## Fingerprint and Document Check

`fmt::fingerprint` gives one fingerprint for each top-level block. A fingerprint
holds the kind name, the data, and the attributes of each node, and the text of
the Text nodes in one normal form: adjacent Text nodes are joined, a soft line
break is a space, and a run of spaces and tabs is one space. A hard line break
is a separate item. A fingerprint has no positions. Two documents are the same
document when their fingerprint lists are equal.

The document check gives two guarantees:

- The output is the same document as the source. A unit is bad when its
  fingerprint in the candidate is different.
- A second format does not change a unit that the first format changed. A unit
  with applied edits is bad when the rules give an edit in the same unit of the
  candidate.

When a bad unit has no edits, the engine removes the edits of the next unit with
edits, or else of the nearest unit before it with edits.

## Blocks That Are Not Formatted

A block stays as it is in the source when a rule cannot format it, or when the
document check removes its edits. `Formatted::not_formatted` lists each such
block with its source line and a reason, for example "the format changes the
parsed block" or "the rule does not copy a tab in this container prefix".

`docbake fmt` prints one line on stderr for each block:

```text
warning: <file>:<line>: the block is not formatted: <reason>
```

`docbake translate` writes the same line to its output and adds it to the
warning count. The line is a line of the file after the command:
`Formatted::output_line` adds the line changes of the edits before the block.
With `--check`, the file does not change, so the line is the source line. A
warning does not change the exit status.

## Caption Warnings

`CaptionAstTransformer` writes a warning to stderr for each caption paragraph
without a block to caption. The engine parses each text more than one time. Only
the first parse of the source (`Document::source`) uses a transform with
warnings. The parses of the candidates, the line parses, and the paragraph
checks are quiet. Thus each caption warning of a file comes one time. The graph
output uses `format_source_quietly`, because the build parse of the source files
writes the caption warnings.

## Check Mode

`docbake fmt --check <path>` computes the formatted output in memory and prints
a unified diff for each changed file. It exits with a non-zero status when at
least one file needs a format.

Diff rendering uses the `similar` crate:

- non-terminal output: plain unified diff;
- terminal output (`stdout` is a terminal): ANSI-colored inline highlights.

## Graph Output

`docbake build -f markdown` writes one document from many files. It expands
includes, changes link destinations, adds heading IDs, and collects footnotes.
This work uses the printer (`MarkdownFmtRenderer`, `src/fmt/renderer/`). The
printer writes the document from the AST, each paragraph without a wrap and each
pipe table without padding (`MarkdownFmtRenderer::for_graph`). `post_process`
(`src/fmt/engine.rs`) removes the printer markers, trailing whitespace, and
extra blank lines. Then `format_source_quietly` formats the text with the rules
of the engine.

`docbake build -f markdown` prints the warning line for each block that is not
formatted. The file is the output file, and the line is a line of the output
file. A format error stops the build.

## Module Layout

- `src/fmt/mod.rs`: `format_markdown` (public, writes no caption warnings) and
  `format_markdown_with_warnings` (the `fmt` command and `translate`).
- `src/fmt/command.rs`: the `fmt` command and the warning line (feature `cli`).
- `src/fmt/fingerprint.rs`: the parser of the engine and the fingerprints.
- `src/fmt/edit/mod.rs`: the edit type, the units, the engine steps, the
  document check.
- `src/fmt/edit/lines.rs`: the line index and the protected lines.
- `src/fmt/edit/whitespace.rs`: the final-line-end, blank-line, and
  trailing-space rules.
- `src/fmt/edit/reflow.rs`: the reflow rule.
- `src/fmt/edit/table.rs`: the table rule.
- `src/fmt/diff.rs`, `src/fmt/discovery.rs`: the diff of check mode and the file
  list.
- `src/fmt/check.rs`, `src/fmt/corpus.rs`, `src/fmt/generate.rs`: test code
  (`#[cfg(test)]`): the check of the two conditions (same fingerprints, stable
  second format), the corpus of known inputs, and the input generator.
- `src/fmt/engine.rs`, `src/fmt/renderer/`, `src/fmt/rules.rs`: the printer of
  the graph output (feature `cli` or test builds), and `reject_meta_block` of
  the engine. `src/fmt/rules.rs` has the constants of `post_process`.
