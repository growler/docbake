---
lang: es-ES
source: ../en/roadmap.md 1142093013033ed1452c250efb5f2a51078364c2
---
# Funcionalidades previstas {#roadmap}

Este capítulo enumera las funcionalidades de las que Docbake 0.5.0 aún no
dispone. El proyecto tiene previsto añadirlas. La última sección enumera los
capítulos que explican las limitaciones de esta versión.

## Numeración automática en listas ordenadas {#roadmap-auto-numbering}

El marcador `#.` iniciará un elemento de lista ordenada y Docbake asignará el
número. En esta versión, Docbake interpreta `#.` como texto. Comienza cada
elemento con un número. Consulta la sección [Listas
ordenadas](markdown/lists.md#ordered-lists).

## Tablas simples {#roadmap-simple-tables}

La sintaxis de tablas simples de Pandoc (`simple_tables`) no está disponible.
Una tabla simple no tiene barras verticales y una línea de guiones debajo del
encabezado determina las columnas. En esta versión, utiliza uno de los tipos de
tabla disponibles: tablas de barras, tablas multilínea o tablas de cuadrícula.
Consulta el capítulo [Tablas](markdown/tables.md).

## Traducción del texto fijo {#roadmap-localization}

El parámetro del documento `lang` selecciona el idioma de las palabras que
Docbake añade a la salida. Consulta la sección
[Etiquetas](builder/theme-dev.md#theme-labels). El texto para lectores de
pantalla en las plantillas HTML del tema integrado está en inglés para todos los
idiomas, por ejemplo el atributo `aria-label` «Search documentation».

## Limitaciones de esta versión {#roadmap-limits}

Estos capítulos describen limitaciones cuya resolución no está prevista:

- [Formatos de archivo](markdown/images.md#images-formats) -- texto de las
  imágenes SVG en la salida DOCX
- [Escapes con barra invertida](markdown/text.md#text-escapes) -- escapes con
  barra invertida en las salidas PDF y DOCX
- [HTML en línea](markdown/text.md#inline-html) -- etiquetas HTML en los
  archivos fuente
- [Mermaid](markdown/diagrams.md#mermaid-diagrams) -- diagramas Mermaid en la
  salida HTML
- [GitHub Action](builder/github-action.md) -- los ejecutores compatibles
