---
lang: es-ES
source: ../../en/markdown/tables.md 3f143955c55b017cd4adacf4a76879e16448a1a6
---
# Tablas {#tables}

Docbake tiene tres sintaxis para tablas. Cada sintaxis admite una leyenda y cada
formato de salida muestra las mismas filas y columnas. Este capítulo te ayuda a
elegir una sintaxis y explica las reglas de cada una.

| Contenido de la tabla                             | Sintaxis                               |
| ------------------------------------------------- | -------------------------------------- |
| Celdas cortas, cada fila en una línea             | [Tablas de barras](#pipe-tables)       |
| Celdas con texto largo                            | [Tablas multilínea](#multiline-tables) |
| Celdas combinadas o más de una fila de encabezado | [Tablas de cuadrícula](#grid-tables)   |

Una celda de cualquier sintaxis solo contiene marcado en línea: énfasis,
fragmentos de código, enlaces e imágenes. Una lista, un bloque de código o un
segundo párrafo dentro de una celda se convierten en texto simple en línea. Para
empezar una línea nueva en una celda, consulta la sección [Saltos de línea
forzados en celdas](#tables-line-breaks).

Deja una línea en blanco antes y después de cada tabla.

:::warning
No empieces una línea de una celda con `-`, `+`, `=` o un número seguido de un
punto. La salida PDF muestra esa línea como un elemento de lista o un
encabezado.
:::

## Tablas de barras {#pipe-tables}

En una tabla de barras, el carácter `|` separa las celdas. La primera fila es el
encabezado. La segunda es la fila delimitadora: tiene uno o más caracteres `-`
por cada columna. Cada fila posterior es una fila del cuerpo.

Un carácter `:` en la fila delimitadora establece la alineación de la columna:
`:---` es izquierda, `---:` es derecha y `:---:` es centrada.

~~~markdown
| Artículo | Precio | En stock |
| :------- | -----: | :------: |
| SRV-001  |    100 |    sí    |
| SRV-002  |   1200 |    no    |
~~~

:::related
# Resultado

| Artículo | Precio | En stock |
| :------- | -----: | :------: |
| SRV-001  |    100 |    sí    |
| SRV-002  |   1200 |    no    |
:::

Estas reglas se aplican a las tablas de barras:

- Cada fila ocupa una línea del código fuente.
- Los caracteres `|` al principio y al final de una fila son opcionales.
- No es necesario alinear los caracteres `|`. El comando `fmt` los alinea.
- Si una fila del cuerpo tiene menos celdas de las necesarias, Docbake añade
  celdas vacías. Si tiene demasiadas, Docbake ignora las celdas del final.

Para incluir el carácter `|` en una celda, escribe `\|`. Solo la salida HTML
elimina la barra invertida. Consulta la sección [Escapes con barra
invertida](text.md#text-escapes) del capítulo «Texto». En una tabla multilínea,
el carácter `|` es texto simple en todos los formatos de salida.

:::warning
No escribas `\|` en un fragmento de código de una tabla de barras. El comando
`fmt` elimina la barra invertida. Consulta la sección `fmt` del capítulo [Línea
de comandos](../builder/cli.md#fmt).
:::

## Tablas multilínea {#multiline-tables}

En una tabla multilínea, el texto de una celda puede ocupar más de una línea del
código fuente. Las líneas de guiones delimitan la tabla y sus columnas. Una
línea en blanco separa las filas del cuerpo. La sintaxis es compatible con las
tablas multilínea de
[Pandoc](https://pandoc.org/demo/example33/8.9-tables.html).

### Tabla con encabezado {#tables-multiline-header}

Una tabla con encabezado tiene estas partes:

1. Una línea continua de guiones.
2. Las líneas del encabezado.
3. Una línea de columnas: un grupo de guiones por cada columna, con espacios
   entre los grupos.
4. Las filas del cuerpo, con una línea en blanco entre ellas.
5. Una línea continua de guiones.

~~~markdown
-----------------------------------------------------------------------
   Columna   Alineación          Derecha Izquierda
   centrada  predeterminada
------------ ------------------ -------- ------------------------------
   Primera   fila                   12.0 Un ejemplo de fila que ocupa
                                         más de una línea física.

   Segunda   fila                    5.0 Otra fila. Observa la línea en
                                         blanco entre las filas.
-----------------------------------------------------------------------
~~~

:::related
# Resultado

-----------------------------------------------------------------------
  Columna    Alineación          Derecha Izquierda
  centrada   predeterminada
------------ ------------------ -------- ------------------------------
  Primera    fila                   12.0 Un ejemplo de fila que ocupa
                                         más de una línea física.

  Segunda    fila                    5.0 Otra fila. Observa la línea en
                                         blanco entre las filas.
-----------------------------------------------------------------------
:::

No coloques esta tabla al principio de un archivo que no tenga metadatos
iniciales. Docbake interpreta una línea de guiones al principio de un archivo
como el inicio de los metadatos iniciales. La compilación se detiene con el
mensaje `invalid YAML front matter`.

### Tabla sin encabezado {#tables-multiline-headerless}

Si la tabla empieza con una línea de columnas, no tiene encabezado. Todas las
filas son filas del cuerpo. Una línea de columnas o una línea continua de
guiones cierra la tabla.

~~~markdown
------------ ----------- ------- ------------------------------------
Primera      fila           12.0 Un ejemplo de fila multilínea
                                 sin encabezado.

Segunda      fila            5.0 Otra fila.
---------------------------------------------------------------------
~~~

:::related
# Resultado

------------ ----------- ------- ------------------------------------
Primera      fila           12.0 Un ejemplo de fila multilínea
                                 sin encabezado.

Segunda      fila            5.0 Otra fila.
---------------------------------------------------------------------
:::

### Límites y alineación de las columnas {#tables-multiline-columns}

Cada grupo de guiones de la línea de columnas establece los límites de una
columna. Mantén el texto de la columna entre el primer y el último guion de su
grupo. Docbake puede eliminar de la salida el texto que sobrepase un límite. Si
el texto es demasiado largo, añade guiones al grupo. La última columna es una
excepción: el texto que sigue a su último guion permanece en la columna.

Docbake cuenta una columna por cada carácter. El texto cirílico o el que
contiene letras acentuadas se alinea tal como se ve en un editor con una fuente
monoespaciada.

La posición del texto del encabezado dentro de su grupo de guiones establece la
alineación de la columna. Una tabla sin encabezado utiliza la primera fila del
cuerpo.

Table: Alineación de una columna en una tabla multilínea {#tables-multiline-alignment}

| Posición del texto en el grupo de guiones                   | Alineación     |
| ----------------------------------------------------------- | -------------- |
| Empieza en el primer guion y termina antes del último       | Izquierda      |
| Empieza después del primer guion y termina en el último     | Derecha        |
| Empieza después del primer guion y termina antes del último | Centrada       |
| Empieza en el primer guion y termina en el último           | Predeterminada |

## Tablas de cuadrícula {#grid-tables}

Una tabla de cuadrícula dibuja el borde de cada celda con los caracteres `+`,
`-`, `=` y `|`. Una celda puede ocupar más de una línea y puedes combinar
celdas. La sintaxis es compatible con las tablas de cuadrícula de
[Pandoc](https://pandoc.org/demo/example33/8.9-tables.html).

### Forma básica {#tables-grid-basic}

Una línea `+---+---+` es el borde superior y la misma línea es el borde
inferior. Una línea `+===+===+` separa el encabezado del cuerpo. Una línea
`+---+---+` separa las filas del cuerpo.

~~~markdown
+----------+-----------------+---------------------+
| Formato  | Salida          | Herramienta externa |
+==========+=================+=====================+
| `page`   | Un archivo HTML | Ninguna             |
+----------+-----------------+---------------------+
| `pdf`    | Un archivo PDF  | Typst               |
+----------+-----------------+---------------------+
~~~

:::related
# Resultado

+----------+-----------------+---------------------+
| Formato  | Salida          | Herramienta externa |
+==========+=================+=====================+
| `page`   | Un archivo HTML | Ninguna             |
+----------+-----------------+---------------------+
| `pdf`    | Un archivo PDF  | Typst               |
+----------+-----------------+---------------------+
:::

Una tabla sin una línea `+===+` no tiene encabezado. Todas las filas son filas
del cuerpo.

### Celdas de más de una línea {#tables-grid-multiline}

Si ninguna línea `+---+` separa dos líneas de contenido, ambas forman una sola
fila. Docbake une las líneas de cada celda en un solo párrafo.

~~~markdown
+--------------+----------------------------------+
| Parámetro    | Descripción                      |
+==============+==================================+
| `max-retry`  | Número máximo de reintentos tras |
|              | un error temporal. El valor      |
|              | predeterminado es `3`.           |
+--------------+----------------------------------+
| `timeout`    | Tiempo de espera de una          |
|              | solicitud en milisegundos.       |
+--------------+----------------------------------+
~~~

:::related
# Resultado

+--------------+----------------------------------+
| Parámetro    | Descripción                      |
+==============+==================================+
| `max-retry`  | Número máximo de reintentos tras |
|              | un error temporal. El valor      |
|              | predeterminado es `3`.           |
+--------------+----------------------------------+
| `timeout`    | Tiempo de espera de una          |
|              | solicitud en milisegundos.       |
+--------------+----------------------------------+
:::

### Alineación de las columnas {#tables-grid-alignment}

Un carácter `:` junto a un carácter `+` en una línea de borde establece la
alineación de la columna: `+:---+` es izquierda, `+---:+` es derecha, `+:---:+`
es centrada y `+---+` es la predeterminada. Docbake utiliza la primera línea de
borde que contiene caracteres `:`. En una tabla con encabezado, colócalos en la
línea `+===+`. En una tabla sin encabezado, colócalos en el borde superior.

~~~markdown
+-----------+----------+------------+
| Izquierda |  Derecha |  Centrada  |
+:==========+=========:+:==========:+
| a         |        b |     c      |
+-----------+----------+------------+
~~~

:::related
# Resultado

+-----------+----------+------------+
| Izquierda |  Derecha |  Centrada  |
+:==========+=========:+:==========:+
| a         |        b |     c      |
+-----------+----------+------------+
:::

### Celdas que abarcan varias columnas {#tables-grid-colspan}

Para combinar dos celdas contiguas, elimina el carácter `|` que las separa en la
línea de contenido. Escribe siempre los caracteres `|` al principio y al final
de la línea. Todas las líneas de contenido de una fila deben tener los
caracteres `|` en las mismas posiciones.

En este ejemplo, `Contact details` («Datos de contacto») abarca las columnas 2 y
3 del encabezado. La última fila del cuerpo abarca las tres columnas.

~~~markdown
+--------------+---------------+--------------+
| Empleado     | Datos de contacto            |
+--------------+---------------+--------------+
| Nombre       | Correo        | Teléfono     |
+==============+===============+==============+
| Alice Smith  | a@example.com | +1 555 000-1 |
+--------------+---------------+--------------+
| Bob Jones    | b@example.com | +1 555 000-2 |
+--------------+---------------+--------------+
| Todos los datos son válidos al 1 de enero   |
+--------------+---------------+--------------+
~~~

:::related
# Resultado

+--------------+---------------+--------------+
| Empleado     | Datos de contacto            |
+--------------+---------------+--------------+
| Nombre       | Correo        | Teléfono     |
+==============+===============+==============+
| Alice Smith  | a@example.com | +1 555 000-1 |
+--------------+---------------+--------------+
| Bob Jones    | b@example.com | +1 555 000-2 |
+--------------+---------------+--------------+
| Todos los datos son válidos al 1 de enero   |
+--------------+---------------+--------------+
:::

### Celdas que abarcan varias filas {#tables-grid-rowspan}

Para que una celda abarque dos o más filas, modifica la línea de borde situada
debajo de la celda. Sustituye sus caracteres `-` por espacios. Mantén el
carácter `+` en el borde de cada columna.

En este ejemplo, la celda `Alice Smith` abarca dos filas. En la línea `+ +---+`,
los espacios prolongan la celda izquierda y los guiones cierran la celda
derecha.

~~~markdown
+--------------+-----------------+
| Empleado     | Contacto        |
+==============+=================+
| Alice Smith  | a@example.com   |
+              +-----------------+
|              | +1 555 000-1    |
+--------------+-----------------+
| Bob Jones    | b@example.com   |
+--------------+-----------------+
~~~

:::related
# Resultado

+--------------+-----------------+
| Empleado     | Contacto        |
+==============+=================+
| Alice Smith  | a@example.com   |
+              +-----------------+
|              | +1 555 000-1    |
+--------------+-----------------+
| Bob Jones    | b@example.com   |
+--------------+-----------------+
:::

### Reglas para las tablas de cuadrícula {#tables-grid-rules}

- Todos los caracteres `+` y `|` de un borde de columna deben estar en la misma
  posición en cada línea.
- Una línea en blanco termina la tabla. No dejes ninguna línea en blanco entre
  los bordes superior e inferior.
- Los bordes superior e inferior son necesarios.
- Una celda que abarca varias filas no puede cruzar la línea `+===+` que separa
  el encabezado del cuerpo.

:::warning
Una tabla de cuadrícula con un error de sintaxis se convierte en un párrafo de
texto simple. Docbake no muestra ningún mensaje de error para la tabla. Si la
tabla tiene una leyenda, Docbake muestra `warning: caption paragraph has no
adjacent captionable block`. Compila el documento y revisa cada tabla de
cuadrícula que añadas antes de usar `fmt`.
:::

## Leyendas de tablas {#table-caption}

Una leyenda proporciona un título y un identificador (ID) a una tabla de
cualquier sintaxis, para que puedas crear un enlace a ella. Escribe la leyenda
como un párrafo que empieza por `Table:`, justo antes de la tabla.

~~~markdown
Table: Normas en uso {#rfc-table}

| RFC      | Descripción                     |
| -------- | ------------------------------- |
| RFC 2822 | Formato de mensajes de Internet |

La [tabla](#rfc-table) enumera las normas.
~~~

:::related
# Resultado

Table: Normas en uso {#rfc-table}

| RFC      | Descripción                     |
| -------- | ------------------------------- |
| RFC 2822 | Formato de mensajes de Internet |

La [tabla](#rfc-table) enumera las normas.
:::

Desde otro archivo, escribe la ruta antes del ID:
`[table](tables.md#rfc-table)`. La sección [Leyendas](links.md#captions) del
capítulo «Enlaces y notas al pie» explica las demás reglas: el ID sin `{#id}`,
la posición de una leyenda y su forma en cada formato de salida.

## Saltos de línea forzados en celdas {#tables-line-breaks}

Sin un marcador, Docbake une las líneas de una celda en un solo párrafo. Para
empezar una línea nueva en una posición concreta de una celda, utiliza uno de
estos marcadores:

Una barra invertida (`\`) al final de una línea de celda
:   Docbake elimina la barra invertida y empieza una línea nueva. Este marcador
    se aplica a las tablas multilínea y a las tablas de cuadrícula. Dos barras
    invertidas (`\\`) no producen un salto de línea.

La etiqueta HTML en línea `<br>`, `<br/>` o `<br />`
:   Docbake empieza una línea nueva en la etiqueta. Este marcador se aplica a
    las tres sintaxis de tabla. La etiqueta no distingue entre mayúsculas y
    minúsculas.

~~~markdown
---------------------------------------------------------
Parámetro            Descripción
-------------------- ------------------------------------
`retry.backoff`      Espera entre reintentos.\
                     El valor inicial es de 100 ms.

`retry.max`          Como máximo 10 reintentos.
---------------------------------------------------------

| Parámetro   | Descripción                                             |
| ----------- | ------------------------------------------------------- |
| `retry.max` | Como máximo 10 reintentos.<br>Después, el cliente para. |
~~~

:::related
# Resultado

---------------------------------------------------------
Parámetro            Descripción
-------------------- ------------------------------------
`retry.backoff`      Espera entre reintentos.\
                     El valor inicial es de 100 ms.

`retry.max`          Como máximo 10 reintentos.
---------------------------------------------------------

| Parámetro   | Descripción                                             |
| ----------- | ------------------------------------------------------- |
| `retry.max` | Como máximo 10 reintentos.<br>Después, el cliente para. |
:::

El salto de línea es visible en las salidas HTML, PDF y DOCX y en una página de
Confluence.

:::warning
Utiliza `<br>` solo en tablas de barras. En las tablas multilínea y de
cuadrícula, el comando `fmt` sustituye la etiqueta y puede dividir la fila.
Consulta la sección `fmt` del capítulo [Línea de
comandos](../builder/cli.md#fmt).
:::

## Tablas en cada formato de salida {#tables-output}

Todos los formatos de salida conservan las filas de encabezado, la alineación de
las columnas y las celdas que abarcan varias columnas o filas. Los anchos y el
encabezado son diferentes:

HTML
:   La tabla tiene el ancho del texto. El navegador establece el ancho de las
    columnas a partir del contenido. El tema integrado muestra el texto del
    encabezado en mayúsculas.

PDF
:   Typst establece el ancho de las columnas a partir del contenido. El texto
    del encabezado aparece en negrita. Las filas de encabezado se repiten en la
    parte superior de cada página de una tabla larga.

DOCX
:   La tabla tiene el ancho del texto. Las columnas de una tabla de barras
    tienen el mismo ancho. Las columnas de una tabla multilínea o de cuadrícula
    reciben anchos proporcionales a los que tienen en el código fuente. El
    encabezado es igual que en la salida PDF.

Confluence
:   Docbake no establece ningún ancho.

Markdown
:   La tabla conserva su sintaxis original, con las columnas alineadas.

## Temas relacionados {#tables-related}

- [Listas de definición](lists.md#definition-lists): una alternativa a una tabla
  de dos columnas.
- [Enlaces y notas al pie](links.md): leyendas, identificadores y enlaces.
- [Marcado en línea](text.md#text-inline-markup): el marcado en línea que puedes
  usar en una celda.
