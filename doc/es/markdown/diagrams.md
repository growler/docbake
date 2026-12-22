---
lang: es-ES
source: ../../en/markdown/diagrams.md 8f44e8aec9619df9a510136b4d82876ef90541e1
---
# Diagramas {#diagrams}

Un diagrama es texto fuente que Docbake renderiza como imagen durante la
compilación. Puedes guardar el código fuente en el archivo Markdown o en un
archivo independiente, y la imagen siempre está actualizada. Este capítulo
presenta los cinco tipos de diagramas y las reglas que se aplican a todos ellos.

Table: Tipos de diagramas {#diagrams-types}

| Tipo     | Lenguaje del bloque de código | Extensiones de archivo | Herramienta      |
| -------- | ----------------------------- | ---------------------- | ---------------- |
| PlantUML | `plantuml`                    | `.puml`, `.plantuml`   | `plantuml`, Java |
| Mermaid  | `mermaid`                     | `.mmd`, `.mermaid`     | `mmdc`           |
| D2       | `d2`                          | `.d2`                  | `d2`             |
| Typst    | `typst`                       | `.typ`                 | `typst`          |
| Draw.io  | Sin bloque de código          | `.drawio`              | `drawio`         |

Cada formato de salida recibe el diagrama de una forma que puede mostrar:

HTML
:   Docbake inserta cada diagrama en la página como SVG integrado. Mermaid es la
    excepción: de forma predeterminada, lo renderiza el navegador. Consulta la
    sección [Mermaid en HTML, PDF y DOCX](#mermaid-pdf).

PDF
:   Cada diagrama es una imagen vectorial: SVG, o PDF en el caso de Draw.io. El
    código fuente de Typst se inserta directamente en el documento.

DOCX
:   Cada diagrama es una imagen PNG. Google Docs recibe las mismas imágenes.

Confluence
:   Cada diagrama es un archivo SVG adjunto a la página. Consulta la sección
    [Confluence](../builder/publish.md#confluence) del capítulo «Publicación».

Markdown
:   La salida conserva el código fuente del diagrama y no lo renderiza.

## PlantUML {#plantuml-diagrams}

[PlantUML](https://plantuml.com/) renderiza diagramas de secuencia, diagramas de
clases y otros diagramas del lenguaje unificado de modelado (UML). Escribe el
código fuente en un bloque de código con el lenguaje `plantuml`. Docbake envía
el código fuente al comando `plantuml`.

~~~~markdown
Figure: Ejemplo de diagrama PlantUML {#plantuml-example}

~~~plantuml
@startuml
Alice -> Bob: Solicitud de autenticación
Bob --> Alice: Respuesta de autenticación
@enduml
~~~
~~~~

:::related
# Resultado

Figure: Ejemplo de diagrama PlantUML {#plantuml-example}

~~~plantuml
@startuml
Alice -> Bob: Solicitud de autenticación
Bob --> Alice: Respuesta de autenticación
@enduml
~~~
:::

## Mermaid {#mermaid-diagrams}

[Mermaid](https://mermaid.js.org/) renderiza diagramas de flujo, diagramas de
secuencia y otros diagramas. Escribe el código fuente en un bloque de código con
el lenguaje `mermaid`.

~~~~markdown
Figure: Ejemplo de diagrama Mermaid {#mermaid-example}

~~~mermaid
sequenceDiagram
    Alice->>Bob: Solicitud de autenticación
    Bob-->>Alice: Respuesta de autenticación
~~~
~~~~

:::related
# Resultado

Figure: Ejemplo de diagrama Mermaid {#mermaid-example}

~~~mermaid
sequenceDiagram
    Alice->>Bob: Solicitud de autenticación
    Bob-->>Alice: Respuesta de autenticación
~~~
:::

### Mermaid en HTML, PDF y DOCX {#mermaid-pdf}

Cada formato de salida renderiza un diagrama Mermaid de forma distinta y solo
algunos necesitan Mermaid CLI (`mmdc`):

HTML
:   Docbake escribe el código fuente del diagrama en la página. El navegador del
    lector renderiza el diagrama con la biblioteca JavaScript de Mermaid. La
    página carga la biblioteca desde jsDelivr, una red de distribución de
    contenidos (CDN), por lo que el lector debe tener acceso a internet. La
    compilación no necesita ninguna herramienta.

    Con `--theme-set mermaid=svg`, Docbake renderiza el diagrama durante la
    compilación, como para la salida PDF, y lo inserta en la página como SVG
    integrado. En ese caso, la página no carga la biblioteca. Consulta la
    sección [Diagramas de Mermaid](../builder/themes.md#themes-mermaid) del
    capítulo «Temas».

PDF
:   Docbake renderiza el diagrama como SVG durante la compilación. Si `mmdc`
    está en `PATH`, Docbake lo utiliza. Si `mmdc` no está en `PATH` o falla,
    Docbake utiliza su renderizador integrado.

DOCX
:   Docbake renderiza el diagrama como PNG con `mmdc`. No hay un renderizador
    integrado para PNG. Sin `mmdc`, el documento contiene un mensaje de error en
    lugar del diagrama. `check -f docx` falla si `mmdc` no está en `PATH`. Lo
    mismo se aplica a Google Docs.

Confluence
:   Docbake renderiza el diagrama como para la salida PDF.

El renderizador integrado ignora el tema de diagramas y todas las directivas
`%%{init: ...}%%`. Instala `mmdc` para obtener las fuentes y los colores del
tema.

:::warning
En la salida PDF, un diagrama de flujo Mermaid renderizado por `mmdc` no tiene
texto en sus nodos. En ese caso, `build -f pdf` muestra `warning: image contains
foreign object`. Revisa cada diagrama de flujo Mermaid en el PDF. Los diagramas
de secuencia conservan su texto.
:::

## D2 {#d2-diagrams}

[D2](https://d2lang.com/) es un lenguaje declarativo para diagramas. Escribe el
código fuente en un bloque de código con el lenguaje `d2`. Docbake envía el
código fuente al comando `d2`.

~~~~markdown
Figure: Ejemplo de diagrama D2 {#d2-example}

~~~d2 {width=60%}
vars: {
  d2-config: {
    layout-engine: elk
    theme-id: 4
    pad: 10
  }
}
direction: right
Markdown -> Docbake -> PDF
Docbake.shape: hexagon
~~~
~~~~

:::related
# Resultado

Figure: Ejemplo de diagrama D2 {#d2-example}

~~~d2 {width=60%}
vars: {
  d2-config: {
    layout-engine: elk
    theme-id: 4
    pad: 10
  }
}
direction: right
Markdown -> Docbake -> PDF
Docbake.shape: hexagon
~~~
:::

El bloque `vars` contiene la configuración de un diagrama, por ejemplo el motor
de composición, el tema de D2 y el relleno. El comando `d2 themes` muestra los
números de los temas.

Establece `width` para cada diagrama D2. En la salida HTML, un diagrama D2 sin
`width` ocupa todo el ancho de la columna de texto.

## Typst {#typst-diagrams}

[Typst](https://typst.app/) es el sistema de composición que Docbake utiliza
para la salida PDF. Un bloque de código con el lenguaje `typst` contiene marcado
de Typst, y el resultado de ese marcado es el diagrama. Puedes utilizar paquetes
de Typst para crear diagramas, por ejemplo
[CeTZ](https://typst.app/universe/package/cetz/) o
[Fletcher](https://typst.app/universe/package/fletcher/).

~~~~markdown
Figure: Ejemplo de diagrama Typst {#typst-example}

~~~typst
#import "@preview/cetz:0.4.2": canvas, draw

#canvas({
  import draw: *
  circle((0, 0), radius: 1, fill: blue.lighten(80%), name: "in")
  rect((3, -0.7), (6, 0.7), fill: green.lighten(80%), name: "out")
  line("in", "out", mark: (end: ">"))
  content("in", [Origen])
  content("out", [Salida])
})
~~~
~~~~

:::related
# Resultado

Figure: Ejemplo de diagrama Typst {#typst-example}

~~~typst
#import "@preview/cetz:0.4.2": canvas, draw

#canvas({
  import draw: *
  circle((0, 0), radius: 1, fill: blue.lighten(80%), name: "in")
  rect((3, -0.7), (6, 0.7), fill: green.lighten(80%), name: "out")
  line("in", "out", mark: (end: ">"))
  content("in", [Origen])
  content("out", [Salida])
})
~~~
:::

HTML
:   Docbake compila el código fuente a SVG con `typst compile`. Inserta la línea
    `#set page(width: auto, height: auto, margin: 0pt)` antes del código fuente.
    Como resultado, el SVG tiene el tamaño del contenido y no tiene márgenes.

PDF
:   Docbake inserta el código fuente directamente en el código fuente Typst del
    documento, por lo que el diagrama utiliza las fuentes y la configuración de
    texto del documento. Cada diagrama tiene su propio ámbito: los nombres de un
    diagrama no modifican otro diagrama.

DOCX
:   Docbake compila el código fuente a PNG, igual que para la salida HTML.

## Draw.io {#drawio-diagrams}

[Draw.io](https://www.drawio.com/) es un editor gráfico. Sus diagramas son
archivos `.drawio`. Docbake no tiene ningún bloque de código para Draw.io. Para
añadir un diagrama, utiliza la sintaxis de imagen con la ruta del archivo:

~~~markdown
Figure: Ejemplo de diagrama Draw.io {#arch-drawio}

![De Markdown a los formatos de salida](../../assets/pipeline.drawio)
~~~

Resultado:

Figure: Ejemplo de diagrama Draw.io {#arch-drawio}

![De Markdown a los formatos de salida](../../assets/pipeline.drawio)

Si el archivo tiene más de una página, Docbake utiliza la primera. Para
seleccionar otra página, escribe el número de página después de `#`. La
numeración de las páginas comienza en 1:

~~~markdown
![Segunda página](diagram.drawio#2)
~~~

Si el número de página es 0 o mayor que el número de páginas del archivo, el
diagrama no se renderiza y Docbake informa de un error.

El comando `drawio` convierte el archivo durante la compilación: a SVG para la
salida HTML, a PDF para la salida PDF y a PNG para la salida DOCX. Se aplican
las reglas de la sección [Diagramas desde archivos](#diagrams-from-files).

## Diagramas desde archivos {#diagrams-from-files}

Puedes guardar el código fuente de cada tipo de diagrama en un archivo
independiente. Para añadir el diagrama, utiliza la sintaxis de imagen. La
extensión del archivo selecciona el tipo de diagrama. Consulta la tabla [Tipos
de diagramas](#diagrams-types).

~~~markdown
Figure: Diagrama PlantUML desde un archivo {#plantuml-file-example}

![Una compilación PDF](../../assets/pdf-build.puml)
~~~

Resultado:

Figure: Diagrama PlantUML desde un archivo {#plantuml-file-example}

![Una compilación PDF](../../assets/pdf-build.puml)

Las reglas de las rutas son las mismas que para las imágenes. Consulta la
sección [Rutas a los archivos de imagen](images.md#images-paths).

:::warning
Coloca la imagen sola en su párrafo. El párrafo puede estar en el nivel
superior, en un elemento de lista o en un [div
delimitado](../markdown.md#fenced-divs), como un aviso. Un archivo de diagrama
en una línea de texto, en un enlace o en una celda de una tabla es un error:
`check` y `build` se detienen con el mensaje `must be the only content of its
paragraph`.
:::

## Código fuente de un diagrama como código {#show-diagram-code}

Para mostrar el código fuente de un diagrama en lugar de la imagen, añade la
clase `.as-code` al bloque de código. Esto es necesario en un texto que enseña
un lenguaje de diagramas.

~~~~markdown
~~~mermaid {.as-code}
graph LR
  A --> B
~~~
~~~~

:::related
# Resultado

~~~mermaid {.as-code}
graph LR
  A --> B
~~~
:::

Docbake muestra el bloque como un bloque de código. La clase funciona para
`plantuml`, `mermaid`, `d2` y `typst`. La salida HTML muestra el código fuente
como texto sin formato, sin resaltado de sintaxis. La salida PDF solo resalta el
código fuente de `typst`.

## Leyendas y tamaño {#diagrams-size}

Un diagrama admite una leyenda `Figure:` y los atributos `width` y `height`.
Para las leyendas, consulta la sección [Leyendas](links.md#captions).

Atributos de un bloque de código
:   Escríbelos entre llaves después del lenguaje: `~~~d2 {#net width=50%}`.

Atributos de un archivo de diagrama
:   Escríbelos después del paréntesis de cierre: `![Net](net.d2){width=50%}`.

El atributo `width` establece el ancho del diagrama. Utiliza `width` en `%`,
como para una imagen. En la salida HTML, las unidades de un diagrama son
distintas de las de una imagen:

HTML
:   La página interpreta el valor como una longitud de hojas de estilo en
    cascada (CSS), por ejemplo `50%`, `300px` o `8cm`. Un número sin unidad no
    tiene efecto. `height` solo establece la altura de la caja que rodea el
    diagrama, y el diagrama conserva su tamaño.

PDF
:   Typst acepta `%`, `cm`, `mm`, `in`, `pt` y `em`. Para `px` o un número sin
    unidad, `build -f pdf` se detiene con un error de Typst.

DOCX
:   Docbake acepta las unidades de las imágenes. Consulta la sección
    [Unidades](images.md#images-units) del capítulo «Imágenes».

Un diagrama sin `width` ni `height` tiene el tamaño que le asigna la herramienta
de diagramas:

HTML
:   El diagrama no es más ancho que la columna de texto. Si el diagrama tiene
    otro atributo, por ejemplo un ID, el SVG ocupa todo el ancho de la columna
    de texto.

PDF
:   El diagrama no es más ancho que el área de texto.

DOCX
:   El tamaño se obtiene de los píxeles de la imagen PNG: a 144 puntos por
    pulgada (DPI) para Typst, a 192 DPI para D2 y a 96 DPI para los demás tipos.
    Se aplican las reglas de la sección [Tamaño de las imágenes en
    DOCX](images.md#images-docx-size).

## Temas de diagramas {#diagrams-themes}

Un tema puede añadir líneas al código fuente de cada diagrama PlantUML, Mermaid
y D2. El tema integrado utiliza esta posibilidad para asignar a los diagramas
PlantUML y Mermaid una fuente del tema. Si un diagrama Mermaid contiene su
propia directiva `%%{init: ...}%%`, o la clave `config` en sus metadatos
iniciales YAML, Docbake no añade las líneas del tema a ese diagrama.

En la salida HTML, `--theme-set diagram-variants=both` proporciona a cada
diagrama una segunda copia con colores oscuros para el modo oscuro. Consulta la
sección [Variantes de diagramas](../builder/themes.md#themes-diagram-variants)
del capítulo «Temas».

Consulta la sección [Temas de diagramas](../builder/theme-dev.md#diagram-themes)
del capítulo «Temas personalizados» y la sección [Fuentes para
diagramas](../install.md#diagram-fonts) del capítulo «Instalación».

## Caché de artefactos {#diagrams-cache}

Docbake guarda cada diagrama renderizado en la caché de artefactos. Si el código
fuente de un diagrama no cambia, la siguiente compilación lee la imagen de la
caché y no inicia la herramienta de diagramas. Consulta la sección [Caché de
artefactos](../builder/cli.md#cache) del capítulo «Línea de comandos».

## Herramientas necesarias {#diagrams-tools}

Cada tipo de diagrama necesita que su comando esté en `PATH` durante la
compilación. La tabla [Tipos de diagramas](#diagrams-types) indica los comandos.
Para Mermaid, la herramienta necesaria depende del formato de salida. Consulta
la sección [Mermaid en HTML, PDF y DOCX](#mermaid-pdf). Para instalar las
herramientas, consulta la sección [Herramientas
externas](../install.md#external-tools) del capítulo «Instalación».

Si una herramienta de diagramas no está disponible o falla, `build` muestra una
advertencia por cada diagrama fallido y escribe la salida con un texto en el
lugar del diagrama. El estado de salida es entonces 1. Ejecuta `check` antes de
cada compilación. Detecta estos errores para cada perfil, con una excepción:
solo `check -f docx` detecta la ausencia de `mmdc`. Consulta las secciones
[Generar un documento](../builder/cli.md#build) y [Validar un documento
(`check`)](../builder/cli.md#check) del capítulo «Línea de comandos».

## Temas relacionados {#diagrams-related}

- [Imágenes](images.md) -- rutas, leyendas y unidades de `width` y `height`.
- [Atributos de los bloques de código](code.md#code-block-attributes) --
  atributos de un bloque de código.
- [Herramientas externas](../install.md#external-tools) -- las herramientas y
  fuentes para diagramas.
- [Temas de diagramas](../builder/theme-dev.md#diagram-themes) -- archivos de
  tema para PlantUML, Mermaid y D2.
- [Caché de artefactos](../builder/cli.md#cache) -- la caché de artefactos y el
  comando `check`.
