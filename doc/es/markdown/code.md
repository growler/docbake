---
lang: es-ES
source: ../../en/markdown/code.md 4ad2ccc130a0728040100af3784ddc42b9534ac8
---
# Bloques de código {#code-blocks}

Un bloque de código muestra líneas completas de código fuente, comandos o salida
de terminal. Un fragmento de código muestra un nombre o un valor dentro de una
frase. Este capítulo presenta la sintaxis de ambos elementos y las extensiones
de Docbake para bloques de código: resaltado de sintaxis, identificadores,
números de línea y leyendas.

## Bloques de código delimitados {#code-fenced}

Una línea de tres o más acentos graves (```` ``` ````) o tildes (`~~~`) inicia
un bloque de código. Esta línea es el delimitador de apertura. Una segunda línea
con los mismos caracteres cierra el bloque. La salida muestra el texto entre los
delimitadores tal como está. El marcado y los escapes con barra invertida no
tienen efecto en él.

Para obtener resaltado de sintaxis, escribe el nombre del lenguaje justo después
del delimitador de apertura:

~~~markdown
```rust
fn main() {
    println!("Hello, world!");
}
```
~~~

:::related
# Resultado

```rust
fn main() {
    println!("Hello, world!");
}
```
:::

El delimitador de cierre utiliza el mismo carácter que el de apertura y tiene el
mismo número de caracteres o más. Un bloque de código sin nombre de lenguaje es
texto sin formato.

Si el código contiene una línea de delimitación, utiliza un delimitador más
largo para el bloque o usa el otro carácter de delimitación. En este ejemplo, un
bloque con cuatro acentos graves contiene un bloque con tres:

~~~~~markdown
````markdown
```rust
fn main() {}
```
````
~~~~~

:::related
# Resultado

````markdown
```rust
fn main() {}
```
````
:::

## Fragmentos de código {#code-spans}

Un fragmento de código muestra una pequeña porción de código dentro de una
frase. Escribe el código entre dos acentos graves. Si el código contiene un
acento grave, utiliza dos acentos graves a cada lado y un espacio antes y
después del código.

~~~markdown
Llama a la función `main()`.

El literal `` `backtick` `` en el código.
~~~

:::related
# Resultado

Llama a la función `main()`.

El literal `` `backtick` `` en el código.
:::

El marcado y los escapes con barra invertida no tienen efecto en un fragmento de
código.

## Resaltado de sintaxis {#code-highlighting}

Docbake resalta un bloque de código cuando el delimitador de apertura incluye un
nombre de lenguaje. El nombre del lenguaje es la primera palabra después del
delimitador.

~~~markdown
```yaml
title: User Guide   # the document title
version: 1.0.0
```
~~~

:::related
# Resultado

```yaml
title: User Guide   # the document title
version: 1.0.0
```
:::

HTML
:  Docbake resalta el código con el conjunto de sintaxis predeterminado de la
   biblioteca `syntect`. La hoja de estilo del tema establece los colores.
   Consulta la sección [Resaltado de
   sintaxis](../builder/theme-dev.md#custom-themes-highlighting) del capítulo
   «Temas personalizados».

PDF
:  Typst resalta el código. El conjunto de lenguajes es el que admite Typst.

DOCX
:  El código es texto sin formato con el estilo de párrafo `CodeBlock`. No hay
   resaltado.

Confluence
:  El bloque de código se convierte en una macro de código de Confluence con el
   nombre del lenguaje.

Para la salida HTML, el nombre del lenguaje puede ser un nombre o una extensión
de archivo, en mayúsculas o minúsculas. Estos son ejemplos de nombres que
activan el resaltado: `bash`, `c`, `cpp`, `cs`, `css`, `diff`, `go`, `html`,
`java`, `javascript`, `json`, `makefile`, `markdown`, `python`, `ruby`, `rust`,
`sql`, `xml` y `yaml`.

Si el conjunto de sintaxis no contiene el lenguaje, la salida HTML muestra el
código como texto sin formato. La generación continúa sin errores. Por ejemplo,
los nombres `toml`, `typescript` y `dockerfile` producen texto sin formato en la
salida HTML.

## Cadena de información ampliada {#extended-info-string}

La cadena de información es el texto que sigue al delimitador de apertura. Puede
tener tres partes en este orden:

1. El nombre del lenguaje.
2. Una descripción.
3. [Atributos de los bloques de código](#code-block-attributes) entre llaves.

Docbake genera el identificador (ID) del bloque de código a partir de la
descripción. Utiliza las mismas reglas que para los [identificadores de
encabezados](text.md#text-heading-ids). Después puedes crear un enlace al bloque
de código.

~~~markdown
```rust Basic function
fn basic() {}
```

Consulta el [ejemplo de función básica](#basic-function).
~~~

:::related
# Resultado

```rust Basic function
fn basic() {}
```

Consulta el [ejemplo de función básica](#basic-function).
:::

- La salida no muestra la descripción.
- La primera palabra de la cadena de información es siempre el nombre del
  lenguaje. Para un bloque sin resaltado, escribe `text` antes de la
  descripción.
- Un bloque de código sin descripción y sin ID explícito no tiene ID.
- En la salida DOCX, un enlace al ID de un bloque de código es texto sin
  formato. Añade una [leyenda](#code-block-caption) y enlaza al ID de la
  leyenda. Consulta la sección [Enlaces en la salida DOCX](links.md#links-docx).

## Atributos de los bloques de código {#code-block-attributes}

Un bloque de código admite atributos entre llaves. Escríbelos al final de la
cadena de información, después del nombre del lenguaje y de la descripción. Para
la sintaxis de los atributos, consulta la sección
[Atributos](links.md#links-attributes).

~~~markdown
```python HTTP client {#http-example .important data-version="2"}
import requests
```
~~~

Un ID explícito tiene prioridad sobre la descripción: en ese caso, Docbake no
genera ningún ID a partir de la descripción. La salida HTML escribe el ID, las
clases y los demás atributos en el elemento `<pre>`:

~~~html
<pre style="overflow: auto;" id="http-example" class="important" data-version="2">
  <code class="language-python">...</code>
</pre>
~~~

Dos atributos tienen una función en Docbake: `start` y `.as-code`.

### Números de línea {#code-line-numbers}

El atributo `start` añade números de línea al bloque de código. Su valor es el
número de la primera línea.

~~~~markdown
~~~rust {start=1}
fn main() {
    println!("Hello, world!");
}
~~~
~~~~

:::related
# Resultado

~~~rust {start=1}
fn main() {
    println!("Hello, world!");
}
~~~
:::

Para mostrar una parte de un archivo, establece `start` en el número de su
primera línea, por ejemplo `{start=120}`. Las salidas HTML y PDF muestran los
números de línea.

DOCX
:  El bloque de código no tiene números de línea.

Confluence
:  El bloque de código no tiene números de línea.

### Código fuente de un diagrama como código {#code-as-code}

Docbake convierte en un diagrama un bloque de código con el lenguaje `plantuml`,
`mermaid`, `typst` o `d2`. Para mostrar el código fuente del diagrama como un
bloque de código, añade la clase `.as-code`.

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

Consulta la sección [Código fuente de un diagrama como
código](diagrams.md#show-diagram-code) del capítulo «Diagramas».

## Leyendas de bloques de código {#code-block-caption}

Una leyenda proporciona un título y un ID a un bloque de código. Escribe un
párrafo que comience por `Listing:` justo antes del bloque de código, con una
línea vacía entre ambos.

~~~markdown
Listing: Ejemplo de la función principal {#listing-main}

```rust
fn main() {
    println!("Hello, world!");
}
```

Consulta el [listado](#listing-main).
~~~

:::related
# Resultado

Listing: Ejemplo de la función principal {#listing-main}

```rust
fn main() {
    println!("Hello, world!");
}
```

Consulta el [listado](#listing-main).
:::

Para conocer las reglas de las leyendas y su forma en cada formato de salida,
consulta la sección [Leyendas](links.md#captions).

## Bloques de código con sangría {#code-indented}

Las líneas que comienzan con cuatro o más espacios también forman un bloque de
código. Pon una línea vacía antes de la primera línea con sangría.

~~~markdown
Ejemplo de salida:

····$ echo ok
····ok

El texto continúa.
~~~

En este listado, cada carácter `·` representa un espacio.

:::related
# Resultado

Ejemplo de salida:

    $ echo ok
    ok

El texto continúa.
:::

Un bloque de código con sangría no tiene lenguaje, ID ni atributos, por lo que
no tiene resaltado de sintaxis ni números de línea.

:::tip
Utiliza bloques de código delimitados. Los delimitadores muestran claramente los
límites del código y la cadena de información indica el lenguaje.
:::

## Temas relacionados {#code-related}

- [Diagramas](diagrams.md) -- bloques de código que se convierten en diagramas.
- [Enlaces y notas al pie](links.md) -- enlaces al ID de un bloque de código o
  de una leyenda.
- [Temas personalizados](../builder/theme-dev.md#custom-themes-highlighting) --
  los colores del resaltado de sintaxis en la salida HTML.
- [Texto](text.md) -- marcado en línea y escapes con barra invertida.
