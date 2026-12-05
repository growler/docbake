---
lang: es-ES
source: ../en/quick-start.md c656a24c7f4e834b2035856e29c234248014c2e7
---
# Inicio rápido {#quick-start}

Este capítulo presenta un procedimiento de 10 minutos. Escribirás un pequeño
documento de dos archivos y lo generarás como una página HTML. Después lo verás
en un navegador, lo validarás y lo generarás como un archivo PDF.

Antes de empezar, instala Docbake. Para la sección [Generar un archivo
PDF](#quick-start-pdf), instala también Typst. Consulta el capítulo
[Instalación](install.md).

## Escribir el documento {#quick-start-write}

El ejemplo es un manual para un equipo. Tiene un archivo raíz y un archivo de
capítulo.

1. Crea un directorio con el nombre `handbook`.

2. En este directorio, crea el archivo `index.md` con este texto:

   ~~~markdown
   ---
   title: Manual del equipo
   author: Jane Doe
   version: "1.0"
   lang: en-US
   ---
   # Bienvenida {#welcome}

   Este manual explica a los nuevos miembros cómo trabaja el equipo.

   Empieza por el capítulo [Primer día](first-day.md).

   :::include
   # [Primer día](first-day.md)
   :::
   ~~~

3. En el mismo directorio, crea el archivo `first-day.md` con este texto:

   ~~~markdown
   # Primer día {#first-day}

   En tu primer día, sigue estos pasos:

   1. Recoge tu portátil de la persona responsable de la oficina.
   2. Lee la [página de bienvenida](index.md#welcome).
   3. Obtén acceso a las herramientas de la [tabla de herramientas](#tools).

   Table: Herramientas del equipo {#tools}

   | Herramienta | Finalidad          |
   | ----------- | ------------------ |
   | Git         | Control de código fuente |
   | Docbake     | Documentación      |

   :::tip
   Si algún paso no está claro, habla con tu mentor.
   :::
   ~~~

Estos dos archivos muestran las partes principales de un documento de Docbake:

- El archivo `index.md` es el archivo raíz. El bloque entre las dos líneas `---`
  son los metadatos iniciales. Define el título, el autor, la versión y el
  idioma del documento.
- El bloque `:::include` inserta el archivo `first-day.md` en el documento en
  esta posición. Cada línea del bloque es un encabezado con un enlace a un
  archivo. El número de caracteres `#` define el nivel de encabezado del archivo
  incluido. Consulta la sección [Estructura del documento](document.md#include).
- `{#welcome}`, `{#first-day}` y `{#tools}` son identificadores (ID). Un enlace
  utiliza un ID como destino.
- Los enlaces apuntan a archivos de origen: `first-day.md` e `index.md#welcome`.
  Docbake los convierte en enlaces en el documento generado.
- La línea que empieza por `Table:` es el título de la tabla.
- El bloque `:::tip` es un aviso: un recuadro marcado para un consejo, una nota
  o una advertencia.

## Generar una página HTML {#quick-start-build}

1. Ve al directorio `handbook`.

2. Ejecuta el comando `build` con el formato de salida `page`:

   ~~~
   $ docbake build -f page -i index.md -o out/handbook.html
   ~~~

   La opción `-f` indica el formato de salida. La opción `-i` indica el archivo
   raíz. La opción `-o` indica el archivo de salida. Docbake crea el directorio
   `out`. Cuando la generación se completa correctamente, el comando no muestra
   ningún texto.

3. Abre el archivo `out/handbook.html` en un navegador.

La página muestra el título y el autor en la parte superior. El índice contiene
las entradas «Bienvenida» y «Primer día». Los enlaces del texto llevan a los
encabezados correspondientes y a la tabla de la misma página. La página carga
sus fuentes y su biblioteca de búsqueda desde Internet. Consulta la sección
[Formatos de salida](builder/formats.md#formats-reproducible).

## Previsualizar los cambios {#quick-start-serve}

El comando `serve` genera el documento, inicia un servidor web local y abre el
documento en tu navegador.

1. Ejecuta el comando `serve`:

   ~~~
   $ docbake serve -f page -i index.md -p 8080
   Serving on http://127.0.0.1:8080
   ~~~

   La opción `-p` establece el puerto. Si no indicas esta opción, Docbake
   selecciona un puerto libre.

2. Cambia algún texto en el archivo `first-day.md` y guarda el archivo. El
   comando muestra estas líneas y el navegador muestra el nuevo texto:

   ~~~
   File change detected, rebuilding…
   Rebuild complete.
   ~~~

3. Para detener el servidor, pulsa `Ctrl+C`.

## Validar el documento {#quick-start-check}

El comando `check` valida los enlaces y renderiza los diagramas. No escribe
archivos de salida. Utilízalo antes de cada confirmación de cambios y en un
flujo de integración continua (CI).

1. Ejecuta el comando `check`:

   ~~~
   $ docbake check -f html -i index.md
   check passed: 3 anchors, 3 links, 0 diagrams
   ~~~

   Para `check`, el valor de `-f` es un perfil: uno de `html`, `pdf`, `docx`,
   `confluence` y `markdown`. El perfil `html` sirve para los formatos de salida
   `page` y `site`. Consulta la sección [Contenido
   condicional](markdown/conditional.md#format-profiles).

2. Para ver un error, abre `first-day.md` y cambia `index.md#welcome` por
   `index.md#wellcome`. A continuación, vuelve a ejecutar el comando:

   ~~~
   $ docbake check -f html -i index.md
   first-day.md:6: broken link [welcome page](index.md#wellcome): anchor '#wellcome' not found in index.md
   first-day.md:6: unresolved visible link target `index.md#wellcome`
   Error: aborting due to 1 visible broken target
   ~~~

   La primera línea indica el archivo, el número de línea y la causa. La segunda
   línea indica el destino del mismo enlace. La última línea indica el número de
   enlaces rotos. El código de salida es 1.

3. Vuelve a cambiar el enlace a `index.md#welcome`.

El comando `build` realiza la misma validación de enlaces. Con este enlace roto,
el comando `build` muestra los mismos mensajes y no escribe ningún archivo de
salida.

Un enlace roto a un ID del mismo archivo, por ejemplo `[table of tools](#tool)`,
no detiene `check` ni `build`. Docbake muestra la línea `broken link` y
continúa. Lee la salida de `check` incluso cuando muestre `check passed`.
Consulta la sección [Enlaces y notas al pie](markdown/links.md#links-broken).

## Generar un archivo PDF {#quick-start-pdf}

Ejecuta el comando `build` con el formato de salida `pdf`:

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf
~~~

Docbake escribe el archivo `out/handbook.pdf`. El archivo PDF tiene estas
partes, que la página HTML no tiene:

- Una portada con el título, el texto «Version 1.0» y el autor
- Un índice con números de página
- Encabezados numerados: «1. Bienvenida» y «2. Primer día»
- Un título de tabla numerado: «Table 1: Herramientas del equipo»
- El título en la parte superior de cada página después de la portada, y la
  versión y el número de página en la parte inferior

Los archivos de origen son los mismos para los dos formatos de salida.

## Siguientes pasos {#quick-start-next}

- Para dividir un documento grande en archivos, consulta el capítulo [Estructura
  del documento](document.md).
- Para aprender la sintaxis de tablas, avisos, diagramas y más, empieza por el
  capítulo [Introducción a Markdown](markdown.md).
- Para generar un sitio HTML o un archivo DOCX, consulta el capítulo [Formatos
  de salida](builder/formats.md).
- Para conocer todas las opciones de `build`, `serve` y `check`, consulta el
  capítulo [Línea de comandos](builder/cli.md).
- Para publicar el documento en Confluence o Google Docs, consulta el capítulo
  [Publicación](builder/publish.md).
