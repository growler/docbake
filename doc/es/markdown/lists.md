---
lang: es-ES
source: ../../en/markdown/lists.md 3989b78028b24b13e07c0ff9f18cec40b62c1b06
---
# Listas {#lists}

Docbake tiene cuatro tipos de listas: listas con viñetas, listas ordenadas,
listas de definición y listas de tareas. Usa una lista para pasos, opciones y
para términos con sus descripciones. Este capítulo presenta la sintaxis de cada
tipo y las reglas para los elementos anidados.

## Listas con viñetas {#bullet-lists}

Un elemento de una lista con viñetas comienza con el carácter `*`, `+` o `-`,
seguido de un espacio. Escribe cada elemento en una línea distinta.

~~~markdown
* Elemento 1
* Elemento 2
* Elemento 3
~~~

:::related
# Resultado

* Elemento 1
* Elemento 2
* Elemento 3
:::

Usa el mismo carácter de marcador para todos los elementos de una lista. Un
carácter de marcador distinto inicia una lista nueva. Deja una línea en blanco
antes y después de cada lista.

## Listas ordenadas {#ordered-lists}

Un elemento de una lista ordenada comienza con un número y el carácter `.` o
`)`, seguidos de un espacio.

~~~markdown
1. Detén el servicio.
2. Instala la actualización.
3. Inicia el servicio.
~~~

:::related
# Resultado

1. Detén el servicio.
2. Instala la actualización.
3. Inicia el servicio.
:::

El número del primer elemento establece el número inicial de la lista. Docbake
numera los elementos siguientes a partir de ese número, por lo que los números
que escribas para ellos no tienen efecto.

~~~markdown
5) La lista comienza en 5.
5) Este elemento recibe el número 6.
5) Este elemento recibe el número 7.
~~~

:::related
# Resultado

5) La lista comienza en 5.
6) Este elemento recibe el número 6.
7) Este elemento recibe el número 7.
:::

Confluence
:   La lista comienza en 1. Una página de Confluence no conserva el número
    inicial.

El comando `fmt` escribe los números en secuencia en el archivo fuente, como
hizo en el código fuente del resultado anterior.

Los caracteres `.` y `)` producen el mismo resultado. Usa el mismo carácter para
todos los elementos de una lista. Un carácter distinto inicia una lista nueva.

## Listas anidadas {#lists-nested}

Para anidar una lista en un elemento, sangra los elementos anidados. Haz que
comiencen en la columna del texto del elemento principal: dos espacios después
de un marcador de viñeta, tres espacios después de `1.`. No es necesaria una
línea en blanco antes de la lista anidada.

~~~markdown
1. Prepara el host.
   * Instala Typst.
   * Instala PlantUML.
2. Genera el documento.
   1. Comprueba los enlaces.
   2. Genera el archivo PDF.
~~~

:::related
# Resultado

1. Prepara el host.
   * Instala Typst.
   * Instala PlantUML.
2. Genera el documento.
   1. Comprueba los enlaces.
   2. Genera el archivo PDF.
:::

Si la sangría es demasiado pequeña, los elementos anidados inician una lista
nueva en el primer nivel.

## Bloques en un elemento de lista {#lists-blocks}

Un elemento de lista puede contener más de un bloque: párrafos, bloques de
código, tablas, avisos y listas anidadas. Usa esta forma para un paso de un
procedimiento que tenga un comando o una observación.

Sangra cada bloque hasta la columna del texto del elemento: tres espacios
después de `1.`, dos espacios después de un marcador de viñeta. Deja una línea
en blanco antes de cada bloque.

~~~~markdown
1. Detén el servicio.

2. Instala la actualización.

   ~~~
   $ sudo apt install gateway
   ~~~

   El instalador vuelve a iniciar la base de datos.

3. Inicia el servicio.
~~~~

:::related
# Resultado

1. Detén el servicio.

2. Instala la actualización.

   ~~~
   $ sudo apt install gateway
   ~~~

   El instalador vuelve a iniciar la base de datos.

3. Inicia el servicio.
:::

Un bloque con una sangría menor termina la lista y el siguiente elemento inicia
una lista nueva.

Un aviso en un paso usa la misma sangría. Este ejemplo no tiene un cuadro de
resultado, porque el comando `fmt` daña esta estructura y todos los archivos de
esta guía pasan por `fmt`.

~~~markdown
2. Instala la actualización.

   :::warning
   No detengas el instalador.
   :::
~~~

