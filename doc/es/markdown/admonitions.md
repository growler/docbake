---
lang: es-ES
source: ../../en/markdown/admonitions.md 69aba8a07e1930fe47fb9e8e7adafaf347d3ad20
---
# Avisos {#admonitions}

Un aviso es un recuadro que destaca una información del cuerpo del texto, por
ejemplo, una nota o una advertencia. Usa un aviso cuando el lector no deba pasar
por alto la información. Este capítulo presenta los seis tipos de aviso, cada
uno con su propio color y título predeterminado, y las reglas para los títulos,
el contenido y los enlaces.

## Forma básica {#admonitions-basic}

Un aviso es un [div delimitado](../markdown.md#fenced-divs) cuya clase es el
nombre del tipo. Comienza el bloque con una línea que contenga `:::` y el nombre
del tipo. Termina el bloque con una línea que contenga solo `:::`.

~~~markdown
:::note
El comando `check` no escribe archivos de salida.
:::
~~~

Resultado:

:::note
El comando `check` no escribe archivos de salida.
:::

Este aviso no tiene un título propio, por lo que la salida muestra el título
predeterminado del tipo, «Nota».

Escribe el nombre del tipo en minúsculas. Un div delimitado con la clase `NOTE`
es un div delimitado normal. Deja una línea vacía antes y después de cada aviso.

## Tipos de aviso {#admonitions-types}

El tipo determina el color y el título predeterminado del aviso. Selecciona el
tipo según el propósito del texto.

~~~markdown
:::note
`note` -- información adicional sobre el tema.
:::

:::tip
`tip` -- una recomendación.
:::

:::warning
`warning` -- una condición que puede causar un error o una pérdida de datos.
:::

:::caution
`caution` -- una operación que puede tener resultados no deseados.
:::

:::important
`important` -- información que el lector debe conocer antes del siguiente paso.
:::

:::related
`related` -- material relacionado con un estilo neutro.
:::
~~~

Resultado:

:::note
`note` -- información adicional sobre el tema.
:::

:::tip
`tip` -- una recomendación.
:::

:::warning
`warning` -- una condición que puede causar un error o una pérdida de datos.
:::

:::caution
`caution` -- una operación que puede tener resultados no deseados.
:::

:::important
`important` -- información que el lector debe conocer antes del siguiente paso.
:::

:::related
`related` -- material relacionado con un estilo neutro.
:::

En inglés, los títulos predeterminados son «Note», «Tip», «Warning», «Caution»,
«Important» y «Related». El parámetro de documento `lang` selecciona el idioma
de los títulos predeterminados. Consulta la sección
[Idioma](../document.md#document-lang).

Esta guía utiliza el tipo `related` con el título «Resultado» para el resultado
de cada ejemplo de sintaxis.

## Títulos de los avisos {#admonitions-title}

Si el primer bloque del aviso es un encabezado, el texto del encabezado se
convierte en el título del aviso. Este sustituye al título predeterminado. El
nivel del encabezado no tiene efecto y el título no aparece en el índice.

~~~markdown
:::tip
## Consejo del día

Comprueba los enlaces antes de publicar un documento.
:::
~~~

Resultado:

:::tip
## Consejo del día

Comprueba los enlaces antes de publicar un documento.
:::

Escribe el título como texto sin formato. En la salida HTML, el título se
muestra sin énfasis.

## Bloques en un aviso {#admonitions-content}

Un aviso puede contener párrafos, listas, bloques de código, tablas y otros divs
delimitados.

~~~~markdown
:::note
## Ejemplo con contenido variado

Texto con **negrita**, *cursiva* y `code`.

- Primer elemento
- Segundo elemento

~~~python
def hello():
    print("Hello!")
~~~

| Columna A | Columna B |
| --------- | --------- |
| Uno       | Dos       |
:::
~~~~

Resultado:

:::note
## Ejemplo con contenido variado

Texto con **negrita**, *cursiva* y `code`.

- Primer elemento
- Segundo elemento

~~~python
def hello():
    print("Hello!")
~~~

| Columna A | Columna B |
| --------- | --------- |
| Uno       | Dos       |
:::

DOCX
:   Solo el título y los párrafos tienen el borde y el relleno del aviso. Las
    listas, los bloques de código y las tablas conservan sus estilos habituales.

## Enlaces a un aviso {#admonitions-id}

Para crear un enlace a un aviso, asígnale un identificador (ID). Usa la forma
con atributos de un div delimitado: escribe el nombre del tipo precedido por un
punto y el ID precedido por el carácter `#`, entre llaves.

~~~markdown
:::{.warning #compatibility-warning}
## Compatibilidad

Esta función está disponible en la versión 2.0 y posteriores.
:::

Para obtener más información, consulta la [advertencia](#compatibility-warning).
~~~

Resultado:

:::{.warning #compatibility-warning}
## Compatibilidad

Esta función está disponible en la versión 2.0 y posteriores.
:::

Para obtener más información, consulta la [advertencia](#compatibility-warning).

Coloca el ID en el div delimitado. Un ID en el encabezado del título no tiene un
destino en la salida y un enlace a ese ID detiene la generación de un PDF.

Puedes añadir más clases y atributos entre las llaves. La salida HTML los
escribe en el elemento `<div>` del aviso. Consulta la sección [Identificadores y
atributos](links.md#labels) del capítulo «Enlaces y notas al pie».

## Avisos condicionales {#admonitions-conditional}

Los atributos condicionales `if-format` e `if-variant` se aplican a un aviso
porque es un div delimitado. El resultado de este ejemplo depende del formato de
salida y de la variante, por lo que aquí no se muestra el resultado.

~~~markdown
:::{.warning if-format="pdf" if-variant="enterprise"}
## Solo PDF y Enterprise

Esta advertencia solo es visible en la salida PDF de la variante empresarial.
:::
~~~

El archivo raíz de esta guía comienza con una advertencia que tiene el atributo
`if-format="confluence"`. Esa advertencia solo se ve en la página de Confluence.
Consulta la sección [Avisos y bloques de inclusión
condicionales](conditional.md#conditional-elements).

## Avisos en cada formato de salida {#admonitions-output}

HTML
:   Un elemento `<div>` con las clases `admonition` y el nombre del tipo. El
    título es un elemento `<p class="admonition-title">`. La hoja de estilo del
    tema determina el color, el icono y el título predeterminado. El tipo
    `related` tiene un borde neutro y ningún icono.

PDF
:   Un recuadro con una barra de color en el lado izquierdo y el título en una
    línea de color sobre el texto.

DOCX
:   Un párrafo para el título y párrafos para el cuerpo con un relleno y un
    borde del color del tipo. Cada tipo tiene dos estilos de párrafo, por
    ejemplo, `AdmonitionNoteHeader` y `AdmonitionNoteBody`. Consulta la sección
    [Estilos DOCX](../builder/theme-dev.md#docx-styles) del capítulo «Temas
    personalizados».

Confluence
:   Una macro de Confluence: Note, Tip, Warning (para `warning`, `caution` e
    `important`) o Info (para `related`). La macro muestra un título solo cuando
    el aviso establece uno.

Markdown
:   Un div delimitado con la misma clase y el mismo contenido.

## Temas relacionados {#admonitions-related}

- [Contenido condicional](conditional.md) -- los atributos `if-format` e
  `if-variant`.
- [Identificadores y atributos](links.md#labels) -- identificadores y atributos.
- [Citas en bloque](text.md#block-quotes) -- citas en bloque, para texto citado
  de otra fuente.
