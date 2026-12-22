---
lang: es-ES
source: ../../en/builder/formats.md bbde230c42324610515d2ae4e46a8589c360a12a
---
# Formatos de salida {#output-formats}

Docbake genera seis formatos de salida a partir de un conjunto de archivos
Markdown. Este capítulo muestra qué genera cada formato de salida y dónde se
guardan los archivos. También enumera las diferencias entre las salidas y las
condiciones para una generación reproducible.

## Comparación de formatos {#formats-comparison}

Selecciona el formato de salida según el uso del documento:

- Un lector abre un archivo en un navegador y utiliza la búsqueda: `page`.
  Consulta la sección [Página y sitio HTML](#html).
- Un servidor web muestra una página por cada archivo fuente: `site`. Consulta
  la sección [Página y sitio HTML](#html).
- Un lector imprime el documento o lo obtiene como un solo archivo: `pdf`.
  Consulta la sección [PDF](#pdf).
- Un revisor edita el documento en un procesador de textos: `docx`. Consulta la
  sección [DOCX](#docx).
- Modificas el marcado de Typst antes de compilar el PDF: `typst`. Consulta la
  sección [Typst](#typst).
- Un programa lee el documento completo como Markdown sin procesar: `markdown`.
  Consulta la sección [Markdown](#format-markdown).
- Tu equipo utiliza Confluence o Google Docs: el comando `publish`. Consulta el
  capítulo [Publicación](publish.md).

Table: Comandos y sus resultados {#formats-table}

| Comando              | Resultado                          | Perfil       |
| -------------------- | ---------------------------------- | ------------ |
| `build -f page`      | Un archivo HTML                    | `html`       |
| `build -f site`      | Un archivo HTML por archivo fuente | `html`       |
| `build -f pdf`       | Un archivo PDF                     | `pdf`        |
| `build -f typst`     | Un archivo `.typ`                  | `pdf`        |
| `build -f docx`      | Un archivo DOCX                    | `docx`       |
| `build -f markdown`  | Un archivo Markdown                | `markdown`   |
| `publish confluence` | Una página de Confluence           | `confluence` |
| `publish gdoc`       | Un documento de Google Docs        | `docx`       |

El perfil es el nombre que utilizan las condiciones `if-format` y la opción
`check -f`. Consulta la sección
[Perfiles](../markdown/conditional.md#format-profiles) del capítulo «Contenido
condicional».

Solo el formato de salida `pdf` necesita una herramienta externa para generar el
propio archivo de salida: Typst. Los diagramas necesitan sus propias
herramientas. Consulta la sección [Herramientas
externas](../install.md#external-tools) del capítulo «Instalación».

La opción `-f` también acepta otros tres nombres: `html` para `page`,
`html-multi` para `site` y `docx-gdoc` para `docx`. Para conocer las reglas de
la opción `-o`, consulta la sección [Seleccionar la ruta de
salida](cli.md#cli-output-path) del capítulo «Línea de comandos».

El comando `build` no se detiene cuando falla una herramienta de diagramas.
Consulta la sección [Generar un documento](cli.md#build) del capítulo «Línea de
comandos».

Los ejemplos de este capítulo utilizan el proyecto `handbook` del capítulo
[Inicio rápido](../quick-start.md): el archivo raíz `index.md` y el archivo de
capítulo `first-day.md`. Ejecuta los comandos en el directorio `handbook`.

## Página y sitio HTML {#html}

Los formatos de salida `page` y `site` generan HTML. Utilizan el mismo tema y el
perfil `html`. El formato de salida `page` reúne todo el documento en un solo
archivo. El formato de salida `site` genera una página por cada archivo fuente.

Para ver el resultado en un navegador mientras escribes, utiliza el comando de
la sección [Previsualizar un documento (`serve`)](cli.md#serve). Para las
fuentes y los modos de color de las páginas, consulta la sección [El tema
integrado](themes.md#default-theme) del capítulo «Temas».

### Página única {#formats-page}

~~~
$ docbake build -f page -i index.md -o out/handbook.html
~~~

Este comando genera el archivo `out/handbook.html`. El archivo contiene el texto
de todos los archivos fuente, los estilos y los scripts. El índice de búsqueda
se encuentra en el archivo `out/assets/search-index.js`. Consulta la sección
[Índice y búsqueda](#formats-html-toc).

### Sitio {#formats-site}

~~~
$ docbake build -f site -i index.md -o out/site
~~~

Este comando genera estos archivos:

~~~text
out/site/
  index.html
  first-day.html
~~~

Docbake crea las páginas con estas reglas:

- El archivo raíz y cada uno de los demás archivos fuente que tienen contenido
  visible se convierten en una página cada uno. El archivo raíz también obtiene
  una página cuando solo contiene un bloque de inclusión.
- La página del archivo raíz es `index.html`. Si un archivo incluido también da
  lugar a `index.html`, por ejemplo `index.md` junto al archivo raíz, el archivo
  raíz conserva su nombre y el archivo incluido da lugar a `index.html`.
- La ruta de cada una de las demás páginas es la ruta de su archivo fuente desde
  el directorio del archivo raíz. La extensión es `.html`.
- Un archivo fuente que no está dentro del directorio del archivo raíz obtiene
  su ruta a partir del directorio base.
- Los encabezados de una página conservan los niveles que tienen en el archivo
  fuente.
- Un enlace a otro archivo fuente se convierte en un enlace a la página de ese
  archivo.
- Cada página tiene sus propias notas al pie. Los números de las notas al pie
  comienzan en 1 en cada página.

Cada página tiene estos elementos de navegación:

- Una barra lateral con el árbol de todas las páginas. El título de una página
  es su primer encabezado. Una página raíz sin encabezados muestra el campo
  `title` de los metadatos iniciales. Otra página sin encabezados muestra su
  nombre de archivo.
- Enlaces a la página anterior y a la página siguiente.
- Para una página situada debajo de otra, la ruta desde la parte superior del
  árbol.
- Una lista de los encabezados de la página, con el título «En esta página». El
  tema integrado solo muestra esta lista en una ventana de más de 1280 píxeles
  de ancho.

El nivel del encabezado en el [bloque de inclusión](../document.md#include)
determina la posición de una página en el árbol. Un archivo que incluyes con
`##` va debajo del último archivo que incluiste con `#`.

:::tip
Añade algo de texto al archivo raíz. Así, un servidor web encontrará
`index.html` como página de inicio.
:::

Docbake no elimina archivos del directorio de salida. Si cambias el nombre de un
archivo fuente o lo eliminas, elimina el directorio de salida antes de la
siguiente generación.

### Conjunto de idiomas {#formats-language-set}

Un conjunto de idiomas es un documento en varios idiomas. Cada idioma tiene su
propio archivo raíz, por ejemplo `docs/en/index.md` y `docs/es/index.md`. Para
crear los archivos fuente de un nuevo idioma, utiliza el [comando
`translate`](translate.md).

Para generar un conjunto de idiomas, proporciona más de un archivo raíz a la
opción `-i`. Solo los formatos de salida `page` y `site` aceptan más de un
archivo raíz. El valor de `-o` es siempre un directorio.

~~~
$ docbake build -f site -b docs -i docs/en/index.md docs/es/index.md -o out/site
$ docbake build -f site -b docs -i docs/*/index.md -o out/site
~~~

El primer comando genera estos archivos:

~~~text
out/site/
  index.html
  en/
    index.html
    first-day.html
  es/
    index.html
    first-day.html
~~~

Docbake genera cada archivo raíz en su propio directorio según las reglas del
formato de salida. El nombre del directorio es el código de idioma. El código de
idioma es la parte del parámetro del documento `lang` que precede al primer
guion, en minúsculas. Por ejemplo, `es-ES` da lugar a `es`. Un archivo raíz sin
`lang` recibe el código `en`. Si dos archivos raíz dan lugar al mismo código, la
generación se detiene con un error. El orden de los archivos raíz determina el
orden de los idiomas.

El archivo `index.html` del directorio de salida dirige el navegador a la
primera página del primer idioma.

La cabecera de cada página tiene un selector de idioma. El selector muestra el
código de idioma de la página en mayúsculas, por ejemplo `EN`. Haz clic en el
selector para ver los códigos de los demás idiomas. Haz clic en un código para
abrir la misma página en ese idioma:

- Si el otro idioma tiene una página con la misma ruta, el navegador abre esa
  página. El navegador permanece en la misma sección de la página porque el
  comando `translate` conserva los ID de los encabezados.
- Si no, el navegador abre la primera página del otro idioma.

El elemento `<head>` de cada página tiene un elemento `<link rel="alternate"
hreflang="...">` por cada idioma que tiene una página con la misma ruta.

Cada directorio de idioma tiene sus propios [Archivos del documento y archivos
del tema](#formats-html-files) y su propio índice de búsqueda.

Los comandos `serve` y `watch` solo aceptan un archivo raíz.

### Archivos del documento y archivos del tema {#formats-html-files}

Los formatos de salida `page` y `site` pueden generar dos directorios. Para
`site`, están en el directorio de salida. Para `page`, están junto al archivo
HTML.

`static`
:  Los archivos del documento: las imágenes, el logotipo y los demás archivos
   locales a los que enlaza el texto visible. Cada archivo conserva su ruta
   desde el [directorio base](../document.md#base-dir).

`assets`
:  Los archivos del tema: el directorio `assets` de un tema personalizado, los
   archivos que necesitan los parámetros del tema seleccionado y el índice de
   búsqueda. El tema integrado genera el índice de búsqueda en
   `assets/search-index.js`. Con `--theme-set web-fonts=bundled`, también genera
   los archivos de fuentes en `assets/fonts`.

Por ejemplo, el manual recibe la imagen `images/office.png` y el logotipo
`assets/logo.svg`. La generación de `site` produce entonces estos archivos:

~~~text
out/site/
  index.html
  first-day.html
  assets/
    search-index.js
  static/
    assets/
      logo.svg
    images/
      office.png
~~~

Todos los enlaces desde los archivos HTML a estos directorios son relativos.
Para publicar el resultado, copia los archivos HTML junto con los dos
directorios.

### Índice y búsqueda {#formats-html-toc}

En el formato de salida `page`, la barra lateral muestra el índice del documento
completo. En el formato de salida `site`, la lista «En esta página» muestra los
encabezados de una página. Para eliminar un encabezado de estas listas, consulta
la sección [Encabezados](../markdown/text.md#headings) del capítulo «Texto».

La cabecera de cada página tiene un campo de búsqueda. La búsqueda encuentra
secciones por su encabezado, por su leyenda y por su texto. En el formato de
salida `site`, la búsqueda encuentra secciones en todas las páginas. Para ir al
campo de búsqueda, pulsa `/`.

Todas las páginas utilizan un único índice de búsqueda, el archivo
`assets/search-index.js`. Una página carga el índice y la biblioteca Fuse.js
cuando el campo de búsqueda recibe el foco. La búsqueda también funciona cuando
el lector abre el archivo HTML desde el disco.

Para insertar el índice de búsqueda en cada página, establece el parámetro del
tema `search` en `inline`. Para generar la salida sin búsqueda, establécelo en
`off`. Consulta la sección [Búsqueda](themes.md#themes-search).

### Diagramas en HTML {#formats-html-diagrams}

Docbake renderiza los diagramas de PlantUML, D2, Draw.io y Typst durante la
generación. Inserta cada resultado en el archivo HTML como SVG integrado, por lo
que los diagramas no añaden archivos al directorio de salida. El navegador del
lector renderiza los diagramas de Mermaid. Con `--theme-set mermaid=svg`,
Docbake también inserta los diagramas de Mermaid en el archivo HTML como SVG
integrado. Consulta la sección [Mermaid en HTML, PDF y
DOCX](../markdown/diagrams.md#mermaid-pdf) del capítulo «Diagramas».

Las páginas cargan sus fuentes y dos bibliotecas de scripts desde internet.
Consulta la sección [Salida reproducible](#formats-reproducible).

## PDF {#pdf}

El formato de salida `pdf` genera un archivo PDF. Docbake crea el PDF con el
sistema de composición tipográfica [Typst](https://typst.app/). El comando
`typst` debe estar en `PATH`. Consulta la sección [Herramientas
externas](../install.md#external-tools) del capítulo «Instalación».

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf
~~~

Este comando genera `out/handbook.pdf` y ningún otro archivo.

Figure: Pasos de una generación de PDF {#formats-pdf-steps}

~~~plantuml
@startuml
left to right direction
rectangle "Archivos\nMarkdown" as md
rectangle "Marcado Typst\ndel texto" as body
rectangle "Archivo .typ\ncompleto" as typ
rectangle "Archivo\nPDF" as pdf
md --> body : Docbake
body --> typ : template.typ
typ --> pdf : typst compile
@enduml
~~~

Una generación de PDF tiene estos pasos:

1. Docbake traduce el texto del documento a marcado Typst.
2. Docbake inserta este marcado en la plantilla `template.typ` del tema. El
   resultado es el archivo `.typ` completo. Consulta la sección [Plantilla de
   PDF](theme-dev.md#pdf-template) del capítulo «Temas personalizados».
3. Docbake escribe el archivo `.typ` y los archivos del documento en un
   directorio temporal.
4. Docbake ejecuta `typst compile` y proporciona las fuentes del tema a Typst.
   Consulta la sección [Fuentes en cada formato de
   salida](themes.md#theme-fonts) del capítulo «Temas».
5. Typst escribe el archivo PDF en la ruta de salida.

Si el comando `typst` no está en `PATH`, la generación se detiene con este
mensaje:

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf
Error: failed to start `typst compile`

Caused by:
    No such file or directory (os error 2)
~~~

## Typst {#typst}

El formato de salida `typst` genera el archivo `.typ` de una generación de PDF y
se detiene antes del paso `typst compile`. Úsalo para examinar o modificar el
marcado Typst, o para compilar el PDF en otro equipo.

~~~
$ docbake build -f typst -i index.md -o out/typst
~~~

El comando genera `out/typst/index.typ`. Si la opción `-o` termina en `.typ`,
indica el archivo de salida, y el directorio de ese archivo es el directorio de
salida. El directorio de salida puede contener más archivos:

- El archivo `.typ` tiene el nombre del archivo raíz. Contiene los diagramas de
  PlantUML, Mermaid, D2 y Typst como texto SVG.
- Un directorio `static` contiene las imágenes del documento, como en la salida
  HTML.
- Un directorio `assets` contiene los archivos estáticos del tema, si el tema
  tiene un directorio `assets`. Consulta la sección [Recursos
  estáticos](theme-dev.md#custom-themes-assets) del capítulo «Temas
  personalizados».
- Cada diagrama de Draw.io es un archivo PDF junto al archivo `.typ`, por
  ejemplo `drawio-0.pdf`.

Para crear el archivo PDF, ejecuta `typst compile out/typst/index.typ`. El
directorio de salida no contiene las fuentes del tema. Para proporcionárselas a
Typst, consulta la sección [Fuentes en cada formato de
salida](themes.md#theme-fonts) del capítulo «Temas».

## DOCX {#docx}

El formato de salida `docx` genera un archivo DOCX para Microsoft Word y
programas compatibles. El archivo contiene todas las imágenes y los diagramas.

~~~
$ docbake build -f docx -i index.md -o out/handbook.docx
~~~

El comando `publish gdoc` utiliza el mismo motor de renderizado. Por tanto,
`build -f docx` te muestra el documento que Docbake envía a Google Docs.
Consulta la sección [Google Docs](publish.md#google-docs) del capítulo
«Publicación».

El archivo DOCX tiene estas propiedades:

Estilos
:  Cada elemento tiene un estilo con nombre, por ejemplo `Title`, `Heading1`,
   `Caption`, `CodeBlock`, `Quote` o `DataTable` para las tablas. Para cambiar
   el tamaño de página, las fuentes y los colores, consulta la sección [Estilos
   DOCX](theme-dev.md#docx-styles) del capítulo «Temas personalizados».

Índice
:  El índice es un campo del procesador de textos. El archivo indica a Word que
   actualice los campos cuando lo abra. Word pide entonces actualizar los campos
   y muestra los números de página correctos. Hasta que se actualicen los
   campos, cada entrada muestra el número de página 1.

Diagramas e imágenes
:  Docbake renderiza cada diagrama en PNG y convierte a PNG los logotipos o
   imágenes SVG. Para conocer las limitaciones, consulta la sección
   [Imágenes](../markdown/images.md#images-formats).

Fuentes
:  El archivo hace referencia a las fuentes por su nombre y no contiene archivos
   de fuentes. Consulta la sección [Fuentes en cada formato de
   salida](themes.md#theme-fonts) del capítulo «Temas».

Propiedades del documento
:  El título del documento y una propiedad personalizada `Version`.

## Markdown {#format-markdown}

El formato de salida `markdown` genera el documento completo como un solo
archivo Markdown. Úsalo para ver el documento después de que Docbake una los
archivos fuente. También puedes proporcionar el archivo a un programa que lea
Markdown sin procesar.

~~~
$ docbake build -f markdown -i index.md -o out/handbook.md
~~~

Docbake realiza estos cambios en el texto fuente:

- Sustituye cada bloque de inclusión por el texto de los archivos incluidos.
- Elimina los metadatos iniciales.
- Cambia cada encabezado al nivel que establece el bloque de inclusión.
- Asigna a cada encabezado un identificador explícito (ID).
- Cambia cada enlace a otro archivo fuente por un enlace a un ID.
- Traslada todas las definiciones de notas al pie al final del archivo.
- Elimina los bloques que están ocultos para el perfil `markdown`.
- Cambia cada ruta de imagen por una ruta desde el directorio base.
- Vuelve a escribir el texto Markdown de cada bloque. Por ejemplo, cada
  encabezado empieza con caracteres `#`. Los elementos de una lista ordenada
  reciben números consecutivos a partir del número del primer elemento. Una
  separación temática es `---`, o `***` al principio del archivo.
- Da formato al texto con las reglas del comando de la sección [Formatear los
  archivos fuente (`fmt`)](cli.md#fmt).

Por ejemplo, `first-day.md` tiene el enlace `[welcome page](index.md#welcome)`.
En el archivo de salida, este enlace es `[welcome page](#welcome)`.

Otras partes del texto permanecen como en el original:

- Docbake no renderiza los diagramas. Un bloque de código de diagrama sigue
  siendo un bloque de código y un enlace a un archivo de diagrama sigue siendo
  un enlace de imagen. Por tanto, este formato de salida no necesita
  herramientas de diagramas.
- Docbake no copia los archivos de imagen.
- El HTML en línea permanece en el texto.
- Un bloque condicional visible conserva sus atributos `if-format` e
  `if-variant`.
- Una nota al pie conserva su etiqueta.

:::note
Si dos archivos fuente utilizan la misma etiqueta de nota al pie, la salida
contiene dos definiciones con esa etiqueta. Utiliza etiquetas únicas en el
documento cuando generes este formato de salida.
:::

Cuando las reglas de `fmt` no pueden dar formato a un bloque de la salida, el
bloque se queda como Docbake lo escribe. Entonces `build` escribe esta línea en
`stderr`:

~~~text
warning: <file>:<line>: the block is not formatted: <reason>
~~~

`<file>` es el archivo de salida y `<line>` es la línea del bloque en el archivo
de salida. La advertencia no cambia el código de salida.

## Diferencias entre las salidas {#formats-differences}

Cada capítulo de sintaxis muestra cómo difiere su elemento entre las salidas,
justo después del ejemplo. Esta lista recoge las diferencias que afectan al
documento completo:

HTML
:  La cabecera de la página muestra el título. No hay portada. Los encabezados
   no tienen números. El índice incluye todos los niveles de encabezado.

PDF
:  El documento comienza con una portada y un índice con tres niveles de
   encabezado. El parámetro del tema `toc-depth` establece el número de niveles.
   Los encabezados tienen números, por ejemplo `1.2.1.`. La cabecera de la
   página muestra el logotipo y el título. El pie de página muestra la versión y
   el número de página.

DOCX
:  El documento comienza con una portada y un índice con tres niveles de
   encabezado. Los encabezados no tienen números. La cabecera y el pie de página
   son iguales que en la salida PDF. Un documento sin el parámetro `title` no
   tiene portada.

Confluence
:  La página comienza con la macro de índice de Confluence. Consulta la sección
   [Confluence](publish.md#confluence) del capítulo «Publicación».

Markdown
:  El archivo no tiene portada ni índice.

La portada muestra el logotipo, el título, el subtítulo, la versión, la fecha y
el autor. Docbake lee estos valores de los [parámetros del
documento](../document.md#document-parameters). Un valor que el documento no
establece no aparece en la portada.

Para las diferencias de un elemento concreto, consulta estas secciones:

- [Leyendas](../markdown/links.md#captions): posición y números.
- [Notas al pie](../markdown/links.md#footnotes): final del documento o pie de
  página.
- [HTML en línea](../markdown/text.md#inline-html): etiquetas HTML en cada
  salida.
- [Enlaces en el documento](../markdown/links.md#document-links): enlaces que se
  convierten en texto sin formato.
- [Imágenes](../markdown/images.md#images-formats): texto en archivos de imagen
  SVG en la salida DOCX.
- [Mermaid en HTML, PDF y DOCX](../markdown/diagrams.md#mermaid-pdf): el motor
  de renderizado de cada salida.

## Salida reproducible {#formats-reproducible}

Dos generaciones producen los mismos archivos de salida cuando estos elementos
son iguales: los archivos fuente, la versión de Docbake, el tema con sus
parámetros y las versiones de las herramientas de diagramas. Esto se cumple para
los formatos de salida `page`, `site`, `typst`, `docx` y `markdown`.

Un archivo PDF contiene su hora de creación, por lo que dos generaciones
producen archivos diferentes. Para obtener el mismo archivo PDF, establece la
variable de entorno `SOURCE_DATE_EPOCH` en una hora fija antes de cada
generación. Typst lee esta variable.

~~~
$ SOURCE_DATE_EPOCH=1700000000 docbake build -f pdf -i index.md -o out/handbook.pdf
~~~

Docbake lee un diagrama renderizado de la caché de artefactos cuando el código
fuente del diagrama es el mismo. Una nueva versión de una herramienta de
diagramas no cambia un diagrama almacenado en caché. Consulta la sección [Caché
de artefactos](cli.md#cache) del capítulo «Línea de comandos».

Los comandos `build` y `check` no abren ninguna conexión de red. El comando
`publish` y el comando `auth gdoc` se conectan al servidor de Confluence o a
Google.

Un archivo PDF, un archivo DOCX y un archivo Markdown no necesitan conexión de
red cuando un lector los abre. Una página HTML del tema integrado carga estos
recursos en el navegador del lector:

- Las fuentes, desde Google Fonts. Con `--theme-set web-fonts=bundled`, la
  página utiliza los archivos de fuentes de `assets/fonts`.
- La biblioteca Fuse.js para la búsqueda, versión 6.6.2, desde la red de
  distribución de contenidos (CDN) jsDelivr. La página la carga solo cuando el
  campo de búsqueda recibe el foco. Con `--theme-set search=inline`, la página
  la carga al abrirse. Con `--theme-set search=off`, la página no la carga.
- La biblioteca Mermaid, versión 12.4.0, desde la misma CDN, solo en una página
  con un diagrama de Mermaid. Con `--theme-set mermaid=svg`, la página no la
  carga.

## Temas relacionados {#formats-related}

- [Línea de comandos](cli.md): el comando `build` y la ruta de salida.
- [Contenido condicional](../markdown/conditional.md#if-format): texto que solo
  muestran algunos formatos de salida.
- [Publicación](publish.md): Confluence y Google Docs.
- [Temas](themes.md): selección de temas, fuentes y modos de color.
- [Temas personalizados](theme-dev.md#templates): las plantillas de los formatos
  de salida HTML y PDF.
