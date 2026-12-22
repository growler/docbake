---
lang: es-ES
source: ../../en/builder/themes.md d968dde0426a52fb5f07258d7e04c598448d217f
---
# Temas {#themes}

Un tema establece el aspecto de la salida: el diseño de página, las fuentes, los
colores y el estilo de los diagramas. Este capítulo explica cómo seleccionar un
tema, cómo establecer sus parámetros y cómo se incorporan las fuentes a cada
formato de salida. Para crear un tema propio, consulta el capítulo [Temas
personalizados](theme-dev.md).

Docbake tiene un tema integrado llamado `default`. Los parámetros del tema
modifican su aspecto. Por ejemplo, este comando genera el manual del capítulo
[Inicio rápido](../quick-start.md) como archivo PDF con las fuentes IBM Plex:

~~~
$ docbake --theme-set fonts=corporate build -f pdf \
    -i handbook/index.md -o out/handbook.pdf
~~~

## Partes de un tema {#themes-scope}

Un tema es un conjunto de archivos. Cada salida utiliza una parte distinta del
tema:

HTML
:  La plantilla de página, la hoja de estilos, las fuentes web y los modos de
   color.

PDF
:  La plantilla de Typst y los archivos de fuentes. El formato de salida `typst`
   utiliza la misma plantilla.

DOCX
:  El tamaño de página, los márgenes, las fuentes, los colores y los estilos de
   párrafo. El comando `publish gdoc` utiliza la misma configuración.

Confluence
:  Solo el estilo de los diagramas.

Markdown
:  Ninguna parte. El formato de salida `markdown` no utiliza el tema.

En cada salida que muestra diagramas, el tema establece el estilo de los
diagramas de PlantUML, Mermaid y D2.

## Seleccionar un tema {#themes-select}

La opción global `-t` (`--theme`) selecciona el tema. Sin esta opción, Docbake
utiliza el tema integrado.

~~~
$ docbake -t my-theme build -f page -i handbook/index.md -o out/handbook.html
~~~

Docbake interpreta el valor de la opción en este orden:

1. El nombre del tema integrado, `default`.
2. La ruta a un directorio de tema.

Si el valor no es `default` ni un directorio, el comando se detiene:

~~~
$ docbake -t no-such-dir build -f page -i handbook/index.md -o out/handbook.html
Error: failed to resolve theme path no-such-dir

Caused by:
    No such file or directory (os error 2)
~~~

:::note
El valor `default` sin más selecciona el tema integrado, incluso si existe un
directorio con ese nombre. En ese caso, Docbake muestra una advertencia. Para
seleccionar un directorio local llamado `default`, indica una ruta, por ejemplo
`./default` o `default/`.
:::

## El tema integrado {#default-theme}

El tema integrado forma parte del archivo ejecutable `docbake`, junto con sus
archivos de fuentes. No necesita instalación.

Un conjunto de fuentes del tema tiene tres fuentes: una con serifas, una sin
serifas y una monoespaciada. Las salidas utilizan estas fuentes para distintos
fines:

HTML
:  La fuente sin serifas para el cuerpo del texto y los encabezados, y la
   monoespaciada para el código.

PDF
:  La fuente con serifas para el cuerpo del texto, la fuente sin serifas para
   los encabezados y el título, y la monoespaciada para el código.

DOCX
:  Los mismos usos que en la salida HTML.

