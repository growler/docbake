---
title: Guía de usuario de Docbake
subtitle: Genera documentos HTML, PDF y DOCX a partir de Markdown
lang: es-ES
version: 0.4.1
logo: ../assets/logo.svg
source: ../en/index.md e88e1fed3f22b182260627169162866aa7d4ef07
---
::: {.warning if-format="confluence"}
No edites esta página. Docbake genera esta página a partir de archivos fuente de
Markdown.
:::

# Introducción {#introduction}

Docbake es un programa de línea de comandos que genera documentación a partir de
archivos Markdown. Este capítulo ofrece una guía de los capítulos, las funciones
de Docbake y las etapas de una compilación. Léelo primero para encontrar los
capítulos que necesitas.

Escribes el documento una sola vez, como un conjunto de archivos de texto.
Docbake crea a partir de estos archivos una página HTML, un sitio HTML, un
archivo PDF o un archivo DOCX. Docbake también publica el mismo documento en
Confluence y en Google Docs. Utiliza Docbake para escribir y mantener la
documentación de un producto.

## Guía de lectura {#introduction-map}

Los capítulos siguen el orden en que los necesita quien utiliza el programa por
primera vez. Cada capítulo también sirve como referencia para un tema. Utiliza
esta guía para encontrar tu punto de partida.

Utilizas Docbake por primera vez
:  [Instalación](install.md) explica cómo instalar Docbake y las herramientas
   externas. [Inicio rápido](quick-start.md) es un procedimiento de 10 minutos
   que genera un documento pequeño. [Habilidad para agentes](agent-skill.md)
   explica cómo instalar la habilidad que ayuda a un agente de programación a
   escribir documentos. [Estructura del documento](document.md) explica cómo
   dividir un documento en archivos y cómo establecer su título, versión e
   idioma.

Escribes documentos
:  [Resumen de Markdown](markdown.md) enumera las extensiones de sintaxis y el
   capítulo correspondiente a cada una. Los capítulos desde
   [Texto](markdown/text.md) hasta [Contenido
   condicional](markdown/conditional.md) constituyen la referencia de sintaxis.

Generas y publicas documentos
:  [Línea de comandos](builder/cli.md) describe los comandos para el trabajo
   diario: `build`, `serve`, `watch`, `check` y `fmt`. [Formatos de
   salida](builder/formats.md) describe el resultado de cada formato de salida.
   [Publicación](builder/publish.md) describe Confluence y Google Docs.
   [Traducción](builder/translate.md) describe el comando `translate`, que
   mantiene una copia traducida de un documento. [GitHub
   Action](builder/github-action.md) describe las compilaciones en un flujo de
   integración continua (CI).

Cambias el aspecto de los documentos
:  [Temas](builder/themes.md) explica cómo seleccionar un tema y un conjunto de
   fuentes. [Temas personalizados](builder/theme-dev.md) explica cómo crear tus
   propias plantillas y estilos.

Buscas una opción o un límite concretos
:  [Referencia de comandos](builder/reference.md) enumera todos los comandos y
   sus opciones. [Funciones previstas](roadmap.md) enumera las funciones que no
   están disponibles en esta versión.

