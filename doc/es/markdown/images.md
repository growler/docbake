---
lang: es-ES
source: ../../en/markdown/images.md 27c0fbb38a9226ca8f0d3648cde3acfa12d6afe0
---
# Imágenes {#images}

Una imagen es un archivo que Docbake incorpora al documento. El archivo es una
imagen de mapa de bits (PNG o JPEG) o una imagen vectorial en formato Scalable
Vector Graphics (SVG). Este capítulo muestra cómo añadir una imagen, establecer
su tamaño y ponerle un pie.

Para crear una imagen a partir de código fuente de texto, consulta el capítulo
[Diagramas](diagrams.md).

En este capítulo:

- [Sintaxis de las imágenes](#images-syntax) y [Formatos de
  archivo](#images-formats)
- [Rutas a los archivos de imagen](#images-paths)
- [Imágenes de bloque e imágenes en línea](#images-inline)
- [Atributos de imagen](#image-attributes): anchura, altura y unidades
- [Pies de imagen](#image-captions) y enlaces a una imagen
- [Tamaño predeterminado](#images-default-size) y [Tamaño de las imágenes en
  DOCX](#images-docx-size)

## Sintaxis de las imágenes {#images-syntax}

Una imagen tiene una descripción entre corchetes y una ruta entre paréntesis. El
atributo title entre comillas y los atributos entre llaves son opcionales. La
salida DOCX no muestra el texto de los archivos SVG. Consulta la sección
[Formatos de archivo](#images-formats).

~~~markdown
![Descripción](path/to/image.png "Título"){#id .class width=50%}
~~~

Descripción
:   El texto que sustituye a la imagen cuando esta no está disponible. La salida
    HTML escribe la descripción en el atributo `alt`.

Ruta
:   La ubicación del archivo de imagen. Consulta la sección [Rutas a los
    archivos de imagen](#images-paths).

Atributo title
:   La salida HTML escribe el atributo title en el atributo `title` y el
    navegador lo muestra como información emergente. Las salidas PDF y DOCX no
    lo usan.

Atributos
:   Un identificador (ID), clases y el tamaño. Consulta la sección [Atributos de
    imagen](#image-attributes).

Este ejemplo muestra un archivo PNG al 30 % de la anchura del texto:

~~~markdown
![Una persona en las montañas](../../assets/illustration-small.png){width="30%"}
~~~

:::related
# Resultado

![Una persona en las montañas](../../assets/illustration-small.png){width="30%"}
:::

### Formatos de archivo {#images-formats}

Las salidas HTML, PDF y DOCX muestran archivos PNG, JPEG y SVG:

~~~markdown
![Un gato](../../assets/cat.svg){#cat width="20%"}
~~~

:::related
# Resultado

![Un gato](../../assets/cat.svg){#cat width="20%"}
:::

HTML
:   La página muestra el archivo SVG. Una imagen con fondo transparente deja ver
    el fondo de la página. En modo oscuro, el gato negro de este ejemplo aparece
    sobre una página oscura.

DOCX
:   Docbake convierte el archivo SVG en una imagen PNG. La imagen PNG tiene un
    píxel por cada unidad SVG. La imagen PNG no muestra el texto del archivo
    SVG. Si la conversión falla, la descripción (aquí «Un gato») aparece en
    lugar de la imagen y la compilación emite una advertencia.

Para un archivo SVG con texto en un documento que compiles como DOCX, usa un
archivo PNG o JPEG. Para proporcionar a cada formato de salida su propio
archivo, consulta la sección [Bloques para determinados formatos de
salida](conditional.md#if-format).

## Rutas a los archivos de imagen {#images-paths}

Docbake acepta dos tipos de ruta:

- Una ruta relativa parte del directorio del archivo Markdown que contiene la
  imagen.
- Una ruta que comienza por `/` parte del directorio base.

El archivo de imagen debe estar en el directorio base o en uno de sus
subdirectorios. Si el archivo no existe o no está dentro del directorio base, la
compilación se detiene con un error. Consulta la sección [Directorio
base](../document.md#base-dir) del capítulo «Estructura del documento».

Los ejemplos de este capítulo usan los archivos de esta guía. Este capítulo es
el archivo `markdown/images.md` en el directorio del idioma, y las imágenes
están en el directorio `assets`. El directorio base contiene el directorio del
idioma y `assets`, por lo que estas dos líneas proporcionan la misma imagen:

~~~markdown
![Un gato](../../assets/cat.svg)
![Un gato](/assets/cat.svg)
~~~

Una ruta relativa no cambia cuando otro archivo raíz incluye el capítulo.

Si una ruta contiene espacios, ponla entre corchetes angulares:

~~~markdown
![Pantalla](<../../assets/main screen.png>)
~~~

## Imágenes de bloque e imágenes en línea {#images-inline}

La posición de la imagen en el párrafo determina cómo la muestra Docbake:

- Una imagen que es el único contenido de un párrafo es una imagen de bloque.
  Docbake la muestra como un bloque independiente.
- Una imagen en un párrafo con texto es una imagen en línea. Tiene la altura de
  la línea de texto.

~~~markdown
![Una persona en las montañas](../../assets/illustration-small.png){width="25%"}

La compilación ha terminado ![Correcto](../../assets/ok.png) y el texto continúa.
~~~

:::related
# Resultado

![Una persona en las montañas](../../assets/illustration-small.png){width="25%"}

La compilación ha terminado ![Correcto](../../assets/ok.png) y el texto
continúa.
:::

HTML
:   Docbake añade la clase `inline-image` a las imágenes en línea. No escribas
    esta clase. El tema integrado les asigna una altura de `0.85em`.

PDF
:   Una imagen en línea tiene una altura de `1em`.

DOCX
:   Una imagen en línea tiene la altura del tamaño de fuente del estilo
    `Normal`.

No establezcas `width` ni `height` en una imagen en línea. En la salida HTML, el
tema conserva la altura de la línea de texto, por lo que un valor de `width`
cambia la relación de aspecto de la imagen.

## Atributos de imagen {#image-attributes}

Escribe los atributos entre llaves inmediatamente después del paréntesis de
cierre:

~~~markdown
![Descripción](path/to/image.png){#id .class width=50%}
~~~

`#id`
:   El ID de la imagen. Úsalo como destino de un enlace. Consulta la sección
    [Pies de imagen](#image-captions).

`.class`
:   Una clase. La salida HTML escribe las clases en el elemento `<img>` sin
    cambios.

`width`, `height`
:   El tamaño de la imagen.

La salida HTML escribe cada uno de los demás atributos en el elemento `<img>`.
Para conocer las reglas de los atributos, consulta la sección [Identificadores y
atributos](links.md#labels).

Puedes escribir un valor con o sin comillas: `width=50%` y `width="50%"` son
equivalentes. El comando `fmt` escribe las comillas.

### Anchura {#images-width}

El atributo `width` establece la anchura de la imagen. La altura cambia con la
anchura, de modo que la imagen conserva su relación de aspecto.

:::tip
Usa `width` en `%` para una imagen que se muestre en todos los formatos de
salida. `%` es la única unidad que las salidas HTML, PDF y DOCX interpretan de
la misma manera.
:::

~~~markdown
![Una persona en las montañas](../../assets/illustration-small.png){width="30%"}
~~~

:::related
# Resultado

![Una persona en las montañas](../../assets/illustration-small.png){width="30%"}
:::

### Altura {#images-height}

El atributo `height` establece la altura de la imagen en las salidas PDF y DOCX.
La anchura cambia con la altura.

~~~markdown
![Una persona en las montañas](../../assets/illustration-small.png){height="3cm"}
~~~

:::related
# Resultado

![Una persona en las
montañas](../../assets/illustration-small.png){height="3cm"}
:::

HTML
:   La página no usa la altura porque el tema integrado establece `height: auto`
    para las imágenes. La imagen del recuadro anterior tiene su propio tamaño.
    Cuando se usan `width` y `height` juntos, solo tiene efecto la anchura.

PDF
:   Cuando se usan `width` y `height` juntos, la imagen llena el área definida
    por ambos valores. Conserva su relación de aspecto y Typst recorta las
    partes que quedan fuera de esa área.

DOCX
:   Cuando se usan `width` y `height` juntos, la imagen recibe ambos valores. Su
    relación de aspecto cambia.

### Unidades {#images-units}

Cada formato de salida interpreta los valores de `width` y `height` a su manera:

HTML
:   El valor pasa al atributo `width` del elemento `<img>`. Un navegador
    interpreta un número como píxeles y un número con `%` como una proporción de
    la anchura del texto. Ignora las letras de otras unidades: `width=5cm` da
    una anchura de 5 píxeles.

PDF
:   Docbake acepta `%`, `cm`, `mm`, `in`, `pt`, `em`, `px` y `auto`. Un valor en
    `px` se expresa en píxeles a 96 DPI: `200px` da `150pt`. Las unidades están
    en minúsculas. Un número sin unidad o un valor con una unidad diferente
    detiene `build -f pdf` con un error que indica el archivo y la línea. `check
    -f pdf` encuentra los mismos errores.

DOCX
:   Docbake acepta `%`, `cm`, `mm`, `in`, `pt`, `em`, `px` y un número sin
    unidad. Un número sin unidad se expresa en píxeles a 96 puntos por pulgada
    (DPI). `em` es el tamaño de fuente del estilo `Normal`. El valor `auto`
    equivale a no indicar el atributo. Un valor incorrecto detiene la
    compilación con un error. La longitud máxima es de 22 pulgadas.

Para obtener la misma anchura física en los tres formatos de salida, escribe una
imagen para la salida HTML y otra para las salidas PDF y DOCX:

~~~markdown
:::{if-format="html"}
![Pantalla](screen.png){width=300px}
:::

:::{if-format="pdf docx"}
![Pantalla](screen.png){width=8cm}
:::
~~~

Consulta la sección [Bloques para determinados formatos de
salida](conditional.md#if-format).

## Pies de imagen {#image-captions}

Para añadir un pie, escribe un párrafo que comience por `Figure:` inmediatamente
antes de la imagen, con una línea en blanco entre ambos. Para conocer las reglas
de los pies y su formato en cada formato de salida, consulta la sección
[Leyendas](links.md#captions).

~~~markdown
Figure: Una persona en las montañas {#illustration-caption}

![Una persona en las montañas](../../assets/illustration-small.png){width="30%"}
~~~

:::related
# Resultado

Figure: Una persona en las montañas {#illustration-caption}

![Una persona en las montañas](../../assets/illustration-small.png){width="30%"}
:::

Una imagen solo obtiene un ID de su pie o de sus atributos. Docbake no crea
ningún ID a partir de la descripción ni del atributo title. Usa el ID como
destino de un enlace:

~~~markdown
Consulta [la ilustración](#illustration-caption) y [el gato](#cat).
~~~

:::related
# Resultado

Consulta [la ilustración](#illustration-caption) y [el gato](#cat).
:::

En la salida DOCX, solo funciona el enlace al ID del pie. El enlace al ID de una
imagen sin pie es texto sin formato. Consulta la sección [Identificadores y
atributos](links.md#labels).

## Tamaño predeterminado {#images-default-size}

Sin `width` ni `height`, una imagen conserva su tamaño natural. El archivo de
este ejemplo tiene 240 x 240 píxeles y una resolución de 96 DPI:

~~~markdown
![Una persona en las montañas](../../assets/illustration-small.png)
~~~

:::related
# Resultado

![Una persona en las montañas](../../assets/illustration-small.png)
:::

HTML
:   La imagen tiene su tamaño en píxeles, aquí 240 píxeles. No es más ancha que
    la columna de texto, porque el tema integrado establece `max-width: 100%`.

PDF
:   La imagen muestra sus píxeles a la resolución indicada por el archivo, aquí
    6,35 cm. Si el archivo no indica ninguna resolución, Typst usa 72 DPI. Si la
    imagen no cabe en el área de texto, Typst la reduce y conserva su relación
    de aspecto.

DOCX
:   La imagen muestra sus píxeles a 96 DPI, aquí 6,35 cm. Si la imagen no cabe,
    Docbake la reduce. Consulta la sección [Tamaño de las imágenes en
    DOCX](#images-docx-size).

Un archivo SVG que no tiene `width` ni `height` en su elemento `<svg>` no tiene
tamaño natural. La salida HTML muestra ese archivo con toda la anchura de la
columna de texto. El archivo `cat.svg` de esta guía es un ejemplo. Establece
`width` para este tipo de imagen.

## Tamaño de las imágenes en DOCX {#images-docx-size}

La salida DOCX calcula el tamaño de cada imagen durante la compilación:

- Con solo `width` o solo `height`, la imagen conserva su relación de aspecto.
- Una imagen en línea sin ninguno de los dos atributos tiene la altura del
  tamaño de fuente del estilo `Normal` (`1em`).
- Si la imagen es más ancha que la anchura disponible o más alta que el área de
  texto de la página, se reduce. La anchura y la altura disminuyen en la misma
  proporción.

Una anchura en `%` es una proporción de la anchura disponible. Una altura en `%`
es una proporción de la altura del texto de la página. La anchura disponible
depende del párrafo que contiene la imagen:

- En un elemento de lista, es la anchura del texto de la página menos la sangría
  del nivel de la lista.
- En una celda de tabla, es la anchura de la celda menos sus márgenes izquierdo
  y derecho.
- En otros párrafos, es la anchura del texto de la página menos la sangría
  izquierda del estilo del párrafo.

Un diagrama en un elemento de lista y una imagen con pie en un elemento de lista
no reciben la sangría de la lista. Para cambiar las sangrías de los estilos,
consulta la sección [Estilos DOCX](../builder/theme-dev.md#docx-styles) del
capítulo «Temas personalizados».

## Archivos de imagen en la salida {#images-output}

La salida HTML copia cada archivo de imagen al directorio `static` del
directorio de salida. Las salidas PDF y DOCX contienen las imágenes en el
archivo de salida. Consulta la sección [Archivos del documento y archivos del
tema](../builder/formats.md#formats-html-files).

Una página de Confluence recibe cada archivo de imagen como archivo adjunto.
Consulta la sección [Confluence](../builder/publish.md#confluence) del capítulo
«Publicación».

## Temas relacionados {#images-related}

- [Diagramas](diagrams.md) -- imágenes a partir de código fuente de PlantUML,
  Mermaid, D2, Typst y Draw.io.
- [Identificadores y atributos](links.md#labels) -- ID, atributos, pies y
  enlaces a una imagen.
- [Bloques para determinados formatos de salida](conditional.md#if-format) --
  una imagen diferente para cada formato de salida.
- [Directorio base](../document.md#base-dir) -- el directorio base y las reglas
  de las rutas.
