---
lang: es-ES
source: ../en/roadmap.md 9d311ca77dafed76843ee4ade46e7589957d6345
---
# Funcionalidades previstas {#roadmap}

Este capítulo enumera las funcionalidades de las que Docbake 0.3.1 aún no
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

Docbake añade algunas palabras a la salida y el parámetro del documento `lang`
no las cambia todas. Estas palabras aparecen en inglés en cualquier idioma:

- Los [títulos predeterminados de los
  avisos](markdown/admonitions.md#admonitions-types), por ejemplo «Note» y
  «Warning»
- La palabra «Version» en la portada de la salida PDF y DOCX
- El texto de los controles HTML, por ejemplo «Previous» y «Next» en el formato de
  salida `site`

En la salida PDF, las palabras «Table» y «Figure» de los títulos y el título de
la tabla de contenidos sí cambian con `lang`. La palabra «Listing» de los
títulos solo cambia para el ruso. Consulta la sección
[Idioma](document.md#document-lang).

## Limitaciones de esta versión {#roadmap-limits}

Estos capítulos describen limitaciones cuya resolución no está prevista:

- [Formatos de archivo](markdown/images.md#images-formats) -- texto de las
  imágenes SVG en la salida DOCX
- [Escapes con barra invertida](markdown/text.md#text-escapes) -- escapes con
  barra invertida en las salidas PDF y DOCX
- [HTML en línea](markdown/text.md#inline-html) -- etiquetas HTML en los archivos
  fuente
- [Mermaid](markdown/diagrams.md#mermaid-diagrams) -- diagramas Mermaid en la
  salida HTML
- [GitHub Action](builder/github-action.md) -- los ejecutores compatibles
