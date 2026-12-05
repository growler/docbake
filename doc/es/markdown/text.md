---
lang: es-ES
source: ../../en/markdown/text.md 39a9d168a602acec2803ae1a893e151ca9daf568
---
# Texto {#text}

El texto de un documento contiene párrafos, marcado en línea y encabezados. Este
capítulo explica su sintaxis y las reglas de los identificadores de encabezado,
que se utilizan en cada enlace a una sección. También trata los escapes con
barra invertida, las citas en bloque, las separaciones temáticas, los fragmentos
entre corchetes y el HTML en línea.

## Párrafos y saltos de línea {#text-paragraphs}

Una línea vacía separa dos párrafos. Docbake interpreta un salto de línea en un
párrafo como un espacio, por lo que puedes ajustar las líneas del código fuente
en cualquier columna. El comando `fmt` ajusta los párrafos a 80 columnas.
Consulta la sección [Formatear los archivos fuente
(`fmt`)](../builder/cli.md#fmt) del capítulo «Línea de comandos».

~~~markdown
Este es el primer párrafo. Su código fuente
tiene dos líneas.

Este es el segundo párrafo.
~~~

:::related
# Resultado

Este es el primer párrafo. Su código fuente tiene dos líneas.

Este es el segundo párrafo.
:::

Para empezar una línea nueva en un párrafo, introduce un salto de línea forzado.
Pon una barra invertida (`\`) al final de la línea, o bien dos o más espacios.

~~~markdown
Primera línea\
Segunda línea (salto con barra invertida)

Primera línea··
Segunda línea (salto con dos espacios)
~~~

En este listado, cada carácter `·` representa un espacio.

:::related
# Resultado

Primera línea\
Segunda línea (salto con barra invertida)

Primera línea  
Segunda línea (salto con dos espacios)
:::

:::tip
Usa la barra invertida. Es visible en el código fuente. Algunos editores
eliminan los espacios al final de una línea al guardar el archivo.
:::

## Marcado en línea {#text-inline-markup}

El marcado en línea cambia el estilo de las palabras de un párrafo.

Table: Sintaxis del marcado en línea {#inline-markup}

| Sintaxis            | Resultado               |
| ------------------- | ----------------------- |
| `*italic*`          | *cursiva*               |
| `_italic_`          | _cursiva_               |
| `**bold**`          | **negrita**             |
| `__bold__`          | __negrita__             |
| `***bold italic***` | ***negrita y cursiva*** |
| `~~strikethrough~~` | ~~tachado~~             |
| `` `code` ``        | `code`                  |

- Puedes poner un marcado dentro de otro: `**bold with *italic* words**`.
- Un guion bajo dentro de una palabra es un carácter normal. Por ejemplo, el
  nombre snake_case_name no necesita marcas especiales.
- Un asterisco dentro de una palabra inicia un marcado. Consulta la sección
  [Escapes con barra invertida](#text-escapes).
- Para el código dentro de una frase, consulta la sección [Fragmentos de
  código](code.md#code-spans).

### Caracteres tipográficos en la salida PDF

En la salida PDF, Typst sustituye estas secuencias de caracteres:

- Dos guiones (`--`) se convierten en un guion medio.
- Tres guiones (`---`) se convierten en una raya.
- Tres puntos (`...`) se convierten en puntos suspensivos.
- Las comillas rectas (`"` y `'`) se convierten en comillas tipográficas.

Los demás formatos de salida muestran estos caracteres tal como los escribes.

## Encabezados {#headings}

Un encabezado comienza con entre uno y seis caracteres `#` y un espacio. El
número de caracteres `#` determina el nivel del encabezado.

~~~markdown
# Capítulo

## Sección

### Subsección
~~~

- Pon una línea vacía antes y después de un encabezado.
- Una línea con más de seis caracteres `#` es un párrafo normal.
- No escribas números de sección en el texto del encabezado. La salida PDF añade
  un número a cada encabezado.
- Un bloque de inclusión puede desplazar los encabezados de un archivo incluido
  a un nivel inferior. Consulta la sección [Inclusión de
  archivos](../document.md#include).

Docbake también interpreta los encabezados de CommonMark que tienen una línea de
caracteres `=` o `-` debajo del texto. El comando `fmt` cambia estos encabezados
a la forma con `#`.

### Identificadores de encabezado {#text-heading-ids}

Cada encabezado tiene un identificador (ID). Un enlace a la sección utiliza este
ID. Consulta la sección [Enlaces en el documento](links.md#document-links).

Para establecer el ID, escríbelo entre llaves al final del encabezado:

~~~markdown
## Encabezado {#header-id}
~~~

En la salida HTML, el resultado es este elemento:

~~~html
<h2 id="header-id">Heading</h2>
~~~

Un ID explícito no cambia cuando modificas el texto del encabezado, por lo que
los enlaces a la sección siguen funcionando. Un ID explícito debe ser único en
todo el documento. Si dos elementos tienen el mismo ID explícito, la compilación
se detiene con un error.

Las llaves también pueden contener clases y otros atributos, por ejemplo `##
Heading {#header-id .wide data-level="2"}`. La salida HTML los escribe en el
elemento del encabezado. Consulta la sección [Identificadores y
atributos](links.md#labels).

Si un encabezado no tiene un ID explícito, Docbake genera un ID automático a
partir del texto del encabezado. Un encabezado puede contener marcado en línea.
El ID se obtiene del texto sin el marcado.

- Docbake elimina los dígitos, guiones y guiones bajos del principio del texto y
  convierte todas las letras a minúsculas.
- Cada secuencia de espacios, guiones y guiones bajos se convierte en un guion.
- Se eliminan todos los demás signos de puntuación y símbolos, por ejemplo `.`,
  `&`, `«` y `—`. Se conservan las letras, los dígitos y las marcas combinantes,
  incluidos los caracteres que no son ASCII.
- Un resultado vacío se convierte en `heading`. Si el documento ya tiene el ID,
  Docbake añade `-1`, `-2` y así sucesivamente, en el orden de los archivos
  incluidos.

Table: Ejemplos de identificadores de encabezado automáticos {#text-heading-id-examples}

| Encabezado                 | Identificador         |
| -------------------------- | --------------------- |
| `# 1. Introduction`        | `introduction`        |
| `## Hello_World: Foo.Bar`  | `hello-world-foobar`  |
| `## C++ & C#`              | `c-c`                 |
| `## Параметры документа`   | `параметры-документа` |
| `## Price «special» offer` | `price-special-offer` |
| `## ???`                   | `heading`             |
| `## Repeat` (primero)      | `repeat`              |
| `## Repeat` (segundo)      | `repeat-1`            |

### Encabezados y tabla de contenidos {#text-toc}

La tabla de contenidos contiene los encabezados del documento, incluidos los de
todos los archivos incluidos. Para quitar un encabezado de la tabla de
contenidos, asígnale la clase `.unlisted` o la clase `.unnumbered`. Ambas clases
tienen el mismo efecto.

~~~markdown
## Historial de cambios {.unlisted}
~~~

El encabezado permanece en el texto y los enlaces a él funcionan.

HTML
:  La tabla de contenidos incluye todos los niveles de encabezado. No incluye
   los encabezados que tengan una de las dos clases.

PDF
:  La tabla de contenidos incluye tres niveles de encabezado. Las clases no
   tienen efecto: el encabezado permanece en la tabla de contenidos y tiene un
   número.

DOCX
:  La tabla de contenidos incluye tres niveles de encabezado. Las clases no
   tienen efecto.

## Escapes con barra invertida {#text-escapes}

Una barra invertida delante de un signo de puntuación del conjunto de caracteres
ASCII elimina la función de marcado del carácter. Los escapes con barra
invertida solo funcionan en la salida HTML. La salida PDF, la salida DOCX y una
página de Confluence muestran la barra invertida.

~~~markdown
\*sin cursiva\*\
\# no es un encabezado\
\[no es un enlace\]
~~~

:::related
# Resultado

\*sin cursiva\*\
\# no es un encabezado\
\[no es un enlace\]
:::

Estos métodos muestran un carácter literal en todos los formatos de salida:

- Pon el texto en un fragmento de código: `` `2*3*4` ``.
- Pon un espacio a cada lado del carácter: `2 * 3 * 4`. Los caracteres de
  marcado entre dos espacios no tienen función de marcado.

Las referencias a caracteres HTML, por ejemplo `&copy;`, tienen la misma
limitación que los escapes con barra invertida. Una barra invertida delante de
una letra o un dígito es una barra invertida normal. Los escapes no tienen
efecto en los fragmentos y bloques de código, donde la salida muestra todos los
caracteres tal como están.

## Citas en bloque {#block-quotes}

Una cita en bloque es una secuencia de líneas que comienzan con el carácter `>`.
Una cita en bloque puede contener cualquier elemento de bloque, incluida otra
cita en bloque.

~~~markdown
> Esto es una cita.
>
> > Una cita anidada.
>
> La cita continúa.
~~~

:::related
# Resultado

> Esto es una cita.
>
> > Una cita anidada.
>
> La cita continúa.
:::

Una cita en bloque puede contener listas, bloques de código y otros elementos de
marcado:

~~~markdown
> Un ejemplo con código:
>
> ```
> code in a quote
> ```
>
> - elemento de lista
~~~

:::related
# Resultado

> Un ejemplo con código:
>
> ```
> code in a quote
> ```
>
> - elemento de lista
:::

DOCX
:  Una cita en bloque anidada tiene la misma sangría que la cita en bloque que
   la contiene.

## Separaciones temáticas {#text-thematic-breaks}

Una línea de tres o más caracteres `-`, `*` o `_` crea una separación temática.
La salida muestra una línea horizontal entre dos partes del texto.

~~~markdown
Texto antes de la separación.

---

Texto después de la separación.
~~~

:::related
# Resultado

Texto antes de la separación.

---

Texto después de la separación.
:::

Pon una línea vacía antes de una línea de caracteres `-`. Sin la línea vacía,
Docbake interpreta la línea de texto anterior como un encabezado. El comando
`fmt` escribe cada separación temática como `---`.

## Fragmentos entre corchetes {#text-spans}

Un fragmento entre corchetes asigna un ID, clases u otros atributos a una parte
de un párrafo. Escribe el texto entre corchetes y los atributos entre llaves
justo después. Usa un fragmento con un ID como destino de un enlace dentro de un
párrafo.

~~~markdown
El [tamaño máximo del archivo]{#text-span-example} es de 10 MB.

Consulta el [límite de tamaño](#text-span-example).
~~~

:::related
# Resultado

El [tamaño máximo del archivo]{#text-span-example} es de 10 MB.

Consulta el [límite de tamaño](#text-span-example).
:::

HTML
:  El fragmento se convierte en un elemento `<span>` con el ID, las clases y los
   demás atributos. Un fragmento con una clase, por ejemplo
   `[text]{.highlight}`, obtiene su estilo de la hoja de estilo (`style.css`) de
   un [tema personalizado](../builder/theme-dev.md#custom-themes-css).

PDF
:  El ID es un destino de enlace. Las clases y los demás atributos no tienen
   efecto.

DOCX
:  El fragmento es texto normal y un enlace a su ID es texto sin formato.
   Consulta la sección [Enlaces en la salida DOCX](links.md#links-docx).

Confluence
:  La página recibe un ancla con el ID en la posición del fragmento.

## HTML en línea {#inline-html}

Docbake elimina las etiquetas HTML que escribes en un archivo fuente. Usa la
sintaxis Markdown y las extensiones de Docbake para todo el marcado.

~~~markdown
Texto con una etiqueta <abbr title="Hypertext Markup Language">HTML</abbr>.

<div style="color: red">
Un bloque HTML.
</div>
~~~

:::related
# Resultado

Texto con una etiqueta <abbr title="Hypertext Markup Language">HTML</abbr>.

<div style="color: red">
Un bloque HTML.
</div>
:::

El resultado muestra el texto entre las etiquetas en línea, sin las etiquetas.
El bloque HTML no aparece en el resultado. Un bloque HTML comienza con una
etiqueta de bloque, por ejemplo `<div>`, al principio de una línea. Termina en
la siguiente línea vacía.

:::warning
No pongas texto del documento en un bloque HTML. Docbake elimina el bloque y su
texto de la salida.
:::

HTML
:  El comentario `<!-- raw HTML omitted -->` sustituye a cada etiqueta en línea
   y a cada bloque HTML. El texto entre las etiquetas en línea se conserva.

PDF
:  Docbake elimina las etiquetas en línea y los bloques HTML. El texto entre las
   etiquetas en línea se conserva.

DOCX
:  Igual que la salida PDF.

Confluence
:  Docbake elimina las etiquetas en línea. Envía los bloques HTML a Confluence
   sin cambios.

Markdown
:  La salida contiene el HTML sin cambios.

La etiqueta `<br>` en una celda de tabla es la única excepción. Crea un salto de
línea en la celda. Consulta la sección [Saltos de línea forzados en
celdas](tables.md#tables-line-breaks).

Un comentario HTML (`<!-- text -->`) también es HTML, por lo que el texto de un
comentario no se muestra en el documento.

## Temas relacionados {#text-related}

- [Bloques de código](code.md) -- fragmentos de código y bloques de código
  fuente.
- [Enlaces y notas al pie](links.md) -- enlaces a encabezados y a otros
  elementos.
- [Listas](lists.md) -- listas con viñetas, listas ordenadas y listas de
  definición.
- [Estructura del documento](../document.md#include) -- niveles de encabezado de
  los archivos incluidos.