Un comando se detiene con un error
:  [Línea de comandos](builder/cli.md#cli-broken-links) describe los mensajes de
   enlaces rotos. [Instalación](install.md#external-tools) describe los mensajes
   correspondientes a una herramienta que no está instalada.

## Formatos de esta guía {#introduction-guide-formats}

El sitio web de Docbake ofrece esta guía para la última versión en cuatro
formatos de salida:

- Sitio HTML: <https://growler.github.io/docbake/site/>
- Una sola página HTML: <https://growler.github.io/docbake/page/>
- Archivo PDF: <https://growler.github.io/docbake/pdf/>
- Archivo DOCX: <https://growler.github.io/docbake/docx/>. El navegador descarga
  el archivo.

## Funciones {#introduction-features}

Una sola fuente para todos los formatos de salida

:  El comando `build` escribe el documento en uno de estos formatos de salida:

   - `page` -- una página HTML con un índice y un campo de búsqueda
   - `site` -- un sitio HTML con una página por cada archivo fuente
   - `pdf` -- un archivo PDF. Docbake lo crea con Typst, un programa
     independiente que debes instalar.
   - `typst` -- el código fuente de Typst del archivo PDF
   - `docx` -- un archivo DOCX para Microsoft Word
   - `markdown` -- un archivo Markdown que contiene el documento completo

Publicación

:  El comando `publish` envía el documento a una página de Confluence o a un
   documento de Google Docs.

Traducción

:  El comando `translate` traduce los archivos fuente con un modelo de IA o un
   agente de programación. Comprueba la estructura de cada resultado y vuelve a
   traducir solo los archivos que han cambiado.

Markdown con extensiones

:  La sintaxis básica es CommonMark. Las extensiones añaden inclusión de
   archivos, títulos, referencias cruzadas, avisos, más tipos de tablas y
   contenido condicional.

Diagramas a partir de texto

:  Escribes un diagrama en el lenguaje PlantUML, Mermaid, D2 o Typst, en el
   documento o en un archivo independiente. También puedes insertar un archivo
   de Draw.io.

Validación

:  Docbake valida cada enlace al generar el documento. Un enlace roto a otro
   archivo detiene la compilación. El comando `check` valida los enlaces y
   renderiza los diagramas, sin escribir archivos de salida.

Vista previa

:  El comando `serve` muestra el documento en un navegador y vuelve a cargar la
   página después de cada cambio en un archivo fuente.

Formato de los archivos fuente

:  El comando `fmt` ajusta los párrafos de los archivos Markdown a 80 columnas y
   alinea las tablas.

Temas

:  El tema integrado tiene un modo de colores claros, un modo de colores oscuros
   y cinco conjuntos de fuentes. Un tema personalizado sustituye las plantillas,
   los estilos y las fuentes.

Automatización

:  Docbake es un único archivo ejecutable. Puedes ejecutarlo en tu ordenador y
   en un flujo de CI. Hay una GitHub Action disponible.

## Etapas de una compilación {#introduction-build}

Una compilación tiene cuatro etapas. La figura muestra las etapas, las entradas
y los resultados.

Figure: Las etapas de una compilación {#introduction-build-flow}

~~~plantuml
@startuml
left to right direction

rectangle "Archivos Markdown" as src {
    file "Archivos incluidos" as inc
    file "Archivo raíz" as root
}

card steps [
    <b>docbake</b>
    ----
    1. Unir los archivos
    2. Validar los enlaces
    3. Renderizar los diagramas
    4. Escribir el resultado
]

rectangle "Herramientas de diagramas" as tools

rectangle "Resultados" as res {
    cloud "Confluence,\nGoogle Docs" as pub
    file "Markdown" as md
    file "DOCX" as docx
    file "PDF" as pdf
    file "Página o sitio\nHTML" as html
}

root --> steps
inc --> steps
steps <-> tools
steps --> html
steps --> pdf
steps --> docx
steps --> md
steps --> pub
@enduml
~~~

1. Unir los archivos. Docbake lee el [archivo
   raíz](document.md#document-root-file). Este es el archivo que se indica con
   la opción `-i`. Un bloque de parámetros al principio del archivo raíz, los
   [metadatos iniciales](document.md#document-front-matter), establece el título
   y otros parámetros del documento. El archivo raíz indica otros archivos en
   [bloques de inclusión](document.md#include). Docbake coloca el contenido de
   estos archivos en lugar de cada bloque de inclusión. El [contenido
   condicional](markdown/conditional.md) que no corresponde al formato de salida
   seleccionado no forma parte del documento.

2. Validar los enlaces. Docbake asigna un identificador (ID) a cada encabezado.
   Después busca el destino de cada enlace del documento. Un enlace que no tiene
   destino es un enlace roto.

3. Renderizar los diagramas. Docbake envía el código fuente de cada diagrama a
   la herramienta externa correspondiente, por ejemplo, PlantUML. Docbake guarda
   cada resultado en un directorio de tu ordenador, la [caché de
   artefactos](builder/cli.md#cache), y lo reutiliza en compilaciones
   posteriores.

4. Escribir el resultado. Docbake renderiza el documento con las plantillas y
   los estilos del [tema](builder/themes.md). Para un archivo PDF, Docbake
   escribe un archivo Typst y llama a Typst para compilarlo.

:::include
# [Instalación](install.md)
# [Inicio rápido](quick-start.md)
# [Habilidad para agentes](agent-skill.md)
# [Estructura del documento](document.md)
# [Resumen de Markdown](markdown.md)
# [Texto](markdown/text.md)
# [Bloques de código](markdown/code.md)
# [Enlaces y notas al pie](markdown/links.md)
# [Listas](markdown/lists.md)
# [Tablas](markdown/tables.md)
# [Avisos](markdown/admonitions.md)
# [Imágenes](markdown/images.md)
# [Diagramas](markdown/diagrams.md)
# [Contenido condicional](markdown/conditional.md)
# [Línea de comandos](builder/cli.md)
# [Formatos de salida](builder/formats.md)
# [Publicación](builder/publish.md)
# [Traducción](builder/translate.md)
# [GitHub Action](builder/github-action.md)
# [Temas](builder/themes.md)
# [Temas personalizados](builder/theme-dev.md)
# [Referencia de comandos](builder/reference.md)
# [Funciones previstas](roadmap.md)
:::
