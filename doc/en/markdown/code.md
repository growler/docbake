# Code blocks {#code-blocks}

A code block shows full lines of source code, commands, or terminal output. A
code span shows a name or a value in a sentence. This chapter gives the syntax
of the two elements, and the Docbake extensions for code blocks: syntax
highlighting, identifiers, line numbers, and captions.

## Fenced code blocks {#code-fenced}

A line of three or more backticks (```` ``` ````) or tildes (`~~~`) starts a
code block. This line is the opening fence. A second line of the same characters
ends the block. The output shows the text between the fences as it is. Markup
and backslash escapes have no effect there.

To get syntax highlighting, write the language name directly after the opening
fence:

~~~markdown
```rust
fn main() {
    println!("Hello, world!");
}
```
~~~

:::related
# Result

```rust
fn main() {
    println!("Hello, world!");
}
```
:::

The closing fence has the same character as the opening fence, and the same
number of characters or more. A code block without a language name is plain
text.

If the code contains a fence line, use a longer fence for the block, or use the
other fence character. In this example, a block with four backticks contains a
block with three backticks:

~~~~~markdown
````markdown
```rust
fn main() {}
```
````
~~~~~

:::related
# Result

````markdown
```rust
fn main() {}
```
````
:::

## Code spans {#code-spans}

A code span shows a short piece of code in a sentence. Put the code between two
backticks. If the code contains a backtick, use two backticks on each side and a
space before and after the code.

~~~markdown
Call the `main()` function.

The literal `` `backtick` `` in code.
~~~

:::related
# Result

Call the `main()` function.

The literal `` `backtick` `` in code.
:::

Markup and backslash escapes have no effect in a code span.

## Syntax highlighting {#code-highlighting}

Docbake highlights a code block when the opening fence has a language name. The
language name is the first word after the fence.

~~~markdown
```yaml
title: User Guide   # the document title
version: 1.0.0
```
~~~

:::related
# Result

```yaml
title: User Guide   # the document title
version: 1.0.0
```
:::

HTML
:  Docbake highlights the code with the default syntax set of the `syntect`
   library. The style sheet of the theme sets the colors. Refer to [Syntax
   highlighting](../builder/theme-dev.md#custom-themes-highlighting) in the
   chapter Custom themes.

PDF
:  Typst highlights the code. The set of languages is the set that Typst
   supports.

DOCX
:  The code is plain text in the `CodeBlock` paragraph style. There is no
   highlighting.

Confluence
:  The code block becomes a Confluence code macro with the language name.

For HTML output, the language name can be a name or a file extension, in
uppercase or lowercase letters. These names are examples of names that give
highlighting: `bash`, `c`, `cpp`, `cs`, `css`, `diff`, `go`, `html`, `java`,
`javascript`, `json`, `makefile`, `markdown`, `python`, `ruby`, `rust`, `sql`,
`xml`, and `yaml`.

If the syntax set does not contain the language, HTML output shows the code as
plain text. The build continues without an error. For example, the names `toml`,
`typescript`, and `dockerfile` give plain text in HTML output.

## Extended info string {#extended-info-string}

The info string is the text after the opening fence. It can have three parts in
this sequence:

1. The language name.
2. A description.
3. [Attributes](#code-block-attributes) in curly brackets.

Docbake makes the identifier (ID) of the code block from the description. It
uses the same rules as for [heading identifiers](text.md#text-heading-ids). You
can then make a link to the code block.

~~~markdown
```rust Basic function
fn basic() {}
```

Refer to the [basic function example](#basic-function).
~~~

:::related
# Result

```rust Basic function
fn basic() {}
```

Refer to the [basic function example](#basic-function).
:::

- The output does not show the description.
- The first word of the info string is always the language name. For a block
  without highlighting, write `text` before the description.
- A code block without a description and without an explicit ID has no ID.
- In DOCX output, a link to the ID of a code block is plain text. Add a
  [caption](#code-block-caption) and link to the ID of the caption. Refer to
  [Links in DOCX output](links.md#links-docx).

## Code block attributes {#code-block-attributes}

A code block accepts attributes in curly brackets. Write them at the end of the
info string, after the language name and the description. For the attribute
syntax, refer to [Attributes](links.md#links-attributes).

~~~markdown
```python HTTP client {#http-example .important data-version="2"}
import requests
```
~~~

An explicit ID has priority over the description: Docbake then makes no ID from
the description. HTML output writes the ID, the classes, and the other
attributes on the `<pre>` element:

~~~html
<pre style="overflow: auto;" id="http-example" class="important" data-version="2">
  <code class="language-python">...</code>
</pre>
~~~

Two attributes have a function in Docbake: `start` and `.as-code`.

### Line numbers {#code-line-numbers}

The `start` attribute adds line numbers to the code block. Its value is the
number of the first line.

~~~~markdown
~~~rust {start=1}
fn main() {
    println!("Hello, world!");
}
~~~
~~~~

:::related
# Result

~~~rust {start=1}
fn main() {
    println!("Hello, world!");
}
~~~
:::

To show a part of a file, set `start` to the number of its first line, for
example `{start=120}`. HTML and PDF output show the line numbers.

DOCX
:  The code block has no line numbers.

Confluence
:  The code block has no line numbers.

### Diagram source as code {#code-as-code}

Docbake converts a code block with the language `plantuml`, `mermaid`, `typst`,
or `d2` to a diagram. To show the source of the diagram as a code block, add the
class `.as-code`.

~~~~markdown
~~~mermaid {.as-code}
graph LR
    A --> B
~~~
~~~~

:::related
# Result

~~~mermaid {.as-code}
graph LR
    A --> B
~~~
:::

Refer to [Diagram source as code](diagrams.md#show-diagram-code) in the chapter
Diagrams.

## Code block captions {#code-block-caption}

A caption gives a title and an ID to a code block. Write a paragraph that starts
with `Listing:` directly before the code block, with an empty line between them.

~~~markdown
Listing: Example of the main function {#listing-main}

```rust
fn main() {
    println!("Hello, world!");
}
```

Refer to the [listing](#listing-main).
~~~

:::related
# Result

Listing: Example of the main function {#listing-main}

```rust
fn main() {
    println!("Hello, world!");
}
```

Refer to the [listing](#listing-main).
:::

For the rules of captions and their form in each output format, refer to
[Captions](links.md#captions).

## Indented code blocks {#code-indented}

Lines that start with four or more spaces also make a code block. Put an empty
line before the first indented line.

~~~markdown
Example output:

····$ echo ok
····ok

The text continues.
~~~

In this listing, each `·` character shows one space.

:::related
# Result

Example output:

    $ echo ok
    ok

The text continues.
:::

An indented code block has no language, no ID, and no attributes, so it has no
syntax highlighting and no line numbers.

:::tip
Use fenced code blocks. The fences show the limits of the code clearly, and the
info string gives the language.
:::

## Related topics {#code-related}

- [Diagrams](diagrams.md) -- code blocks that become diagrams.
- [Links and footnotes](links.md) -- links to the ID of a code block or a
  caption.
- [Custom themes](../builder/theme-dev.md#custom-themes-highlighting) -- the
  colors of syntax highlighting in HTML output.
- [Text](text.md) -- inline markup and backslash escapes.
