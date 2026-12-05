# Translation glossary

A glossary fixes the terminology of `docbake translate`. It gives the translator
general instructions, the preferred translation of each term, the allowed forms,
and the forbidden forms. Docbake checks each translated file against it. For the
command itself, read `references/translate.md`.

## Contents

- Connect the glossary
- File format
- Term matching
- How the glossary reaches the translator
- Build a glossary
- Entry patterns
- Traps
- Validate the glossary
- Maintain the glossary

## Connect the glossary

Add the `glossary` key to the front matter of the source index:

```yaml
glossary: ../glossary.md
```

The path is relative to the source index. A path that starts with `/` resolves
against the base directory. The file must be in the base directory. One file
holds all target languages. Use the extension `.md`, so that `docbake fmt`
formats it. Keep it outside the language directories (for example
`doc/glossary.md` next to `doc/en/`), because it belongs to no single language.
Docbake does not copy the `glossary` key to the target index.

## File format

```markdown
Use formal address. Keep product names in English.

:ru-RU
:   Use the quotation marks « » and the dash « — ». Write each heading as a
    noun phrase, for example:

        «Публикация документа»

:es-ES
:   Use the Spanish of Spain.

# include directive | include directives

The `:::include` block that inserts another file.

:ru-RU

    директива включения
    директивы включения
    !инклюд

# Docbake

The product name.

:*

    Docbake
```

Preamble
:  The text before the first entry heading and before the first preamble
   language block. Instructions for all languages. Optional.

Preamble language block
:  A definition list item. The term is `:` and a language tag, or `:*`. The
   definition starts with `:` and three spaces and holds the instructions for
   that language. It can have several paragraphs. A code block inside it needs
   eight spaces of indent (four for the definition, four for the code block).

Entry heading
:  A level 1 heading. The text is the source term. Further source forms follow,
   each after ` | `. The heading is plain text: Docbake does not read Markdown
   markup in it. A heading of any other level is an error.

Note
:  The blocks between the entry heading and the first language block. Context
   for the translator, with Markdown markup. Optional.

Entry language block
:  A paragraph of one line with `:` and a tag (or `:*`), an empty line, then an
   indented code block with four spaces before each line. No empty line inside
   the block.

Lines of an entry language block:

- The first line is the preferred translation. It cannot start with `!`.
- Each further line is an allowed form, for example an inflected form.
- A line that starts with `!` is a forbidden form.

An entry with a `:*` block whose preferred or allowed form equals a source form
is a do-not-translate entry.

Language selection: for `ru-RU`, Docbake looks for `:ru-RU`, then `:ru`, then
`:*`, and uses the first block that it finds. It does not merge blocks. Letter
case of tags does not matter. An entry with no matching block does not apply to
that language. The same rule selects the preamble block.

## Term matching

Docbake matches source forms in the source file and target forms in the target
file with the same rules:

- Whole words only: no letter, digit, mark, or `_` directly before or after the
  match. `term` matches in `long-term`. `.NET` does not match in `ASP.NET`.
- A form with an uppercase letter is case-sensitive. A form in lowercase ignores
  case, so `handbook` also matches `Handbook` at the start of a sentence.
- A space in a form matches any run of whitespace, line breaks included.
- No stemming and no inflection. Each word form that the text can use must be a
  listed form.
- Docbake searches each text block separately: a paragraph, a heading, a list
  item paragraph, a table cell, a definition term. Inline code, autolinks, and
  inline HTML split the text. A term does not match across them.
- Docbake does not search code blocks, inline code, link targets, link and image
  titles, caption prefixes, or front matter keys other than `title`, `subtitle`,
  and `abstract`. It searches link text and image alternative text.
- Backslash escapes and character references are not resolved: `C\#` in the file
  is the text `C\#`.

## How the glossary reaches the translator

- Each task gets the preamble and the preamble block of the target language.
  Keep the preamble short: it costs tokens in every file.
- Each task gets only the entries that apply to the target language and whose
  source form occurs in that source file, with their notes. A large glossary
  costs nothing in files that do not use its terms.
- The API translator also has the `glossary_lookup` tool.
- After the translation, the glossary checks run. A forbidden form is an error.
  A missing translation is a warning. Both start the repair round, so each
  finding costs one more translator turn.
- For a do-not-translate entry selected through `:*`, a missing form is an
  error.
- When two entries share a source form, one of the translations is sufficient.

## Build a glossary

Follow these steps for a new glossary, or for a glossary of a new language.

1. Read the source document. Start at the source index and follow the
   `:::include` blocks. Note the subject, the audience, and the register.

2. Collect candidate terms. A term earns an entry when the translator can get it
   wrong or can translate it in more than one way. Look for:

   - Product names, tool names, and brand names that must stay in English.
   - Labels that the software or the theme shows in English, for example "On
     this page" in the docbake theme.
   - Defined terms of the subject, for example "front matter", "fenced div",
     "variant".
   - Words with two meanings in the document, for example "render" of a diagram
     and "render" of a template.
   - Words with a usual translation that is wrong in this context (false
     friends), for example "inline" translated as "built-in".
   - Chapter titles that other chapters name in prose, for example "Quick
     start".

   Do not add common words with one obvious translation. Each entry adds text to
   the tasks and adds checks.

3. Collect the existing translations. If target files exist, search them for
   each candidate with `rg`. Note each translation in use. The most frequent
   correct one is usually the preferred form; the others become forbidden forms.
   If a style guide or a terminology database exists, follow it.

