# Tables {#tables}

Docbake has three table syntaxes. Each syntax accepts a caption, and each output
format shows the same rows and columns. This chapter helps you to select a
syntax and gives the rules of each one.

| Content of the table                      | Syntax                               |
| ----------------------------------------- | ------------------------------------ |
| Short cells, each row on one line         | [Pipe table](#pipe-tables)           |
| Cells with long text                      | [Multiline table](#multiline-tables) |
| Merged cells, or more than one header row | [Grid table](#grid-tables)           |

A cell of any syntax contains inline markup only: emphasis, code spans, links,
and images. A list, a code block, or a second paragraph in a cell becomes plain
inline text. To start a new line in a cell, refer to [Hard line breaks in
cells](#tables-line-breaks).

Put an empty line before each table and after each table.

:::warning
Do not start a cell line with `-`, `+`, `=`, or a number and a period. PDF
output shows such a line as a list item or as a heading.
:::

## Pipe tables {#pipe-tables}

In a pipe table, the `|` character divides the cells. The first row is the
header. The second row is the delimiter row: it has one or more `-` characters
for each column. Each later row is a body row.

A `:` character in the delimiter row sets the alignment of the column: `:---` is
left, `---:` is right, and `:---:` is center.

~~~markdown
| Item    | Price | In stock |
| :------ | ----: | :------: |
| SRV-001 |   100 |   yes    |
| SRV-002 |  1200 |    no    |
~~~

:::related
# Result

| Item    | Price | In stock |
| :------ | ----: | :------: |
| SRV-001 |   100 |   yes    |
| SRV-002 |  1200 |    no    |
:::

These rules apply to a pipe table:

- Each row uses one line of the source.
- The `|` characters at the start and at the end of a row are optional.
- You do not have to align the `|` characters. The `fmt` command aligns them.
- If a body row has too few cells, Docbake adds empty cells. If a body row has too
  many cells, Docbake ignores the cells at the end.

To put the `|` character in a cell, write `\|`. Only HTML output removes the
backslash. Refer to [Backslash escapes](text.md#text-escapes) in the chapter
Text. In a multiline table, the `|` character is plain text in all output
formats.

:::warning
Do not write `\|` in a code span of a pipe table. The `fmt` command removes the
backslash. Refer to the `fmt` section of [Command line](../builder/cli.md#fmt).
:::

## Multiline tables {#multiline-tables}

In a multiline table, the text of a cell can use more than one line of the
source. Lines of dashes mark the table and its columns. An empty line divides
the body rows. The syntax is compatible with the multiline tables of
[Pandoc](https://pandoc.org/demo/example33/8.9-tables.html).

### Table with a header {#tables-multiline-header}

A table with a header has these parts:

1. A continuous line of dashes.
2. The header lines.
3. A column line: one group of dashes for each column, with spaces between the
   groups.
4. The body rows, with an empty line between them.
5. A continuous line of dashes.

~~~markdown
-------------------------------------------------------------------
  Centered   Default     Right Left
   column    alignment
------------ --------- ------- ------------------------------------
   First     row          12.0 An example of a row that uses
                               more than one physical line.

   Second    row           5.0 One more row. Note the empty line
                               between the rows.
-------------------------------------------------------------------
~~~

:::related
# Result

-------------------------------------------------------------------
  Centered   Default     Right Left
   column    alignment
------------ --------- ------- ------------------------------------
   First     row          12.0 An example of a row that uses
                               more than one physical line.

   Second    row           5.0 One more row. Note the empty line
                               between the rows.
-------------------------------------------------------------------
:::

Do not put this table at the start of a file that has no front matter. Docbake
reads a line of dashes at the top of a file as the start of the front matter.
The build then stops with the message `invalid YAML front matter`.

### Table without a header {#tables-multiline-headerless}

If the table starts with a column line, the table has no header. All rows are
body rows. A column line or a continuous line of dashes ends the table.

~~~markdown
------------ ----------- ------- ------------------------------------
First        row            12.0 An example of a multiline row
                                 without a header.

Second       row             5.0 One more row.
---------------------------------------------------------------------
~~~

:::related
# Result

------------ ----------- ------- ------------------------------------
First        row            12.0 An example of a multiline row
                                 without a header.

Second       row             5.0 One more row.
---------------------------------------------------------------------
:::

### Column borders and alignment {#tables-multiline-columns}

Each group of dashes in the column line sets the borders of one column. Keep the
text of a column between the first dash and the last dash of its group. Docbake
can remove text that goes across a border from the output. If the text is too
long, make the group of dashes longer. The last column is an exception: text
after its last dash stays in the column.

Docbake counts one column for each character. Cyrillic text or text with
accented letters aligns as you see it in an editor with a monospace font.

The position of the header text in its group of dashes sets the alignment of the
column. A table without a header uses the first body row.

Table: Alignment of a column in a multiline table {#tables-multiline-alignment}

| Position of the text in the group of dashes               | Alignment |
| --------------------------------------------------------- | --------- |
| Starts at the first dash and ends before the last dash    | Left      |
| Starts after the first dash and ends at the last dash     | Right     |
| Starts after the first dash and ends before the last dash | Center    |
| Starts at the first dash and ends at the last dash        | Default   |

:::warning
Make sure that at least one body row uses two lines. If each body row uses one
line, the `fmt` command joins the rows. Refer to the `fmt` section of [Command
line](../builder/cli.md#fmt).
:::

## Grid tables {#grid-tables}

A grid table draws the border of each cell with the `+`, `-`, `=`, and `|`
characters. A cell can use more than one line, and you can merge cells. The
syntax is compatible with the grid tables of
[Pandoc](https://pandoc.org/demo/example33/8.9-tables.html).

### Basic form {#tables-grid-basic}

A `+---+---+` line is the top border, and the same line is the bottom border. A
`+===+===+` line divides the header from the body. A `+---+---+` line divides
the body rows.

~~~markdown
+----------+---------------+---------------+
| Format   | Output        | External tool |
+==========+===============+===============+
| `page`   | One HTML file | None          |
+----------+---------------+---------------+
| `pdf`    | One PDF file  | Typst         |
+----------+---------------+---------------+
~~~

:::related
# Result

+----------+---------------+---------------+
| Format   | Output        | External tool |
+==========+===============+===============+
| `page`   | One HTML file | None          |
+----------+---------------+---------------+
| `pdf`    | One PDF file  | Typst         |
+----------+---------------+---------------+
:::

A table without a `+===+` line has no header. All rows are body rows.

### Cells with more than one line {#tables-grid-multiline}

If no `+---+` line divides two content lines, the two lines are one row. Docbake
joins the lines of each cell into one paragraph.

~~~markdown
+--------------+---------------------------------+
| Parameter    | Description                     |
+==============+=================================+
| `max-retry`  | Maximum number of retries after |
|              | a temporary error. The default  |
|              | value is `3`.                   |
+--------------+---------------------------------+
| `timeout`    | Timeout of one request in       |
|              | milliseconds.                   |
+--------------+---------------------------------+
~~~

:::related
# Result

+--------------+---------------------------------+
| Parameter    | Description                     |
+==============+=================================+
| `max-retry`  | Maximum number of retries after |
|              | a temporary error. The default  |
|              | value is `3`.                   |
+--------------+---------------------------------+
| `timeout`    | Timeout of one request in       |
|              | milliseconds.                   |
+--------------+---------------------------------+
:::

### Column alignment {#tables-grid-alignment}

A `:` character next to a `+` character in a border line sets the alignment of
the column: `+:---+` is left, `+---:+` is right, `+:---:+` is center, and
`+---+` is the default. Docbake uses the first border line that has `:`
characters. In a table with a header, put them in the `+===+` line. In a table
without a header, put them in the top border.

~~~markdown
+----------+----------+------------+
| Left     |    Right |   Center   |
+:=========+=========:+:==========:+
| a        |        b |     c      |
+----------+----------+------------+
~~~

:::related
# Result

+----------+----------+------------+
| Left     |    Right |   Center   |
+:=========+=========:+:==========:+
| a        |        b |     c      |
+----------+----------+------------+
:::

### Column spans {#tables-grid-colspan}

To merge two cells that are side by side, remove the `|` character between them
in the content line. Always write the `|` characters at the start and at the end
of the line. All content lines of one row must have the `|` characters at the
same positions.

In this example, `Contact details` spans columns 2 and 3 of the header. The last
body row spans all three columns.

~~~markdown
+--------------+---------------+--------------+
| Employee     | Contact details              |
+--------------+---------------+--------------+
| Name         | Email         | Phone        |
+==============+===============+==============+
| Alice Smith  | a@example.com | +1 555 000-1 |
+--------------+---------------+--------------+
| Bob Jones    | b@example.com | +1 555 000-2 |
+--------------+---------------+--------------+
| All data is valid as of January 1           |
+--------------+---------------+--------------+
~~~

:::related
# Result

+--------------+---------------+--------------+
| Employee     | Contact details              |
+--------------+---------------+--------------+
| Name         | Email         | Phone        |
+==============+===============+==============+
| Alice Smith  | a@example.com | +1 555 000-1 |
+--------------+---------------+--------------+
| Bob Jones    | b@example.com | +1 555 000-2 |
+--------------+---------------+--------------+
| All data is valid as of January 1           |
+--------------+---------------+--------------+
:::

### Row spans {#tables-grid-rowspan}

To make a cell span two or more rows, change the border line below the cell.
Replace its `-` characters with spaces. Keep the `+` character at each column
border.

In this example, the `Alice Smith` cell spans two rows. In the `+ +---+` line,
the spaces continue the left cell and the dashes close the right cell.

~~~markdown
+--------------+-----------------+
| Employee     | Contact         |
+==============+=================+
| Alice Smith  | a@example.com   |
+              +-----------------+
|              | +1 555 000-1    |
+--------------+-----------------+
| Bob Jones    | b@example.com   |
+--------------+-----------------+
~~~

:::related
# Result

+--------------+-----------------+
| Employee     | Contact         |
+==============+=================+
| Alice Smith  | a@example.com   |
+              +-----------------+
|              | +1 555 000-1    |
+--------------+-----------------+
| Bob Jones    | b@example.com   |
+--------------+-----------------+
:::

### Rules for grid tables {#tables-grid-rules}

- All `+` and `|` characters of a column border must be at the same position in
  each line.
- An empty line ends the table. Do not put an empty line between the top border
  and the bottom border.
- The top border and the bottom border are necessary.
- A row span cannot go across the `+===+` line between the header and the body.

:::warning
A grid table with a syntax error becomes a paragraph of plain text. Docbake
prints no error message for the table. If the table has a caption, Docbake
prints `warning: caption paragraph has no adjacent captionable block`. Build the
document and look at each grid table that you add before you use `fmt`.
:::

## Table captions {#table-caption}

A caption gives a table of any syntax a title and an identifier (ID), so that
you can make a link to the table. Write the caption as a paragraph that starts
with `Table:`, directly before the table.

~~~markdown
Table: Standards in use {#rfc-table}

| RFC      | Description             |
| -------- | ----------------------- |
| RFC 2822 | Internet Message Format |

The [table](#rfc-table) lists the standards.
~~~

:::related
# Result

Table: Standards in use {#rfc-table}

| RFC      | Description             |
| -------- | ----------------------- |
| RFC 2822 | Internet Message Format |

The [table](#rfc-table) lists the standards.
:::

From a different file, write the path before the ID:
`[table](tables.md#rfc-table)`. [Captions](links.md#captions) in the chapter
Links and footnotes gives the other rules: the ID without `{#id}`, the position
of a caption, and its form in each output format.

## Hard line breaks in cells {#tables-line-breaks}

Without a marker, Docbake joins the lines of a cell into one paragraph. To start
a new line at a specified position in a cell, use one of these markers:

A backslash (`\`) at the end of a cell line
:   Docbake removes the backslash and starts a new line. This marker applies to
    multiline tables and grid tables. Two backslashes (`\\`) do not make a line
    break.

The inline HTML tag `<br>`, `<br/>`, or `<br />`
:   Docbake starts a new line at the tag. This marker applies to all three table
    syntaxes. The tag is not case-sensitive.

~~~markdown
---------------------------------------------------------
Parameter            Description
-------------------- ------------------------------------
`retry.backoff`      Delay between retries.\
                     The start value is 100 ms.

`retry.max`          At most 10 retries.
---------------------------------------------------------

| Parameter   | Description                                   |
| ----------- | --------------------------------------------- |
| `retry.max` | At most 10 retries.<br>Then the client stops. |
~~~

:::related
# Result

---------------------------------------------------------
Parameter            Description
-------------------- ------------------------------------
`retry.backoff`      Delay between retries.\
                     The start value is 100 ms.

`retry.max`          At most 10 retries.
---------------------------------------------------------

| Parameter   | Description                                   |
| ----------- | --------------------------------------------- |
| `retry.max` | At most 10 retries.<br>Then the client stops. |
:::

The line break is visible in HTML, PDF, and DOCX output and on a Confluence
page.

:::warning
Use `<br>` only in pipe tables. In multiline tables and grid tables, the `fmt`
command replaces the tag and can divide the row. Refer to the `fmt` section of
[Command line](../builder/cli.md#fmt).
:::

## Tables in each output format {#tables-output}

All output formats keep the header rows, the column alignment, the column spans,
and the row spans. The widths and the header are different:

HTML
:   The table has the width of the text. The browser sets the column widths from the
    content. The built-in theme shows the header text in uppercase letters.

PDF
:   Typst sets the column widths from the content. The header text is bold. The
    header rows show again at the top of each page of a long table.

DOCX
:   The table has the width of the text. The columns of a pipe table have equal
    widths. The columns of a multiline table or a grid table get widths in
    proportion to their widths in the source. The header is as in PDF output.

Confluence
:   Docbake sets no widths.

Markdown
:   The table keeps its source syntax, with aligned columns.

## Related topics {#tables-related}

- [Lists](lists.md#definition-lists) -- definition lists, an alternative to a
  table with two columns.
- [Links and footnotes](links.md) -- captions, identifiers, and links.
- [Text](text.md#text-inline-markup) -- the inline markup that you can use in a
  cell.