Para seleccionar un conjunto de fuentes, consulta la sección [Conjuntos de
fuentes](#themes-font-sets).

### Modos de color {#themes-color-modes}

La salida HTML del tema integrado tiene un modo claro y un modo oscuro:

- En la primera visita, la página utiliza el modo de color del sistema
  operativo.
- El botón de la cabecera de la página cambia el modo de color.
- El navegador guarda la última selección en su almacenamiento local, con la
  clave `docbake-theme`.

Los diagramas tienen los colores de una página clara. En el modo oscuro, cada
diagrama permanece sobre un panel claro. Para obtener diagramas con colores
oscuros en el modo oscuro, consulta la sección [Variantes de
diagramas](#themes-diagram-variants).

Las salidas PDF y DOCX tienen un único conjunto de colores.

## Establecer los parámetros del tema {#theme-parameters}

Un parámetro de tema es una opción con nombre de un tema. Cada parámetro tiene
una lista de valores y un valor predeterminado. La opción global `--theme-set
KEY=VALUE` selecciona un valor, como muestra el comando al principio de este
capítulo. Docbake 0.3.0 y las versiones posteriores disponen de esta opción.

- Para establecer dos parámetros de tema, indica la opción dos veces.
- Si indicas la misma clave dos veces, se aplica el último valor.
- Un parámetro de tema sin una opción `--theme-set` tiene su valor
  predeterminado.

El tema integrado tiene siete parámetros de tema: `fonts`, `web-fonts`,
`search`, `toc-depth`, `footnotes`, `mermaid` y `diagram-variants`. Un tema
personalizado puede tener otros parámetros o ninguno.

### Conjuntos de fuentes {#themes-font-sets}

El parámetro de tema `fonts` selecciona el conjunto de fuentes. El valor
predeterminado es `academic`.

Table: Valores del parámetro de tema `fonts` {#themes-font-set-values}

| Valor          | Fuente con serifas | Fuente sin serifas | Fuente monoespaciada |
| -------------- | ------------------ | ------------------ | -------------------- |
| `academic`     | PT Serif           | PT Sans            | PT Mono              |
| `corporate`    | IBM Plex Serif     | IBM Plex Sans      | IBM Plex Mono        |
| `versatile`    | Source Serif 4     | Source Sans 3      | Source Code Pro      |
| `contemporary` | Literata           | Inter              | Fira Code            |
| `neutral`      | Noto Serif         | Noto Sans          | Noto Sans Mono       |

Cada fuente con serifas y cada fuente sin serifas tiene un grosor normal y uno
en negrita, cada uno con una variante en cursiva. Cada fuente monoespaciada
tiene un grosor normal y uno en negrita, sin variante en cursiva. PT Mono solo
tiene el grosor normal.

En la salida HTML, el conjunto de fuentes `contemporary` muestra el código con
las ligaduras de Fira Code.

### Fuentes web {#themes-web-fonts}

El parámetro de tema `web-fonts` selecciona el origen de las fuentes en la
salida HTML. El valor predeterminado es `cdn`.

`cdn`
:  La página carga las fuentes desde Google Fonts, una red de distribución de
   contenidos (CDN). El navegador del lector debe tener acceso a internet.

`bundled`
:  Docbake copia los archivos de fuentes del conjunto seleccionado en
   `assets/fonts/<set>/` dentro del directorio de salida, y la página los carga
   desde allí. Publica el directorio `assets` junto con los archivos HTML.

Si el navegador no puede cargar una fuente, muestra el texto con una fuente del
sistema.

Estos comandos crean un sitio HTML que tiene sus fuentes en el directorio de
salida:

~~~
$ docbake --theme-set fonts=neutral --theme-set web-fonts=bundled build -f site \
    -i handbook/index.md -o out/site
$ ls out/site/assets/fonts
neutral
~~~

### Búsqueda {#themes-search}

El parámetro de tema `search` establece la ubicación del índice de búsqueda en
la salida HTML o desactiva la búsqueda. El valor predeterminado es `on`.

`on`
:  Docbake escribe el índice de búsqueda en `assets/search-index.js` dentro del
   directorio de salida. Cada página muestra un campo de búsqueda. La página
   carga el índice de búsqueda y la biblioteca Fuse.js cuando el campo de
   búsqueda recibe el foco. Publica el directorio `assets` junto con los
   archivos HTML.

`inline`
:  Docbake escribe el índice de búsqueda en cada página HTML. Cada página
   muestra un campo de búsqueda y carga la biblioteca Fuse.js al abrirse.
   Docbake no escribe `assets/search-index.js`. En la salida `site`, cada página
   contiene el índice de búsqueda de todas las páginas.

`off`
:  Docbake no escribe el índice de búsqueda. Las páginas no tienen campo de
   búsqueda.

Un tema personalizado sin el parámetro de tema `search` recibe el índice de
búsqueda.

Este comando crea un sitio HTML sin búsqueda:

~~~
$ docbake --theme-set search=off build -f site -i handbook/index.md -o out/site
~~~

### Profundidad del índice {#themes-toc-depth}

El parámetro de tema `toc-depth` establece el número de niveles de encabezado en
el índice de la salida PDF. Los valores van de `1` a `6`. El valor
predeterminado es `3`.

Este comando crea un archivo PDF con dos niveles de encabezado en el índice:

~~~
$ docbake --theme-set toc-depth=2 build -f pdf -i handbook/index.md -o out/handbook.pdf
~~~

### Notas al pie {#themes-footnotes}

El parámetro de tema `footnotes` establece la ubicación del texto de las notas
al pie en la salida HTML. El valor predeterminado es `endnotes`.

`endnotes`
:  Las notas al pie están en una lista al final de la página. Cada referencia a
   una nota al pie es un enlace a su nota en la lista.

`sidenotes`
:  Las notas al pie están en la lista al final de la página, igual que con
   `endnotes`. Docbake también escribe el texto de la nota al pie después de
   cada referencia. En una pantalla ancha, la página muestra este texto en una
   columna a la derecha del texto principal, junto a la línea que contiene la
   referencia. La nota al margen no tiene número.

Un archivo `page` muestra las notas al margen cuando la ventana del navegador
tiene un ancho de 85em o más (1360 píxeles con el tamaño de fuente
predeterminado). Una página `site` muestra las notas al margen cuando la ventana
tiene un ancho de 100em o más (1600 píxeles). En una ventana más estrecha y en
la impresión, la página solo muestra la lista de notas al pie.

Algunas notas al pie solo están en la lista de notas al pie:

- Una nota al pie que tiene un bloque distinto de un párrafo, por ejemplo una
  lista, un bloque de código o una tabla.
- Una nota al pie cuyas referencias están solo en otras notas al pie.

Una referencia a una nota al pie en una celda de tabla no recibe ninguna nota al
margen.

El parámetro de tema `footnotes` solo modifica los formatos de salida `page` y
`site` y el comando `serve`. Los demás formatos de salida lo ignoran. Un tema
personalizado sin el parámetro de tema `footnotes` utiliza notas finales.

Este comando crea un sitio HTML con notas al margen:

~~~
$ docbake --theme-set footnotes=sidenotes build -f site -i handbook/index.md -o out/site
~~~

### Diagramas de Mermaid {#themes-mermaid}

El parámetro de tema `mermaid` selecciona el programa que renderiza los
diagramas de Mermaid de la salida HTML. El valor predeterminado es `client`.

`client`
:  El navegador del lector renderiza los diagramas con la biblioteca JavaScript
   de Mermaid. La página carga la biblioteca desde una CDN, por lo que el lector
   debe tener acceso a internet. La generación no necesita ninguna herramienta.

`svg`
:  Docbake renderiza los diagramas durante la generación y los inserta en la
   página como SVG integrado. La página no carga la biblioteca de Mermaid y
   muestra los diagramas sin JavaScript. Instala [Mermaid
   CLI](../install.md#install-mermaid) (`mmdc`), versión 10.9.0 o posterior.

Con `svg`, si `mmdc` no está en `PATH` o falla, Docbake utiliza su renderizador
integrado y no muestra ningún mensaje. El renderizador integrado ignora el tema
de diagramas y todas las directivas `%%{init: ...}%%`, por lo que las fuentes y
los colores del diagrama pueden ser diferentes.

Mermaid CLI 11.12.0 utiliza los mismos valores de `id`, por ejemplo `arrowhead`
y `computer`, en el SVG de cada diagrama de secuencia. Si una página tiene
diagramas de secuencia con temas distintos, una punta de flecha puede tener el
color de otro diagrama. Un enlace a un encabezado con el mismo `id`, por ejemplo
«Computer», puede llevar al diagrama.

El parámetro de tema `mermaid` solo modifica los formatos de salida `page` y
`site` y el comando `serve`. Los demás formatos de salida lo ignoran. Un tema
personalizado sin el parámetro de tema `mermaid` recibe el valor `client`.

Este comando crea un sitio HTML con los diagramas de Mermaid como SVG integrado:

~~~
$ docbake --theme-set mermaid=svg build -f site -i handbook/index.md -o out/site
~~~

### Variantes de diagramas {#themes-diagram-variants}

El parámetro de tema `diagram-variants` establece el número de copias de cada
diagrama en la salida HTML. El valor predeterminado es `light`.

`light`
:  Cada diagrama tiene una copia con los colores de una página clara. En el modo
   oscuro, el diagrama está sobre un panel claro.

`both`
:  Cada diagrama tiene una copia clara y una copia oscura. La página muestra la
   copia correspondiente al modo de color. La copia oscura no tiene panel. La
   impresión siempre utiliza la copia clara.

Con `both`, Docbake ejecuta la herramienta de diagramas dos veces por cada
diagrama nuevo, y el archivo HTML contiene las dos copias.

Estos diagramas solo tienen la copia clara, sobre el panel claro en el modo
oscuro:

- Los diagramas de Typst.
- Los diagramas de PlantUML de los tipos Salt, Ditaa y Math (`@startsalt`,
  `@startditaa`, `@startmath`, `@startlatex`) y los diagramas de PlantUML con
  una línea `!theme`.
- Los diagramas de PlantUML cuya primera línea no empieza por `@start` o que
  tienen más de una línea `@start`.
- Los diagramas de D2 que establecen `theme-id`.
- Los diagramas de Mermaid con su propia directiva `%%{init: ...}%%`, con la
  clave `config` en los metadatos iniciales o con metadatos iniciales con
  sangría.
- Los diagramas de Mermaid de los tipos C4 y Sankey.
- Todos los diagramas de Mermaid, si Mermaid CLI (`mmdc`) no está instalado, y
  cada diagrama de Mermaid que crea el renderizador integrado de Docbake.

Con el valor predeterminado `client` del parámetro de tema `mermaid`, el
navegador renderiza una copia de cada diagrama de Mermaid, y `both` no lo
cambia. Para obtener dos copias, establece también `mermaid=svg`.

La copia oscura conserva cada color que establece el código fuente del diagrama.
Asegúrate de que el texto claro se lea con facilidad sobre estos colores.

Si la copia oscura de un diagrama no se puede renderizar, la página muestra la
copia clara en los dos modos de color. La generación muestra una advertencia con
el texto `dark variant`, y el estado de salida es 1.

El parámetro de tema `diagram-variants` solo modifica los formatos de salida
`page` y `site`, el comando `serve` y el comando `check -f html`. Los demás
formatos de salida lo ignoran. Un tema personalizado sin el parámetro de tema
`diagram-variants` recibe el valor `light`.

Este comando crea un sitio HTML con las dos copias de cada diagrama:

~~~
$ docbake --theme-set diagram-variants=both --theme-set mermaid=svg build -f site \
    -i handbook/index.md -o out/site
~~~

### Errores {#themes-parameter-errors}

Docbake se detiene con un mensaje de error cuando una opción `--theme-set` no es
correcta. El mensaje para una clave desconocida enumera los parámetros del tema:

~~~
$ docbake --theme-set color=red check -f html -i handbook/index.md
Error: --theme-set color=red: unknown parameter 'color'; parameters: fonts, web-fonts, search, toc-depth, footnotes, mermaid, diagram-variants
~~~

El mensaje para un valor desconocido enumera los valores del parámetro de tema.
Una opción sin clave o sin valor produce el mensaje `expected KEY=VALUE`. Si un
tema no tiene parámetros, cada opción `--theme-set` produce un error.

Docbake lee las opciones `-t` y `--theme-set` en todos los comandos. Una opción
incorrecta también detiene un comando que no utiliza el tema, por ejemplo `fmt`.

:::tip
Para conservar una selección sin la opción `--theme-set`, exporta el tema con
los valores seleccionados como predeterminados. Consulta la sección [Exportar un
tema con otros valores predeterminados](theme-dev.md#theme-yaml-export) del
capítulo «Temas personalizados».
:::

## Fuentes en cada formato de salida {#theme-fonts}

El conjunto de fuentes es el mismo en todas las salidas, pero cada una obtiene
los archivos de fuentes de una manera diferente:

HTML
:  El parámetro de tema `web-fonts` selecciona el origen de las fuentes.
   Consulta la sección [Fuentes web](#themes-web-fonts).

PDF
:  La salida PDF incrusta las fuentes en el archivo PDF. El lector no necesita
   tener las fuentes instaladas.

DOCX
:  La salida DOCX y `publish gdoc` no incrustan las fuentes. El archivo hace
   referencia a las fuentes por su nombre. Si una fuente no está instalada en el
   ordenador del lector, el procesador de textos muestra el texto con otra
   fuente.

Para la salida PDF, Docbake proporciona a Typst los archivos de fuentes del tema
mediante la opción `--font-path`. Para el tema integrado, los escribe en un
directorio temporal durante la generación.

Typst también busca las fuentes instaladas en el ordenador. Una fuente instalada
de la misma familia puede reemplazar los archivos del tema o complementarlos.
Por ejemplo, una fuente PT Mono Bold instalada permite mostrar el texto del
código en negrita con el conjunto de fuentes `academic`, que no tiene un archivo
de fuente monoespaciada en negrita. Una fuente Fira Code instalada puede
reemplazar los archivos Fira Code del conjunto de fuentes `contemporary`. Para
ver las fuentes de un archivo PDF, utiliza una herramienta para PDF, por ejemplo
`pdffonts out/handbook.pdf`.

PlantUML y Mermaid CLI miden el texto de un diagrama con las fuentes instaladas.
Consulta la sección [Fuentes para diagramas](../install.md#diagram-fonts) del
capítulo «Instalación».

### Compilar un archivo Typst con las fuentes del tema {#themes-fonts-typst}

El formato de salida `typst` no escribe los archivos de fuentes del tema. Para
compilar el archivo `.typ` con estas fuentes, indica a Typst el directorio de
fuentes. Para el tema integrado, exporta primero el tema:

~~~
$ docbake init-theme my-theme
Theme 'default' exported to my-theme
$ docbake build -f typst -i handbook/index.md -o out/typst
$ typst compile --font-path my-theme/fonts out/typst/index.typ
~~~

## Logotipo {#themes-logo}

El tema integrado no tiene logotipo. Para añadir un logotipo a un documento,
establece el parámetro de documento `logo`. Consulta la sección
[Logotipo](../document.md#document-logo) del capítulo «Estructura del
documento». Para dar a un tema su propio logotipo, consulta la sección [Logotipo
del tema](theme-dev.md#logo) del capítulo «Temas personalizados».

## Temas relacionados {#themes-related}

- [Temas personalizados](theme-dev.md) -- tus propias plantillas, estilos y
  parámetros de tema.
- [Formatos de salida](formats.md) -- los archivos que escribe cada formato de
  salida.
- [Línea de comandos](cli.md) -- las opciones globales y el comando `build`.
- [Instalación](../install.md#diagram-fonts) -- las fuentes para diagramas.
