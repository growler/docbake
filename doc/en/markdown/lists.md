# Lists {#lists}

Docbake has four types of lists: bullet lists, ordered lists, definition lists,
and task lists. Use a list for steps, for options, and for terms with their
descriptions. This chapter gives the syntax of each type and the rules for
nested items.

## Bullet lists {#bullet-lists}

A bullet list item starts with the `*`, `+`, or `-` character and a space. Write
each item on a separate line.

~~~markdown
* Item 1
* Item 2
* Item 3
~~~

:::related
# Result

* Item 1
* Item 2
* Item 3
:::

Use the same marker character for all items of a list. A different marker
character starts a new list. Put an empty line before each list and after each
list.

## Ordered lists {#ordered-lists}

An ordered list item starts with a number and the `.` or `)` character, then a
space.

~~~markdown
1. Stop the service.
2. Install the update.
3. Start the service.
~~~

:::related
# Result

1. Stop the service.
2. Install the update.
3. Start the service.
:::

The number of the first item sets the start number of the list. Docbake counts
the next items from that number, so the numbers that you write for them have no
effect.

~~~markdown
5) The list starts at 5.
5) This item gets the number 6.
5) This item gets the number 7.
~~~

:::related
# Result

5) The list starts at 5.
6) This item gets the number 6.
7) This item gets the number 7.
:::

Confluence
:   The list starts at 1. A Confluence page does not keep the start number.

The `fmt` command writes the numbers in sequence into the source file, as it did
in the source of the result above.

The `.` and `)` characters give the same output. Use the same character for all
items of a list. A different character starts a new list.

## Nested lists {#lists-nested}

To nest a list in an item, indent the nested items. Start them at the column of
the text of the parent item: two spaces below a bullet marker, three spaces
below `1.`. An empty line before the nested list is not necessary.

~~~markdown
1. Prepare the host.
   * Install Typst.
   * Install PlantUML.
2. Build the document.
   1. Check the links.
   2. Build the PDF file.
~~~

:::related
# Result

1. Prepare the host.
   * Install Typst.
   * Install PlantUML.
2. Build the document.
   1. Check the links.
   2. Build the PDF file.
:::

If the indent is too small, the nested items start a new list at the first
level.

## Blocks in a list item {#lists-blocks}

A list item can contain more than one block: paragraphs, code blocks, tables,
admonitions, and nested lists. Use this form for a step of a procedure that has
a command or a remark.

Indent each block to the column of the item text: three spaces below `1.`, two
spaces below a bullet marker. Put an empty line before each block.

~~~~markdown
1. Stop the service.

2. Install the update.

   ~~~
   $ sudo apt install gateway
   ~~~

   The installer starts the database again.

3. Start the service.
~~~~

:::related
# Result

1. Stop the service.

2. Install the update.

   ~~~
   $ sudo apt install gateway
   ~~~

   The installer starts the database again.

3. Start the service.
:::

A block with a smaller indent ends the list, and the next item starts a new
list.

An admonition in a step uses the same indent. This example has no result box,
because the `fmt` command damages this construct and all files of this guide go
through `fmt`.

~~~markdown
2. Install the update.

   :::warning
   Do not stop the installer.
   :::
~~~

