---
lang: es-ES
source: ../../en/builder/cli.md 779901e35bb65f856b3e44f8e97fde4f147ab0f9
---
# Línea de comandos {#command-line}

Puedes editar, previsualizar, formatear, validar y generar documentos. Este
capítulo describe el comando para cada una de estas tareas. Para consultar una
opción, consulta el capítulo [Referencia de comandos](reference.md).

Los ejemplos utilizan el proyecto `handbook` del capítulo [Inicio
rápido](../quick-start.md). Ejecuta los comandos en el directorio `handbook`. En
la salida de los ejemplos, `/home/jane/handbook` es la ruta de este directorio.

En este capítulo:

- [Forma de los comandos](#cli-command-form): los comandos y las opciones
  globales
- [Generar un documento](#build), con la [Seleccionar la ruta de
  salida](#cli-output-path), el [Establecer el directorio base](#cli-base-dir) y
  los [Gestionar enlaces rotos](#cli-broken-links)
- [Sobrescribir parámetros del documento](#metadata-overrides) para un comando
- [Previsualizar un documento (`serve`)](#serve)
- [Volver a generar tras cada cambio (`watch`)](#watch)
- [Validar un documento (`check`)](#check) antes de generarlo
- [Formatear los archivos fuente (`fmt`)](#fmt)
- [Leer un parámetro del documento (`meta`)](#meta) en un script
- [Caché de artefactos](#cache): el almacén de diagramas renderizados

## Forma de los comandos {#cli-command-form}

Una línea de comandos tiene esta forma:

~~~text
docbake [global flags] <command> [flags]
~~~

La figura muestra la secuencia de comandos durante el trabajo.

Figure: Comandos en el ciclo de trabajo {#cli-work-cycle}

~~~d2 {width=100%}
direction: right
edit -> serve
edit -> fmt -> check -> build
check -> publish
~~~

Los comandos son:

`build`
:  Escribe el documento en un formato de salida. Consulta la sección [Generar un
   documento](#build).

`serve`
:  Muestra el documento en un navegador y vuelve a cargar la página tras cada
   cambio. Consulta la sección [Previsualizar un documento (`serve`)](#serve).

`watch`
:  Vuelve a generar el documento tras cada cambio. Consulta la sección [Volver a
   generar tras cada cambio (`watch`)](#watch).

`check`
:  Valida los enlaces y los diagramas. Este comando no escribe archivos.
   Consulta la sección [Validar un documento (`check`)](#check).

`fmt`
:  Formatea archivos fuente Markdown. Consulta la sección [Formatear los
   archivos fuente (`fmt`)](#fmt).

`meta`
:  Imprime un parámetro del documento. Consulta la sección [Leer un parámetro
   del documento (`meta`)](#meta).

`publish`, `auth`
:  Publican el documento en Confluence o Google Docs y almacenan las
   credenciales. Consulta el capítulo [Publicación](publish.md).

`translate`
:  Traduce el documento a otro idioma y mantiene la traducción sincronizada con
   el original. Consulta el capítulo [Traducción](translate.md).

`init-theme`
:  Copia un tema en un directorio. Consulta la sección [Crear un tema a partir
   del tema integrado](theme-dev.md#custom-themes-start).

`dump`, `parse`
:  Imprimen cómo lee Docbake el documento. Úsalos cuando un ID de encabezado o
   un enlace dé un resultado incorrecto. Consulta la sección
   [Depuración](reference.md#debugging) del capítulo «Referencia de comandos».

### Opciones globales {#cli-global-flags}

Cada comando acepta estas opciones:

`-t <THEME>`, `--theme <THEME>`
:  Selecciona el tema por nombre o por directorio. El valor predeterminado es el
   tema integrado. Consulta la sección [Seleccionar un
   tema](themes.md#themes-select).

`--theme-set <KEY=VALUE>`
:  Establece un parámetro del tema. Puedes indicar esta opción más de una vez.
   Consulta la sección [Establecer los parámetros del
   tema](themes.md#theme-parameters). Docbake 0.3.0 y las versiones posteriores
   disponen de esta opción.

`--cache <CACHE>`
:  Establece el directorio de la caché de artefactos. Consulta la sección [Caché
   de artefactos](#cache).

`--no-cache`
:  Desactiva la caché de artefactos.

`--debug-dump`
:  Imprime mensajes de progreso en `stderr`. Consulta la sección
   [Depuración](reference.md#debugging) del capítulo «Referencia de comandos».

Puedes colocar una opción global antes o después del nombre del comando. Estos
dos comandos dan el mismo resultado:

~~~
$ docbake --theme-set fonts=corporate build -f page -i index.md -o out/handbook.html
$ docbake build -f page -i index.md -o out/handbook.html --theme-set fonts=corporate
~~~

### Ayuda y versión {#cli-help}

La opción `-h` imprime la ayuda breve de `docbake` o de un comando. La opción
`--help` y el comando `help` imprimen la ayuda completa. La opción `-V` imprime
la versión.

~~~
$ docbake build -h
$ docbake build --help
$ docbake help build
$ docbake -V
docbake 0.6.0
~~~

## Generar un documento {#build}

El comando `build` lee el archivo raíz y escribe el documento en un formato de
salida. El comando necesita tres opciones: `-f` (el formato de salida), `-i` (el
archivo raíz) y `-o` (el archivo o directorio de salida).

~~~
$ docbake build -f page -i index.md -o out/handbook.html
$ docbake build -f site -i index.md -o out/site
$ docbake build -f pdf -i index.md -o out/handbook.pdf
$ docbake build -f docx -i index.md -o out/handbook.docx
$ docbake build -f markdown -i index.md -o out/handbook.md
$ docbake build -f typst -i index.md -o out/typst
~~~

Consulta el capítulo [Formatos de salida](formats.md) para conocer el resultado
de cada formato de salida. El formato de salida `pdf` necesita
[Typst](../install.md#install-typst).

Para los formatos de salida `page` y `site`, la opción `-i` acepta más de un
archivo raíz, uno por cada idioma. Consulta la sección [Conjunto de
idiomas](formats.md#formats-language-set) del capítulo «Formatos de salida».

Cuando la generación se realiza correctamente, `build` no imprime ningún mensaje
y termina con el código de salida 0. Para el formato de salida `pdf`, Typst
puede imprimir sus propias advertencias.

:::warning
Cuando una herramienta de diagramas falla o no está instalada, `build` imprime
en `stderr` una línea que comienza por `warning:` para cada diagrama que haya
fallado. El comando escribe la salida con un texto en el lugar del diagrama.
Después imprime `Error: N diagrams failed to render` y el código de salida es 1.
Para encontrar estos errores antes de generar el documento, ejecuta
[`check`](#check).
:::

La salida muestra un diagrama que ha fallado de las siguientes formas:

HTML
:  La página muestra el mensaje de error de la herramienta de diagramas.

PDF
:  La página muestra el código fuente del diagrama como un bloque de código.
   Para un diagrama de Draw.io, muestra la ruta del archivo.

DOCX
:  El documento muestra el texto `[Diagram rendering error: ...]` con el mensaje
   de error.

El comando `publish gdoc` imprime las advertencias y publica el documento con
los textos de error. Su código de salida sigue siendo 0. El comando `publish
confluence` se detiene cuando falla una herramienta de diagramas.

## Seleccionar la ruta de salida {#cli-output-path}

El valor de la opción `-o` es un nombre de archivo o un directorio. La regla
depende del formato de salida.

Para `page`, `pdf`, `docx` y `markdown`:

- Si el valor termina en `.html`, `.pdf`, `.md` o `.docx`, es el nombre del
  archivo de salida.
- Si no, el valor es el directorio de salida. El archivo recibe el nombre del
  archivo raíz y la extensión del formato de salida.

Table: Resultado de la opción `-o` para el archivo raíz `index.md` {#cli-output-table}

| Formato de salida | `-o out/handbook.<ext>` | `-o out`         |
| ----------------- | ----------------------- | ---------------- |
| `page`            | `out/handbook.html`     | `out/index.html` |
| `pdf`             | `out/handbook.pdf`      | `out/index.pdf`  |
| `docx`            | `out/handbook.docx`     | `out/index.docx` |
| `markdown`        | `out/handbook.md`       | `out/index.md`   |

Para `site`, el valor siempre es el directorio de salida. `-f site -o out/site`
escribe `out/site/index.html` y un archivo HTML por cada archivo incluido.
Consulta la sección [Sitio](formats.md#formats-site) del capítulo «Formatos de
salida».

Si hay más de un archivo raíz, el valor siempre es el directorio de salida. Cada
idioma se coloca en un subdirectorio cuyo nombre es su código de idioma.
Consulta la sección [Conjunto de idiomas](formats.md#formats-language-set) del
capítulo «Formatos de salida».

Para `typst`:

- Si el valor termina en `.typ`, es el nombre del archivo de salida. `-f typst
  -o out/handbook.typ` escribe `out/handbook.typ`.
- Si no, el valor es el directorio de salida. `-f typst -o out/typst` escribe
  `out/typst/index.typ`.

Docbake crea los directorios de la ruta de salida que no existan. Los formatos
de salida `page`, `site` y `typst` también copian las imágenes en el directorio
de salida. Consulta la sección [Archivos del documento y archivos del
tema](formats.md#formats-html-files) del capítulo «Formatos de salida».

:::note
La extensión de `-o` debe coincidir con el formato de salida. Por ejemplo, `-f
page -o out/handbook.pdf` se detiene con un error que indica la extensión
`.html`.
:::

## Establecer el directorio base {#cli-base-dir}

El directorio base es la raíz de los archivos fuente del documento. La opción
`-b` (`--base`) lo establece. Sin esta opción, el directorio base es el
directorio del archivo raíz. El código fuente de esta guía necesita la opción:

~~~
$ docbake build -f page -i doc/en/index.md -o out.html -b doc
~~~

Consulta la sección [Directorio base](../document.md#base-dir) del capítulo
«Estructura del documento».

## Gestionar enlaces rotos {#cli-broken-links}

Docbake valida cada enlace y cada ruta de imagen al cargar el documento. Para
conocer las reglas, consulta la sección [Enlaces
rotos](../markdown/links.md#links-broken) del capítulo «Enlaces y notas al pie».
Esta sección describe los mensajes y la opción `--broken-links`.

En este ejemplo, `first-day.md` tiene el enlace `[Git](index.md#git)` e
`index.md` no tiene ningún elemento con el ID `git`:

~~~
$ docbake build -f page -i index.md -o out/handbook.html
first-day.md:8: broken link [Git](index.md#git): anchor '#git' not found in index.md
/home/jane/handbook/first-day.md:NodeRef(cell:43, id:44): unresolved visible link target `index.md#git`
Error: aborting due to 1 visible broken target
~~~

Una línea `broken link` comienza con la ruta del archivo en el directorio base y
el número de línea. Después indica el enlace y la causa. Todos los mensajes se
escriben en `stderr`.

La opción `--broken-links` establece qué hace Docbake después de imprimir estas
líneas:

`error`
:  Docbake se detiene y no escribe ningún archivo de salida. Crea el directorio
   de salida si no existe. El código de salida es 1. Este valor es el
   predeterminado para `build`, `publish confluence` y `publish gdoc`.

`warn`
:  Docbake continúa y escribe la salida. Este valor es el predeterminado para
   `serve` y `watch`.

El comando `check` no tiene la opción `--broken-links`. Siempre se detiene ante
un enlace roto.

Usa `warn` cuando generes un solo capítulo. Cualquier archivo Markdown puede ser
un archivo raíz, pero sus enlaces a archivos que no estén en esta generación son
enlaces rotos:

~~~
$ docbake build -f page -i first-day.md -o out/first-day.html \
    --meta title "First day" --broken-links warn
~~~

Solo el contenido visible puede detener un comando. Un enlace roto en un bloque
condicional oculto imprime su línea `broken link` y el comando continúa.

:::warning
Un enlace a un ID que no existe en el mismo archivo, por ejemplo
`[text](#no-such-id)`, no detiene un comando. Docbake imprime la línea `broken
link` y continúa, y `check` pasa la comprobación. Busca líneas `broken link` en
la salida de `check`.
:::

## Sobrescribir parámetros del documento {#metadata-overrides}

Tres opciones cambian los parámetros del documento para un comando. El archivo
fuente no cambia.

`--meta <KEY> <VALUE>`
:  Establece un valor. Puedes indicar esta opción más de una vez.

`--meta-drop <KEY>`
:  Elimina una clave. Puedes indicar esta opción más de una vez.

`--meta-file <PATH>`
:  Combina las claves de un archivo YAML con los metadatos iniciales. Solo
   puedes indicar esta opción una vez.

Los comandos `build`, `serve`, `watch`, `check`, `publish confluence` y `publish
gdoc` aceptan estas opciones. Para conocer los parámetros del documento,
consulta la sección [Parámetros del
documento](../document.md#document-parameters).

### Establecer un valor {#cli-meta-set}

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf \
    --meta version "1.1" --meta author "John Roe"
~~~

Un punto en la clave selecciona una clave en un mapa anidado, por ejemplo
`confluence.space`. Si el mapa anidado no existe, Docbake lo crea.

El valor siempre es una cadena. Sustituye al valor anterior de la clave, y el
tipo del valor anterior no tiene efecto. Si indicas la misma clave dos veces, se
aplica el último valor.

Si una parte de la clave es un valor que no es un mapa, el comando se detiene:

~~~
$ docbake build -f page -i index.md -o out/handbook.html --meta title.short Handbook
Error: --meta: 'title' is not an object when setting 'title.short'
~~~

### Seleccionar variantes {#cli-meta-variants}

El parámetro del documento `variants` es una lista. Cada opción `--meta variants
<NAME>` añade un nombre a esta lista. Los nombres de los metadatos iniciales
permanecen en la lista.

~~~
$ docbake build -f page -i index.md -o out/handbook.html \
    --meta variants enterprise --meta variants internal
~~~

Para sustituir la lista de los metadatos iniciales, elimina primero la clave:

~~~
$ docbake build -f page -i index.md -o out/handbook.html \
    --meta-drop variants --meta variants enterprise
~~~

El atributo `if-variant` de un [div delimitado](../markdown.md#fenced-divs) usa
esta lista. Consulta la sección [Bloques para determinadas
variantes](../markdown/conditional.md#if-variant).

### Eliminar una clave {#cli-meta-drop}

La opción `--meta-drop` elimina una clave y todo su contenido. La clave acepta
la notación con puntos. Una clave que no existe no provoca ningún error.

Usa esta opción para eliminar una lista o un mapa, porque `--meta` solo puede
establecer cadenas. Para ver un ejemplo con la lista `confluence.path`, consulta
la sección [Publicar el documento](publish.md#publishing-confluence-run) del
capítulo «Publicación».

### Combinar un archivo {#cli-meta-file}

La opción `--meta-file` lee un archivo YAML que contiene un mapa. Cada clave de
nivel superior del archivo sustituye a la clave del mismo nombre en los
metadatos iniciales. Por ejemplo, el archivo `enterprise.yml` contiene estas
líneas:

~~~yaml
title: Enterprise Handbook
variants: ["enterprise"]
~~~

Este comando genera el manual con los dos valores del archivo:

~~~
$ docbake build -f page -i index.md -o out/handbook.html --meta-file enterprise.yml
~~~

La combinación no es profunda. Si el archivo contiene la clave `confluence`,
esta clave sustituye todo el mapa `confluence` de los metadatos iniciales.

### Orden de los cambios {#cli-meta-order}

Docbake aplica los cambios en este orden:

1. Los metadatos iniciales del archivo raíz.
2. El archivo de `--meta-file`.
3. Las claves de `--meta-drop`.
4. Los valores de `--meta`.

La posición de las opciones en la línea de comandos no cambia este orden. Por
tanto, `--meta-drop` también elimina una clave que provenga de `--meta-file`.

## Previsualizar un documento (`serve`) {#serve}

El comando `serve` genera el documento, inicia un servidor web local y abre el
documento en el navegador predeterminado. Después de cada cambio en un archivo,
Docbake vuelve a generar el documento y el navegador vuelve a cargar la página.

~~~
$ docbake serve -f page -i index.md
Serving on http://127.0.0.1:52233
File change detected, rebuilding…
Rebuild complete.
~~~

Para detener el servidor, pulsa `Ctrl+C`.

El comando tiene estas características:

- Solo acepta los formatos de salida `page` y `site`.
- El servidor escucha en `127.0.0.1`, por lo que solo tu equipo puede conectarse
  a él.
- El servidor selecciona un puerto libre. Para establecer el puerto, usa la
  opción `-p` (`--port`), por ejemplo `-p 8080`.
- Docbake vigila todos los archivos del directorio base. Si `-t` es un
  directorio de tema, Docbake también vigila este directorio.
- El comando escribe sus archivos en un directorio temporal. No escribe archivos
  en el proyecto.
- El valor predeterminado de `--broken-links` es `warn`, por lo que un enlace
  roto no detiene la previsualización.
- Si una generación falla mientras el servidor está en ejecución, Docbake
  imprime una línea que comienza por `Rebuild failed:` y continúa. El navegador
  muestra la última generación correcta.

Para el formato de salida `site`, el navegador abre la dirección `/`, que es la
página `index.html`. Esta página corresponde al archivo raíz. Consulta la
sección [Sitio](formats.md#formats-site) del capítulo «Formatos de salida».

## Volver a generar tras cada cambio (`watch`) {#watch}

El comando `watch` genera el documento y después vigila los archivos fuente.
Después de cada cambio en un archivo, Docbake vuelve a generar el documento. El
comando no inicia ningún servidor web. Acepta las mismas opciones y los mismos
formatos de salida que `build`.

~~~
$ docbake watch -f pdf -i index.md -o ../out/handbook.pdf
Watching for changes. Press Ctrl+C to stop.
File change detected, rebuilding…
Rebuild complete.
~~~

Para detener el comando, pulsa `Ctrl+C`.

El comando vigila los mismos directorios que `serve`, y el valor predeterminado
de `--broken-links` también es `warn`. Si la primera generación falla, el
comando se detiene con el código de salida 1. Si falla una generación posterior,
Docbake imprime una línea que comienza por `Rebuild failed:` y continúa. Si un
diagrama no se renderiza en la primera generación, Docbake imprime una línea
`warning:` para el diagrama y continúa.

:::warning
Mantén la ruta de salida fuera del directorio base. Si la salida está en el
directorio base, cada generación cambia un archivo vigilado. El comando inicia
entonces una nueva generación después de cada una y no se detiene. En el
proyecto `handbook`, el directorio `out` está en el directorio base, por lo que
el ejemplo escribe en `../out`.
:::

## Validar un documento (`check`) {#check}

El comando `check` carga el documento, valida los enlaces y renderiza cada
diagrama. No escribe archivos de salida. Úsalo antes de generar el documento,
antes de un commit y en la integración continua (CI).

~~~
$ docbake check -f html -i index.md
check passed: 3 anchors, 3 links, 0 diagrams
~~~

La opción `-f` de `check` acepta un perfil: uno de `html`, `pdf`, `docx`,
`confluence`, `markdown`. `html` es el perfil de los formatos de salida `page` y
`site`. El perfil selecciona los bloques condicionales que son visibles.
Consulta la sección [Perfiles](../markdown/conditional.md#format-profiles) del
capítulo «Contenido condicional».

Si el documento es correcto, el comando imprime una línea en `stderr` y el
código de salida es 0. La línea indica el número de elementos con un ID
(anclajes), de enlaces y de diagramas en el contenido visible.

Si el contenido visible tiene un error, el código de salida es 1. El comando
primero valida los enlaces y se detiene ante un enlace roto. Consulta la sección
[Gestionar enlaces rotos](#cli-broken-links). Después renderiza los diagramas e
imprime el mensaje de error de cada diagrama que haya fallado. El mensaje
comienza con la ruta del archivo que contiene el diagrama:

~~~
$ docbake check -f html -i index.md
/home/jane/handbook/first-day.md: ERROR
4
Syntax Error? (Assumed diagram type: sequence)
Error: aborting due to 1 diagram error
~~~

El comando renderiza los diagramas de la siguiente manera:

- Ejecuta PlantUML, D2, Typst y Draw.io para los diagramas de estos tipos. Si
  alguna de estas herramientas no está instalada, el mensaje es `cannot find
  binary path`.
- Para el perfil `docx`, renderiza un diagrama Mermaid a PNG con Mermaid CLI
  (`mmdc`), como hacen la salida DOCX y `publish gdoc`. Si `mmdc` no está
  instalado, el mensaje es `DOCX renders Mermaid only with mmdc: cannot find
  binary path`.
- Para los demás perfiles, renderiza un diagrama Mermaid con `mmdc`. Si `mmdc`
  no está instalado, usa el renderizador integrado de Docbake.
- Para el perfil `html` con `--theme-set diagram-variants=both`, también
  renderiza la copia oscura de cada diagrama. Un diagrama produce un solo error,
  aunque las dos copias sean incorrectas.
- No renderiza un diagrama que esté en la caché de artefactos. Para volver a
  renderizar todos los diagramas, añade `--no-cache`.

El comando acepta `-b`, `--meta`, `--meta-drop` y `--meta-file`. El parámetro
del documento `variants` cambia los bloques que son visibles. Ejecuta `check`
una vez por cada perfil que publiques.

El comando no valida las plantillas ni el archivo `docx.yaml` del tema. Un error
en estos archivos detiene la generación, y `check` pasa la comprobación.

## Formatear los archivos fuente (`fmt`) {#fmt}

El comando `fmt` formatea un archivo Markdown o todos los archivos `.md` de un
directorio y sus subdirectorios. El comando escribe el resultado en los mismos
archivos.

~~~
$ docbake fmt .
~~~

El comando realiza estos cambios:

- Ajusta los párrafos a 80 columnas. Las 80 columnas incluyen la sangría y el
  marcador de un elemento de lista, una cita en bloque, una definición o una
  nota al pie.
- Conserva cada salto de línea forzado de un párrafo y ajusta el texto entre
  ellos. También conserva un salto de línea en un fragmento de código, en el
  HTML en línea, en un atributo title de un enlace y en un valor de atributo.
- Cambia una secuencia de espacios y tabulaciones entre las palabras de un
  párrafo por un espacio. La salida DOCX y Google Docs muestran cada espacio de
  esa secuencia, por lo que el formato cambia la salida del párrafo en estos
  formatos.
- Alinea las columnas de las tablas con barras verticales.
- Elimina los espacios y las tabulaciones al final de las líneas de párrafo, de
  las líneas de encabezado con `#` y de las filas de las tablas con barras
  verticales. Los espacios de un salto de línea forzado se conservan.
- Cambia una línea que solo tiene espacios y tabulaciones por una línea vacía.
  Mantiene como máximo una línea vacía entre bloques y ninguna línea vacía entre
  los metadatos iniciales y el primer bloque.
- Termina el archivo con un salto de línea.

El comando no cambia otro texto, por ejemplo los bloques de código, los bloques
HTML, las tablas de cuadrícula, las tablas multilínea, los números de los
elementos de lista y la forma de los encabezados. Un archivo con finales de
línea CRLF los conserva.

El comando comprueba que el archivo formateado es el mismo documento que la
fuente. Cuando no puede formatear un bloque de esta manera, el bloque se queda
como está y el comando escribe esta línea en `stderr`:

~~~text
warning: <file>:<line>: the block is not formatted: <reason>
~~~

`<line>` es la línea del bloque en el archivo después del comando. La
advertencia no cambia el código de salida, tampoco con la opción `--check`.

Con la opción `--check`, el comando no escribe archivos. Imprime un diff en
`stdout` por cada archivo que necesita un cambio y, a continuación, el código de
salida es 1. Usa este modo en CI y en los hooks de pre-commit. En este ejemplo,
el archivo `draft.md` no está formateado:

~~~
$ docbake fmt --check draft.md
--- a/draft.md
+++ b/draft.md
@@ -1,12 +1,13 @@
 Tools
 =====
 
-Each new team member gets access to the tools of the team on the first day at work.
+Each new team member gets access to the tools of the team on the first day at
+work.
 
-| Tool | Purpose |
-|---|---|
-| Git | Source control |
-| Docbake | Documentation |
+| Tool    | Purpose        |
+| ------- | -------------- |
+| Git     | Source control |
+| Docbake | Documentation  |
 
 1. Ask your mentor
 1. Open the tools page
Error: fmt --check failed: 1 file(s) need formatting
~~~

Formatea el archivo. Entonces el código de salida de `fmt --check` es 0:

~~~
$ docbake fmt draft.md
formatted draft.md
fmt: 1 file(s) formatted
$ docbake fmt --check draft.md
fmt --check: all files are properly formatted
~~~

## Leer un parámetro del documento (`meta`) {#meta}

El comando `meta` imprime en `stdout` un valor de los metadatos iniciales del
archivo raíz. Úsalo en scripts.

~~~
$ docbake meta -i index.md title
Team Handbook
$ docbake meta -i index.md version
1.0
~~~

Un punto en la clave selecciona una clave en un mapa anidado, por ejemplo
`confluence.server`. El comando imprime una cadena, un número o un valor
booleano como texto. Imprime una lista o un mapa como una línea de JSON
(JavaScript Object Notation).

El código de salida muestra si el archivo tiene metadatos iniciales:

- 0: el archivo tiene metadatos iniciales. Si la clave existe y su valor no es
  nulo, el comando imprime el valor. Si no, el comando no imprime nada.
- 1: el archivo no tiene metadatos iniciales, estos están vacíos o no son un
  mapa, o Docbake no puede leer el archivo. El mensaje se escribe en `stderr`.

Este ejemplo coloca la versión del documento en el nombre del archivo PDF:

~~~
$ VERSION=$(docbake meta -i index.md version)
$ docbake build -f pdf -i index.md -o "out/handbook-$VERSION.pdf"
~~~

El comando `meta` solo lee el archivo. No acepta las opciones `--meta`,
`--meta-drop` ni `--meta-file`.

## Caché de artefactos {#cache}

Docbake guarda cada diagrama renderizado (PlantUML, Mermaid, D2, Draw.io, Typst)
en la caché de artefactos. Una generación posterior toma el diagrama de la caché
y no vuelve a ejecutar la herramienta de diagramas. En una prueba con cuatro
diagramas, `check` tardó 4,1 segundos con la caché vacía y 0,01 segundos con la
caché llena.

El directorio de caché predeterminado depende del sistema operativo:

- Linux: `$XDG_CACHE_HOME/docbake`, o `~/.cache/docbake` si la variable no está
  establecida
- macOS: `~/Library/Caches/docbake`
- Windows: `%LOCALAPPDATA%\docbake`

Dos opciones globales controlan la caché:

`--cache <CACHE>`
:  Usa otro directorio. Docbake crea el directorio cuando almacena el primer
   diagrama.

`--no-cache`
:  Desactiva la caché. Docbake vuelve a renderizar cada diagrama. Si indicas las
   dos opciones juntas, se aplica `--no-cache`.

~~~
$ docbake --cache .cache/docbake build -f page -i index.md -o out/handbook.html
$ docbake --no-cache check -f html -i index.md
~~~

La clave de una entrada de la caché es el código fuente del diagrama con el tema
de diagramas aplicado. Por tanto, un cambio en el código fuente del diagrama
genera una nueva entrada. Un cambio en un parámetro del tema genera una nueva
entrada solo para los tipos de diagramas cuyo archivo de tema usa este
parámetro. En el tema integrado, estos son PlantUML y Mermaid. Con
`--theme-set diagram-variants=both`, la copia oscura de un diagrama tiene su
propia entrada.

Las salidas HTML, PDF y Confluence usan las mismas entradas para los diagramas
de PlantUML y D2, por lo que Docbake renderiza cada uno de estos diagramas una
sola vez para los tres formatos. Las salidas HTML y Confluence también usan las
mismas entradas para los diagramas de Typst. La salida DOCX usa imágenes PNG y
tiene sus propias entradas. La salida HTML también tiene sus propias entradas
para los diagramas de Draw.io. El comando `check` usa, con todos los perfiles,
las entradas compartidas para los diagramas de PlantUML, D2 y Typst. El comando
`check -f html` también usa las entradas de Draw.io de la salida HTML, por lo
que una generación HTML posterior a esta validación no vuelve a renderizar estos
diagramas. Con `--theme-set mermaid=svg`, lo mismo se aplica a los diagramas de
Mermaid que renderiza `mmdc`. Docbake no conserva el resultado de su
renderizador de Mermaid integrado para la salida HTML ni para `check -f html`.
Por tanto, cada comando nuevo vuelve a iniciar `mmdc` para un diagrama que
`mmdc` no puede renderizar. Un comando `serve` en ejecución inicia `mmdc` una
sola vez para un diagrama de este tipo. Después de instalar o reparar `mmdc`,
vuelve a iniciar el comando `serve`.

La clave no incluye la versión de la herramienta de diagramas y Docbake no
elimina entradas de la caché. Para vaciar la caché, elimina el directorio. Vacía
la caché o usa `--no-cache` después de instalar otra versión de una herramienta
de diagramas.

## Temas relacionados {#command-line-related}

- [Referencia de comandos](reference.md): todas las opciones, el código de
  salida, los flujos de salida y las variables de entorno.
- [Formatos de salida](formats.md): el contenido de la salida para cada formato.
- [Publicación](publish.md): los comandos `publish` y `auth`.
- [GitHub Action](github-action.md): `check` y `build` en un flujo de trabajo.
- [Temas](themes.md): las opciones `-t` y `--theme-set`.
