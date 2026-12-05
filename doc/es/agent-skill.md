---
lang: es-ES
source: ../en/agent-skill.md 0b36454dd2de12021ada8c2c3215d4228438118c
---
# Skill del agente {#agent-skill}

La skill `docbake-docs` es un conjunto de instrucciones para un agente de
programación, como Claude Code, Codex o Cursor. Este capítulo explica qué hace
la skill y cómo instalarla.

## Funciones de la skill {#agent-skill-purpose}

Un agente que solo conoce CommonMark puede escribir Markdown que Docbake no
acepta o que genera un documento con una estructura incorrecta. La skill enseña
al agente la sintaxis de Docbake y los comandos que validan un documento. Le
ayuda a mantener el formato y la estructura correctos del documento.

Con la skill, el agente realiza estas tareas:

- Añade un archivo nuevo al [bloque de inclusión](document.md#include) correcto,
  con el nivel de encabezado adecuado.
- Asigna un ID explícito a cada encabezado al que hace referencia otro texto,
  para que los enlaces sigan siendo válidos después de cambiar un encabezado.
- Escribe títulos, referencias cruzadas, avisos, tablas, diagramas y bloques
  condicionales con la sintaxis de Docbake.
- Ejecuta `docbake check` para detectar enlaces rotos y errores en los
  diagramas, y `docbake fmt` para ajustar los párrafos y alinear las tablas.
  Consulta el capítulo «[Línea de comandos](builder/cli.md)».
- Ejecuta `docbake translate`, configura un traductor y encuentra la causa del
  fallo de un archivo. Crea y mantiene el glosario de una traducción: encuentra
  los términos, escribe las entradas con sus formas y valida el archivo.
  Consulta el capítulo «[Traducción](builder/translate.md)».

La skill utiliza el formato [Agent Skills](https://agentskills.io). La skill se
encuentra en el directorio `skills/docbake-docs/` del repositorio de código
fuente.

## Instalar la skill {#agent-skill-install}

Para instalar la skill en Claude Code como complemento, escribe estos comandos
en Claude Code:

~~~text
/plugin marketplace add growler/docbake
/plugin install docbake-docs@docbake
~~~

Para instalar la skill para otros agentes, como Codex, Cursor u OpenCode,
utiliza la CLI de [skills](https://github.com/vercel-labs/skills):

~~~
$ npx skills add growler/docbake
~~~

Para instalar la skill manualmente, copia el directorio `skills/docbake-docs/`
en el directorio de skills del agente, por ejemplo
`~/.claude/skills/docbake-docs/`.

## Usar la skill {#agent-skill-use}

El agente carga la skill cuando le pides que escriba o modifique documentación
en un proyecto de Docbake. También puedes nombrar la skill en tu petición, por
ejemplo: «Usa la skill docbake-docs para añadir un capítulo sobre copias de
seguridad».
