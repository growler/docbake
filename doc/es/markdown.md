---
lang: es-ES
source: ../en/markdown.md 9c643f3de9577e7e4f0e77a7d20b54b73e8823fc
---
# Descripción general de Markdown {#markdown}

En el capítulo «Inicio rápido» se utilizaron encabezados, listas, una tabla y un
aviso. Este capítulo presenta la sintaxis básica, enumera las extensiones que
añade Docbake y explica la convención de ejemplos de los capítulos de sintaxis.
Úsalo para encontrar la sección correspondiente a cualquier elemento de
sintaxis.

## Base CommonMark {#markdown-commonmark}

Markdown tiene muchos dialectos. Docbake utiliza la especificación
[CommonMark](https://spec.commonmark.org/) como sintaxis básica. Estas secciones
presentan la sintaxis básica:

- [Párrafos y saltos de línea](markdown/text.md#text-paragraphs)
- [Cursiva, negrita y otro marcado en
  línea](markdown/text.md#text-inline-markup)
- [Encabezados](markdown/text.md#headings)
- [Caracteres literales y escapes con barra
  invertida](markdown/text.md#text-escapes)
- [Citas en bloque](markdown/text.md#block-quotes) y [separadores
  temáticos](markdown/text.md#text-thematic-breaks)
- [Fragmentos de código](markdown/code.md#code-spans) y [bloques de
  código](markdown/code.md#code-fenced)
- [Enlaces](markdown/links.md#links-forms)
- [Listas con viñetas](markdown/lists.md#bullet-lists) y [listas
  ordenadas](markdown/lists.md#ordered-lists)
- [Bloques en un elemento de lista](markdown/lists.md#lists-blocks), por
  ejemplo, un bloque de código en un paso de un procedimiento
- [Imágenes](markdown/images.md#images-syntax)

Docbake elimina las etiquetas HTML que escribes en un archivo fuente. Esto se
aplica a la salida HTML, PDF y DOCX. Consulta la sección [HTML en
línea](markdown/text.md#inline-html).

La sintaxis de otros dialectos de Markdown solo funciona cuando está en la lista
de [extensiones](#markdown-extensions). Por ejemplo, Docbake interpreta la
alerta de GitHub `> [!NOTE]` como una cita en bloque. Utiliza un
[aviso](markdown/admonitions.md) para ese tipo de bloque.

## Extensiones {#markdown-extensions}

Docbake añade estas extensiones a CommonMark. Cada enlace lleva a la sección que
presenta la sintaxis.

- Texto
  - [Texto tachado](markdown/text.md#text-inline-markup) (`~~text~~`)
  - [Atributos de encabezado](markdown/text.md#headings) (`# Title {#id
    .class}`)
  - [Fragmentos entre corchetes](markdown/text.md#text-spans) (`[text]{#id
    .class}`)
- Código
  - [Resaltado de sintaxis](markdown/code.md#code-highlighting) en bloques de
    código
  - [Descripciones](markdown/code.md#extended-info-string) en la cadena de
    información de un bloque de código (```` ```rust Basic function ````)
  - [Atributos](markdown/code.md#code-block-attributes) y números de línea para
    bloques de código (```` ```rust {#id start=1} ````)
- Enlaces
  - [Identificadores y atributos](markdown/links.md#labels) en elementos
    (`{#id}`, `{.class}`)
  - [Enlaces automáticos](markdown/links.md#links-automatic) para una URL o una
    dirección de correo electrónico en el texto
  - [Enlaces entre archivos](markdown/links.md#document-links)
    (`[text](file.md#id)`) y [enlaces por
    título](markdown/links.md#links-by-title) (`[text](# "Title")`)
  - [Títulos](markdown/links.md#captions) para tablas, bloques de código e
    imágenes (`Table:`, `Listing:`, `Figure:`)
  - [Notas a pie de página](markdown/links.md#footnotes) (`[^label]`)
- Listas
  - [Listas de definiciones](markdown/lists.md#definition-lists)
  - [Listas de tareas](markdown/lists.md#task-lists) (`- [x] Done`)
- Tablas
  - [Tablas con barras verticales](markdown/tables.md#pipe-tables)
  - [Tablas multilínea](markdown/tables.md#multiline-tables)
  - [Tablas de cuadrícula](markdown/tables.md#grid-tables)
  - [Saltos de línea en celdas](markdown/tables.md#tables-line-breaks) (`<br>`)
- Bloques
  - [Divs delimitados](#fenced-divs) (`:::name`)
  - [Avisos](markdown/admonitions.md) (`:::note`, `:::tip`, `:::warning`,
    `:::caution`, `:::important`, `:::related`)
  - [Bloques para formatos de salida
    específicos](markdown/conditional.md#if-format) (`:::{if-format="html"}`)
  - [Bloques para variantes específicas del
    documento](markdown/conditional.md#if-variant)
    (`:::{if-variant="enterprise"}`)
- Imágenes y diagramas
  - [Atributos de imagen](markdown/images.md#image-attributes)
    (`![Alt](a.png){width=50%}`)
  - [Diagramas PlantUML](markdown/diagrams.md#plantuml-diagrams)
  - [Diagramas Mermaid](markdown/diagrams.md#mermaid-diagrams)
  - [Diagramas Typst](markdown/diagrams.md#typst-diagrams)
  - [Diagramas D2](markdown/diagrams.md#d2-diagrams)
  - [Diagramas Draw.io](markdown/diagrams.md#drawio-diagrams)
- Documento
  - [Metadatos iniciales](document.md#document-parameters) en formato YAML con
    los parámetros del documento
  - [Bloques de inclusión](document.md#include) (`:::include`)

## Divs delimitados {#fenced-divs}

Un div delimitado es un bloque entre dos líneas de tres o más caracteres de dos
puntos (`:::`). Docbake utiliza divs delimitados para avisos, bloques de
inclusión, contenido condicional y los recuadros de resultado de esta guía. La
línea de apertura tiene una de estas dos formas:

~~~markdown
:::note
La forma abreviada tiene un nombre de clase después de los dos puntos.
:::

:::{.note #backup-note data-team="ops"}
La forma con atributos tiene clases, un ID y otros atributos entre llaves.
:::
~~~

Resultado:

:::note
La forma abreviada tiene un nombre de clase después de los dos puntos.
:::

:::{.note #backup-note data-team="ops"}
La forma con atributos tiene clases, un ID y otros atributos entre llaves.
:::

`:::note` es la forma abreviada de `:::{.note}`. El espacio después de los dos
puntos de apertura es opcional. La línea de cierre contiene solo dos puntos. Un
div delimitado puede contener cualquier bloque, incluido otro div delimitado.
Pon una línea vacía antes y después de un div delimitado.

La clase o los atributos determinan la función del div delimitado:

- Una clase que corresponde a un tipo de aviso, por ejemplo `note`, crea un
  [aviso](markdown/admonitions.md).
- La clase `include` crea un [bloque de inclusión](document.md#include).
- Los atributos `if-format` e `if-variant` crean [contenido
  condicional](markdown/conditional.md).
- Cualquier otra clase crea un bloque normal. La salida HTML lo escribe como un
  elemento `<div>` con las clases, el ID y los demás atributos. Las salidas PDF
  y DOCX muestran solo el contenido del bloque.

Para la sintaxis de los atributos, consulta la sección [Identificadores y
atributos](markdown/links.md#labels).

:::warning
No crees un enlace al ID de un div delimitado normal en un documento que generes
en PDF. La salida PDF solo conserva el ID de los avisos y el enlace detiene la
generación.
:::

## Convención de ejemplos {#markdown-examples}

Los capítulos de sintaxis muestran cada ejemplo en dos partes:

1. Un listado con el código fuente Markdown.
2. Un recuadro con el título «Resultado». El recuadro contiene el mismo marcado
   y Docbake lo genera junto con el documento.

El recuadro de resultado muestra la salida real de Docbake para el formato de
salida que estás leyendo. Este es un ejemplo de esta convención:

~~~markdown
Docbake admite texto en *cursiva*, `code` y [enlaces](https://example.com).

- Primer elemento
- Segundo elemento
~~~

:::related
# Resultado

Docbake admite texto en *cursiva*, `code` y [enlaces](https://example.com).

- Primer elemento
- Segundo elemento
:::

La convención tiene estas variaciones:

- Cuando el resultado es un aviso u otro div delimitado, la línea «Resultado:»
  sustituye al recuadro.
- Algunos listados no tienen un resultado generado, porque el resultado necesita
  otro archivo u otro formato de salida. En ese caso, el texto describe el
  resultado con palabras.
- En la salida DOCX, el marco del recuadro de resultado solo rodea el título y
  los párrafos del recuadro.

Si una función difiere entre los formatos de salida, una lista después del
resultado indica la diferencia para las salidas HTML, PDF, DOCX, Confluence y
Markdown.

Para probar un ejemplo, colócalo en un archivo con metadatos iniciales que
establezcan `title`. Como alternativa, añade `--meta title Test` al comando
`build`. Los formatos de salida `page` y `site` necesitan un título.