:::warning
Do not use the `fmt` command on a file that has an admonition in a list item.
Refer to the `fmt` section of [Command line](../builder/cli.md#fmt).
:::

## Tight and loose lists {#lists-loose}

A list without empty lines between its items is a tight list. If an empty line
divides the items, the list is a loose list. Each item of a loose list is a
paragraph, and the output has more space between the items. The example in
[Blocks in a list item](#lists-blocks) is a loose list.

## Definition lists {#definition-lists}

A definition list contains terms and their definitions. Use it for glossaries
and for lists of parameters.

Write the term on a separate line. Start the next line with a colon (`:`), then
one or more spaces, then the definition. These rules apply:

- The colon must be the first character of the line.
- A space or a tab must come after the colon.
- An empty line must come before each term that follows a definition.

### Compact definitions {#lists-definitions-compact}

If no empty line divides the term and the definition, the definition is compact.
Use this form for short definitions.

~~~markdown
`page`
:   One HTML file with all content.

`site`
:   One HTML page for each source file.
~~~

:::related
# Result

`page`
:   One HTML file with all content.

`site`
:   One HTML page for each source file.
:::

HTML
:   A `<dl>` element with `<dt>` and `<dd>` elements.

PDF
:   The term is bold. The definition has an indent and is below the term.

DOCX
:   The term has the `DefinitionTerm` style. The definition has the `DefinitionBody`
    style.

Confluence
:   A table with two columns. The term is bold and is in the first column.

A definition can continue on the next lines. An indent of the continuation lines
is optional.

~~~markdown
`pdf`
:   A PDF file. Docbake writes Typst markup, and the external `typst`
command makes the PDF file from this markup.
~~~

:::related
# Result

`pdf`
:   A PDF file. Docbake writes Typst markup, and the external `typst` command makes
    the PDF file from this markup.
:::

### Definitions with more than one block {#lists-definitions-blocks}

If an empty line comes between the term and the definition, the definition is a
paragraph. A definition of this type can contain more than one paragraph, and
also code blocks and tables. Indent each block to the column where the text of
the definition starts.

~~~~markdown
`--broken-links`

:   Sets the action for a broken link: `warn` or `error`.

    The `build` command uses `error` if you do not give the flag.

    ~~~
    $ docbake build -f pdf -i index.md -o out/ --broken-links warn
    ~~~

    | Value   | Effect                                  |
    | ------- | --------------------------------------- |
    | `warn`  | Docbake prints a message and continues. |
    | `error` | Docbake stops.                          |
~~~~

:::related
# Result

`--broken-links`

:   Sets the action for a broken link: `warn` or `error`.

    The `build` command uses `error` if you do not give the flag.

    ~~~
    $ docbake build -f pdf -i index.md -o out/ --broken-links warn
    ~~~

    | Value   | Effect                                  |
    | ------- | --------------------------------------- |
    | `warn`  | Docbake prints a message and continues. |
    | `error` | Docbake stops.                          |
:::

### More than one definition or term {#lists-definitions-multiple}

One term can have more than one definition. Start each definition with a colon.

~~~markdown
`docx`
:   A Microsoft Word document.
:   The file that `publish gdoc` sends to Google Docs.
~~~

:::related
# Result

`docx`
:   A Microsoft Word document.
:   The file that `publish gdoc` sends to Google Docs.
:::

One definition can apply to more than one term. Write each term on its own line,
with no empty line between them. This example has no result box, because the
`fmt` command damages this construct.

~~~markdown
`page`
`site`
:   The HTML output formats.
~~~

PDF
:   The definition shows below each of the terms.

Confluence
:   The definition shows in the row of each term.

:::warning
Do not use the `fmt` command on a file that has two terms for one definition.
Refer to the `fmt` section of [Command line](../builder/cli.md#fmt).
:::

## Task lists {#task-lists}

A task list shows a checkbox before each item. To make a task item, write `[ ]`
(not selected) or `[x]` (selected) after the marker of a bullet list item.

~~~markdown
- [x] Write the text
- [ ] Check the links
- [ ] Publish the document
~~~

:::related
# Result

- [x] Write the text
- [ ] Check the links
- [ ] Publish the document
:::

HTML
:   A checkbox that the reader cannot change.

PDF
:   A box, with a check mark for a selected item. A task item of an ordered list
    keeps its number before the box.

DOCX
:   The `☐` or `☒` character before the text.

Confluence
:   A Confluence task list. Refer to [Confluence](../builder/publish.md#confluence)
    in the chapter Publishing.

:::warning
Write task items only in a bullet list, and put no other block in a task item.
The `fmt` command damages the other forms. Refer to the `fmt` section of
[Command line](../builder/cli.md#fmt).
:::

## Related topics {#lists-related}

- [Tables](tables.md) -- data that has rows and columns.
- [Text](text.md#text-inline-markup) -- inline markup that you can use in list
  items.
- [Admonitions](admonitions.md) -- notes and warnings for a step of a procedure.