:::warning
No uses el comando `fmt` en un archivo que tenga un aviso en un elemento de
lista. Consulta la sección `fmt` del capítulo [Línea de
comandos](../builder/cli.md#fmt).
:::

## Listas compactas y espaciadas {#lists-loose}

Una lista sin líneas en blanco entre sus elementos es una lista compacta. Si una
línea en blanco separa los elementos, la lista es espaciada. Cada elemento de
una lista espaciada es un párrafo y el resultado tiene más espacio entre los
elementos. El ejemplo de la sección [Bloques en un elemento de
lista](#lists-blocks) es una lista espaciada.

## Listas de definición {#definition-lists}

Una lista de definición contiene términos y sus definiciones. Úsala para
glosarios y listas de parámetros.

Escribe el término en una línea aparte. Comienza la línea siguiente con dos
puntos (`:`), seguidos de uno o más espacios y después la definición. Se aplican
estas reglas:

- Los dos puntos deben ser el primer carácter de la línea.
- Debe haber un espacio o un tabulador después de los dos puntos.
- Debe haber una línea en blanco antes de cada término que siga a una
  definición.

### Definiciones compactas {#lists-definitions-compact}

Si ninguna línea en blanco separa el término de la definición, la definición es
compacta. Usa esta forma para definiciones breves.

~~~markdown
`page`
:   Un archivo HTML con todo el contenido.

`site`
:   Una página HTML para cada archivo fuente.
~~~

:::related
# Resultado

`page`
:   Un archivo HTML con todo el contenido.

`site`
:   Una página HTML para cada archivo fuente.
:::

HTML
:   Un elemento `<dl>` con elementos `<dt>` y `<dd>`.

PDF
:   El término está en negrita. La definición tiene sangría y aparece debajo del
    término.

DOCX
:   El término tiene el estilo `DefinitionTerm`. La definición tiene el estilo
    `DefinitionBody`.

Confluence
:   Una tabla con dos columnas. El término está en negrita y aparece en la
    primera columna.

Una definición puede continuar en las líneas siguientes. La sangría de las
líneas de continuación es opcional.

~~~markdown
`pdf`
:   Un archivo PDF. Docbake escribe marcado Typst y el comando externo `typst`
genera el archivo PDF a partir de este marcado.
~~~

:::related
# Resultado

`pdf`
:   Un archivo PDF. Docbake escribe marcado Typst y el comando externo `typst`
    genera el archivo PDF a partir de este marcado.
:::

### Definiciones con más de un bloque {#lists-definitions-blocks}

Si hay una línea en blanco entre el término y la definición, la definición es un
párrafo. Una definición de este tipo puede contener más de un párrafo, así como
bloques de código y tablas. Sangra cada bloque hasta la columna donde comienza
el texto de la definición.

~~~~markdown
`--broken-links`

:   Establece la acción ante un enlace roto: `warn` o `error`.

    El comando `build` usa `error` si no indicas la opción.

    ~~~
    $ docbake build -f pdf -i index.md -o out/ --broken-links warn
    ~~~

    | Valor   | Efecto                                 |
    | ------- | -------------------------------------- |
    | `warn`  | Docbake muestra un mensaje y continúa. |
    | `error` | Docbake se detiene.                    |
~~~~

:::related
# Resultado

`--broken-links`

:   Establece la acción ante un enlace roto: `warn` o `error`.

    El comando `build` usa `error` si no indicas la opción.

    ~~~
    $ docbake build -f pdf -i index.md -o out/ --broken-links warn
    ~~~

    | Valor   | Efecto                                 |
    | ------- | -------------------------------------- |
    | `warn`  | Docbake muestra un mensaje y continúa. |
    | `error` | Docbake se detiene.                    |
:::

### Más de una definición o término {#lists-definitions-multiple}

Un término puede tener más de una definición. Comienza cada definición con dos
puntos.

~~~markdown
`docx`
:   Un documento de Microsoft Word.
:   El archivo que `publish gdoc` envía a Google Docs.
~~~

:::related
# Resultado

`docx`
:   Un documento de Microsoft Word.
:   El archivo que `publish gdoc` envía a Google Docs.
:::

Una definición puede aplicarse a más de un término. Escribe cada término en su
propia línea, sin líneas en blanco entre ellos. Este ejemplo no tiene un cuadro
de resultado, porque el comando `fmt` daña esta estructura.

~~~markdown
`page`
`site`
:   Los formatos de salida HTML.
~~~

PDF
:   La definición aparece debajo de cada uno de los términos.

Confluence
:   La definición aparece en la fila de cada término.

:::warning
No uses el comando `fmt` en un archivo que tenga dos términos para una
definición. Consulta la sección `fmt` del capítulo [Línea de
comandos](../builder/cli.md#fmt).
:::

## Listas de tareas {#task-lists}

Una lista de tareas muestra una casilla de verificación antes de cada elemento.
Para crear un elemento de tarea, escribe `[ ]` (sin marcar) o `[x]` (marcado)
después del marcador de un elemento de lista con viñetas.

~~~markdown
- [x] Escribir el texto
- [ ] Comprobar los enlaces
- [ ] Publicar el documento
~~~

:::related
# Resultado

- [x] Escribir el texto
- [ ] Comprobar los enlaces
- [ ] Publicar el documento
:::

HTML
:   Una casilla de verificación que el lector no puede cambiar.

PDF
:   Una casilla con una marca de verificación para un elemento seleccionado. Un
    elemento de tarea de una lista ordenada conserva su número delante de la
    casilla.

DOCX
:   El carácter `☐` o `☒` delante del texto.

Confluence
:   Una lista de tareas de Confluence. Consulta la sección
    [Confluence](../builder/publish.md#confluence) del capítulo «Publicación».

:::warning
Escribe elementos de tarea solo en una lista con viñetas y no incluyas ningún
otro bloque en un elemento de tarea. El comando `fmt` daña las demás formas.
Consulta la sección `fmt` del capítulo [Línea de
comandos](../builder/cli.md#fmt).
:::

## Temas relacionados {#lists-related}

- [Tablas](tables.md) -- datos que tienen filas y columnas.
- [Texto](text.md#text-inline-markup) -- marcado en línea que puedes usar en los
  elementos de lista.
- [Avisos](admonitions.md) -- notas y advertencias para un paso de un
  procedimiento.