4. Choose the preferred translations. When the choice is not clear from the
   existing text or a style guide, ask the user. Terminology is a decision of
   the document owner. Do not invent it silently.

5. Write the preamble. Put rules for all languages first: register, product
   names, labels that stay in English, the rule that link text to a heading
   equals the translated heading. Put one language block per language: quotation
   marks and dashes, letters such as «ё», the form of headings, the words for
   "chapter" and "section", words to avoid.

6. Write the entries. For each term:

   - List the source forms in the heading: singular, plural, and other forms
     that the source uses (`render | renders | rendered | rendering`).
   - Write a note when the term has a narrow meaning, or when a similar target
     word means something else.
   - List the preferred form first, then each inflected form that the target
     language needs. Docbake does not inflect. A missing inflected form makes a
     correct translation give a warning.
   - Add the known wrong translations as forbidden forms, in each inflected
     form.

7. Format and validate. Run `docbake fmt` on the glossary, then validate it as
   described in "Validate the glossary".

8. Translate a small file and read the glossary findings. Fix the glossary, not
   only the translation:

   - `translation of the glossary term X is missing` with a correct text: add
     the inflected form that the translator used as an allowed form.
   - The same warning with a wrong word: add that word as a forbidden form.
   - A forbidden form error on correct text: the forbidden form is part of an
     allowed form, or the forbidden form is too short. Make it longer or remove
     it.

9. Translate the document. After a glossary change, translate the affected files
   again (see "Maintain the glossary").

## Entry patterns

Do-not-translate name
:  Use a `:*` block with the source term. Add forbidden forms for local names
   that translators use.

   ```markdown
   # Google Docs

   The product name.

   :*

       Google Docs
       !Google Документы
   ```

Term with inflected forms
:  List each case and number form. In Russian this is often eight to ten lines.

   ```markdown
   # variant | variants

   A named version of the document, set by the if-variant attribute. Do not use
   «версия»: «версия» is the version parameter.

   :ru-RU

       вариант
       варианта
       варианту
       вариантом
       варианте
       варианты
       вариантов
   ```

Term with two meanings
:  Write two entries with the same heading and a note in each. The note tells
   the translator which meaning applies.

   ```markdown
   # render | renders | rendered | rendering

   Diagrams: a diagram tool makes an image from the diagram source.

   :ru-RU

       отрисовывает
       отрисовка
       !визуализирует

   # render | renders | rendered | rendering

   Templates and theme files: Docbake processes a Tera template.

   :ru-RU

       обрабатывает
       обработка
   ```

English term that stays acceptable
:  Add the English term as an allowed form when the target text can keep it, for
   example `front matter` after a translated form.

Label in English for one language, translated for another
:  Write a language block for each language. A specific block (`:ru-RU`) takes
   precedence over `:*` for that language.

## Traps

- `docbake fmt` wraps paragraphs. It can move a word that starts with `:`, for
  example `:::include`, to the start of a line. The next run then stops with `a
  block header must be a paragraph of one line`. Write such a word as inline
  code in the preamble and in notes.
- A text line directly above a `---` line is a level 2 heading, which is an
  error. Put an empty line before a `---` line.
- A heading with `{...}` at its end loses that text: Docbake reads it as an
  attribute block. `# printf {args}` gives the source term `printf`.
- A fenced code block, a fenced div, or an HTML comment with no closing line in
  the preamble takes the rest of the file. Then the glossary has no entries and
  Docbake gives no error.
- A language block of an entry must be an indented code block. A fenced code
  block gives `language block '<tag>' must be an indented code block`.
- Do not forbid a word that is part of a preferred or allowed form of the same
  block. Each correct use then gives an error.
- A lowercase target form ignores case, a capitalized target form does not. To
  accept a capitalized heading and a lowercase use in a sentence, write the form
  in lowercase, or list both forms.
- A form in a `:*` block applies to every target language. Use `:*` only for
  names that are the same in all languages.

## Validate the glossary

No command validates the glossary alone. `translate --check` does not read it.
Docbake reads the glossary only when a selected file needs translation, and a
glossary error stops the run before the first file, with the file and the line:

```text
Error: doc/glossary.md:689: entry heading must have level 1, found level 2
```

To validate the glossary without a real translation, use a translator that
always fails. Add it to the translator configuration:

```yaml
translators:
  validate:
    type: agent
    command: ["false"]
```

Then run one small file with `--force`:

```bash
docbake translate -b doc --lang ru-RU --translator validate --force \
  --file doc/en/small-file.md doc/en/index.md doc/ru
```

A valid glossary gives `error: <target>: the agent failed: exit status: 1`.
Docbake restores the target file, so the run changes no file. An invalid
glossary gives `Error: <glossary>:<line>: <message>`. Run it for each target
language, because each language selects its own blocks.

## Maintain the glossary

- The glossary checks run only on the files that a run translates. An update
  translates only the changed blocks. After a glossary change, translate the
  affected files again with `--force --full`. To find them, search the source
  directory for the changed term, then give each file with `--file`. To redo all
  files, omit `--file`.
- To find old forbidden forms in target files without a run, search the target
  directory with `rg` for each new forbidden form.
- When a check finding shows a term in a context where the entry does not fit,
  narrow the source forms or split the entry into two entries with notes.
- If the text must show a wrong form, for example in a style rule, write it as
  inline code. Docbake does not search inline code.
