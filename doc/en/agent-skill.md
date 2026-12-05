# Agent skill {#agent-skill}

The `docbake-docs` skill is a set of instructions for a coding agent, for
example Claude Code, Codex, or Cursor. This chapter tells you what the skill
does and how to install it.

## What the skill does {#agent-skill-purpose}

An agent that knows only CommonMark can write Markdown that Docbake does not
accept, or that gives a document with a wrong structure. The skill teaches the
agent the Docbake syntax and the commands that validate a document. It helps the
agent to keep the document correctly formatted and structured.

With the skill, the agent does these tasks:

- It adds a new file to the correct [include block](document.md#include), with
  the correct heading level.
- It gives an explicit ID to each heading that other text refers to, so that
  links stay valid after a heading changes.
- It writes captions, cross-references, admonitions, tables, diagrams, and
  conditional blocks in the Docbake syntax.
- It runs `docbake check` to find broken links and diagram errors, and `docbake
  fmt` to wrap the paragraphs and align the tables. Refer to [Command
  line](builder/cli.md).
- It runs `docbake translate`, sets up a translator, and finds the cause of a
  failed file. It builds and maintains the glossary of a translation: it finds
  the terms, writes the entries with their forms, and validates the file. Refer
  to [Translation](builder/translate.md).

The skill uses the [Agent Skills](https://agentskills.io) format. The skill is
in the directory `skills/docbake-docs/` of the source repository.

## Install the skill {#agent-skill-install}

To install the skill in Claude Code as a plugin, type these commands in Claude
Code:

~~~text
/plugin marketplace add growler/docbake
/plugin install docbake-docs@docbake
~~~

To install the skill for other agents, for example Codex, Cursor, or OpenCode,
use the [skills](https://github.com/vercel-labs/skills) CLI:

~~~
$ npx skills add growler/docbake
~~~

To install the skill manually, copy the directory `skills/docbake-docs/` into
the skills directory of the agent, for example `~/.claude/skills/docbake-docs/`.

## Use the skill {#agent-skill-use}

The agent loads the skill when you ask it to write or change documentation in a
Docbake project. You can also name the skill in your request, for example "Use
the docbake-docs skill to add a chapter about backups".
