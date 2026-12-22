---
lang: es-ES
source: ../../en/markdown/links.md a49d1e338e073275ddd937fb07ccc0f884dcd666
---
# Enlaces y notas al pie {#links}

Un enlace apunta a una página web, a un archivo o a un elemento del documento
que tiene un identificador (ID). Docbake valida cada enlace a un archivo o a un
ID durante la compilación y notifica los enlaces que no tienen destino. Este
capítulo presenta las formas de los enlaces, las reglas para los ID y las
leyendas, y la sintaxis de las notas al pie.

En este capítulo:

- [Formas de enlaces](#links-forms) -- la sintaxis de un enlace.
- [Enlaces en el documento](#document-links) -- enlaces a secciones, archivos y
  elementos, enlaces por título y enlaces rotos.
- [Identificadores y atributos](#labels) -- los elementos que pueden ser el
  destino de un enlace.
- [Leyendas](#captions) -- títulos e ID para tablas, bloques de código e
  imágenes.
- [Notas al pie](#footnotes) -- notas al final de la página o del documento.

## Formas de enlaces {#links-forms}

CommonMark tiene tres formas de enlaces: el enlace en línea, el enlace
automático y el enlace de referencia.

### Enlaces en línea

Un enlace en línea tiene el texto del enlace entre corchetes y el destino entre
paréntesis. Escribe los paréntesis inmediatamente después de los corchetes.
Después del destino puede aparecer un atributo title entre comillas.

~~~markdown
La [especificación de CommonMark](https://spec.commonmark.org/) presenta la sintaxis.

El [sitio de CommonMark](https://commonmark.org/ "CommonMark home page") tiene un
tutorial.
~~~

:::related
# Resultado

La [especificación de CommonMark](https://spec.commonmark.org/) presenta la
sintaxis.

El [sitio de CommonMark](https://commonmark.org/ "CommonMark home page") tiene
un tutorial.
:::

En la salida HTML, el atributo title se convierte en el atributo `title` del
elemento `<a>`. El navegador lo muestra como información emergente cuando el
puntero está sobre el enlace. Las salidas PDF y DOCX no utilizan el atributo
title.

Si el destino contiene espacios, escríbelo entre corchetes angulares, por
ejemplo `[Report](<annual report.pdf>)`.

Un enlace admite clases y otros atributos entre llaves después de los
paréntesis, por ejemplo `[text](https://example.com){.external}`. La salida HTML
los escribe en el elemento `<a>`.

### Enlaces automáticos {#links-automatic}

Docbake crea un enlace a partir de una URL (una dirección web) o una dirección
de correo electrónico en el texto. El texto del enlace es la dirección.

~~~markdown
La especificación está en https://spec.commonmark.org/.

Envía tus preguntas a someone@example.com.

La página del proyecto: <https://example.com/docbake>
~~~

:::related
# Resultado

La especificación está en https://spec.commonmark.org/.

Envía tus preguntas a someone@example.com.

La página del proyecto: <https://example.com/docbake>
:::

- Una URL sin marcas se convierte en un enlace si empieza por `www.`, `http://`
  o `https://`.
- Una dirección de correo electrónico sin marcas se convierte en un enlace.
- Una URL entre corchetes angulares se convierte en un enlace. Esta es la forma
  de CommonMark.

La salida PDF muestra los corchetes angulares como parte del texto del enlace.
Para un documento que compiles a PDF, escribe la URL sin los corchetes
angulares.

Escribe las direcciones de correo electrónico sin corchetes angulares. Si hay
texto antes de una dirección entre corchetes angulares en la misma línea, el
enlace obtiene un destino incorrecto.

### Enlaces de referencia {#links-reference}

Un enlace de referencia tiene dos partes: el enlace en el texto y la definición
del enlace. El enlace en el texto contiene solo una etiqueta de enlace entre
corchetes. La definición proporciona el destino de la etiqueta. Los enlaces de
referencia permiten evitar direcciones largas en los párrafos.

~~~markdown
El tipo de medio está en [RFC 7763]. Consulta también la
[especificación de CommonMark][spec].

[RFC 7763]: https://www.rfc-editor.org/rfc/rfc7763.html "The text/markdown Media Type"
[spec]: https://spec.commonmark.org/
~~~

:::related
# Resultado

El tipo de medio está en [RFC 7763]. Consulta también la [especificación de
CommonMark][spec].

[RFC 7763]: https://www.rfc-editor.org/rfc/rfc7763.html "The text/markdown Media Type"

[spec]: https://spec.commonmark.org/
:::

- La forma `[label]` utiliza la etiqueta como texto del enlace. La forma
  `[text][label]` tiene su propio texto de enlace.
- Una definición contiene la etiqueta del enlace entre corchetes, dos puntos y
  el destino. Después del destino puede aparecer un atributo title entre
  comillas dobles o entre paréntesis.
- Una definición puede estar antes o después del enlace, pero debe estar en el
  mismo archivo. Pon todas las definiciones al final del archivo.
- Si una etiqueta de enlace no tiene definición, la salida muestra los corchetes
  y la etiqueta como texto.

## Enlaces en el documento {#document-links}

Un enlace puede apuntar a cualquier elemento del documento que tenga un ID, por
ejemplo, un encabezado, una leyenda o un bloque de código. Para ver la lista
completa, consulta la sección [Identificadores y atributos](#labels).

~~~markdown
[Enlace a un ID en el mismo archivo](#footnotes)

[Enlace a un ID en otro archivo](text.md#headings)

[Enlace a un archivo](text.md)
~~~

:::related
# Resultado

[Enlace a un ID en el mismo archivo](#footnotes)

[Enlace a un ID en otro archivo](text.md#headings)

[Enlace a un archivo](text.md)
:::

Los destinos de este ejemplo son secciones de esta guía.

- Un destino que empieza por `#` apunta a un ID del mismo archivo. Para un ID de
  otro archivo, escribe la ruta al archivo antes del carácter `#`.
- Un destino sin `#` apunta al primer encabezado del archivo.
- El archivo debe formar parte del documento: el archivo raíz o un archivo
  incluido.
- Cada formato de salida convierte el enlace a su propia forma. Por ejemplo, el
  formato de salida `site` crea un enlace a la página del archivo.

### Rutas en los enlaces {#links-paths}

Una ruta en un enlace puede ser relativa o absoluta:

- Docbake busca una ruta relativa a partir del directorio del archivo que
  contiene el enlace.
- Una ruta absoluta empieza por `/`. Docbake la busca a partir del directorio
  base[^vscode]. Consulta la sección [Directorio base](../document.md#base-dir).

La ruta debe apuntar a un archivo del directorio base o de uno de sus
subdirectorios. Las mismas reglas se aplican a las rutas de los archivos de
imagen.

Usa rutas relativas para los enlaces de una parte de un documento. Así podrás
incluir esa parte en otro documento y los enlaces seguirán funcionando.

[^vscode]:
    Visual Studio Code también busca un enlace que empieza por `/` a partir de
    la carpeta del espacio de trabajo. Si el directorio base es la carpeta del
    espacio de trabajo, los enlaces funcionan tanto en el editor como en la
    compilación.

### Enlaces por título {#links-by-title}

Puedes crear un enlace a un encabezado usando el texto del encabezado como
destino. Escribe el texto del encabezado como atributo title del enlace, sin
marcado en línea. Para un encabezado del mismo archivo, escribe solo `#` como
destino. Para un encabezado de otro archivo, escribe la ruta al archivo.

~~~markdown
[Enlaces en línea](# "Enlaces en línea")

[Caracteres tipográficos en la salida PDF](text.md "Caracteres tipográficos en la salida PDF")
~~~

:::related
# Resultado

[Enlaces en línea](# "Enlaces en línea")

[Caracteres tipográficos en la salida
PDF](text.md "Caracteres tipográficos en la salida PDF")
:::

Docbake convierte el atributo title en un ID con las reglas de los
[identificadores de encabezado](text.md#text-heading-ids). Después busca este ID
en el archivo.

- Las mayúsculas, las minúsculas y la puntuación del atributo title no afectan
  al resultado.
- El enlace encuentra un encabezado que tiene un ID automático. Para un
  encabezado con un ID explícito, escribe el ID en el enlace.
- El enlace también encuentra una leyenda o una descripción de bloque de código
  con el mismo texto.

### Enlaces a otros archivos {#links-files}

Un enlace puede apuntar a un archivo que no sea Markdown, por ejemplo un archivo
comprimido: `[Examples](examples.zip)`. Las reglas de las rutas son las mismas
que para los archivos Markdown. La salida HTML copia el archivo al directorio
`static` del directorio de salida y modifica el enlace para que apunte a esta
copia.

### Enlaces rotos {#links-broken}

Un enlace roto es un enlace a un archivo o a un ID que Docbake no puede
encontrar. Docbake muestra un mensaje `broken link` con el nombre del archivo y
el número de línea.

Estos enlaces detienen la compilación:

- Un enlace a otro archivo, cuando el ID no está en ese archivo.
- Un enlace por título a otro archivo, cuando ese archivo no tiene ese
  encabezado.
- Un enlace a un archivo que no existe.
- Un enlace a un archivo Markdown que no forma parte del documento.

Un enlace roto a un ID del mismo archivo solo genera el mensaje. Un enlace por
título a un encabezado del mismo archivo tiene el mismo resultado. La
compilación continúa y el estado de salida es 0:

~~~
$ docbake build -f page -i index.md -o out/index.html
index.md:7: broken link [Limits](#limits): anchor '#limits' not found in index.md
~~~

:::tip
Lee la salida del comando `check` aunque la comprobación se complete
correctamente. Un enlace roto a un ID del mismo archivo no cambia el estado de
salida.
:::

Para consultar la salida completa y la opción `--broken-links`, consulta la
sección [Gestionar enlaces rotos](../builder/cli.md#cli-broken-links) del
capítulo «Línea de comandos».

### Enlaces en la salida DOCX {#links-docx}

La salida DOCX solo tiene destinos de enlace para encabezados, leyendas, enlaces
e imágenes. Un enlace al ID de cualquier otro elemento, por ejemplo un bloque de
código o un fragmento entre corchetes, se convierte en texto sin formato.

### Enlaces en la salida PDF {#links-pdf}

En la salida PDF, un enlace dentro de un encabezado no es un destino de enlace.
Un enlace al ID de ese enlace se convierte en texto sin formato.

## Identificadores y atributos {#labels}

Un ID es el nombre de un elemento y los enlaces lo usan como destino. Un ID
explícito se escribe entre llaves: `{#my-id}`. Docbake crea un ID automático a
partir del texto de algunos elementos, siguiendo las reglas de la sección
[Identificadores de encabezado](text.md#text-heading-ids).

Table: Elementos que pueden tener un ID {#links-anchor-types}

| Elemento                  | Sintaxis                      | Origen del ID                             |
| ------------------------- | ----------------------------- | ----------------------------------------- |
| Encabezado                | `# Text {#id}`                | Explícito o automático a partir del texto |
| Leyenda                   | `Table: Text {#id}`           | Explícito o automático a partir del texto |
| Bloque de código          | ```` ```rust Description ```` | Automático a partir de la descripción     |
| Bloque de código          | ```` ```rust {#id} ````       | Explícito                                 |
| Imagen                    | `![Alt](image.png){#id}`      | Solo explícito                            |
| Diagrama                  | ```` ```mermaid {#id} ````    | Solo explícito                            |
| Div delimitado            | `:::{#id}`                    | Solo explícito                            |
| Fragmento entre corchetes | `[text]{#id}`                 | Solo explícito                            |
| Enlace                    | `[text](target){#id}`         | Solo explícito                            |

Una tabla no tiene ID propio. Para crear un enlace a una tabla, dale una
[leyenda](#captions). Para las formas de un div delimitado, consulta la sección
[Divs delimitados](../markdown.md#fenced-divs).

- Todos los elementos utilizan un único conjunto de ID. Un bloque de código no
  puede obtener el ID de un encabezado.
- Un ID explícito debe ser único en todo el documento, incluidos todos los
  archivos incluidos. Un ID explícito repetido detiene la compilación con un
  error.
- Si un ID automático ya existe en el documento, Docbake añade un sufijo (`-1`,
  `-2`, etc.).
- Un ID automático cambia cuando cambia el texto del elemento. Asigna un ID
  explícito a cada elemento al que enlacen otros archivos.
- Usa letras minúsculas, dígitos y guiones del conjunto de caracteres ASCII (los
  caracteres latinos básicos) en un ID explícito. Estos caracteres funcionan en
  todos los formatos de salida.

### Atributos {#links-attributes}

Las llaves pueden contener más que el ID:

~~~
{#id .class key=value}
~~~

`#id`
:  El ID del elemento.

`.class`
:  Una clase. Puedes escribir más de una clase.

`key=value`
:  Cualquier otro atributo. Escribe un valor con espacios entre comillas dobles:
   `key="two words"`.

Los encabezados, enlaces, imágenes, bloques de código, divs delimitados y
fragmentos entre corchetes admiten atributos. La salida HTML escribe las clases
y los demás atributos en el elemento. Puedes usarlos en la hoja de estilos
(`style.css`) de un [tema
personalizado](../builder/theme-dev.md#custom-themes-css).

Algunos atributos tienen una función en Docbake:

- La clase `.unlisted` de un encabezado. Consulta la sección [Encabezados y
  tabla de contenidos](text.md#text-toc).
- El atributo `start` y la clase `.as-code` de un bloque de código. Consulta la
  sección [Atributos de los bloques de código](code.md#code-block-attributes).
- Los atributos `width` y `height` de una imagen. Consulta la sección [Atributos
  de imagen](images.md#image-attributes).
- Los atributos `if-format` e `if-variant` de un div delimitado. Consulta el
  capítulo [Contenido condicional](conditional.md).

## Leyendas {#captions}

Una leyenda proporciona un título y un ID a una tabla, un bloque de código o una
imagen. Las salidas PDF y DOCX también le asignan un número. Una leyenda es un
párrafo independiente que empieza con uno de estos tres prefijos:

- `Table:` para una tabla. Consulta la sección [Leyendas de
  tablas](tables.md#table-caption).
- `Listing:` para un bloque de código. Consulta la sección [Leyendas de bloques
  de código](code.md#code-block-caption).
- `Figure:` para una imagen o un diagrama. Consulta la sección [Pies de
  imagen](images.md#image-captions).

~~~markdown
Table: Puertos de la pasarela

| Puerto | Uso     |
| ------ | ------- |
| 8080   | HTTP    |
| 8443   | HTTPS   |

La [tabla de puertos](#ports-of-the-gateway) enumera los dos puertos.
~~~

:::related
# Resultado

Table: Puertos de la pasarela {#ports-of-the-gateway}

| Puerto | Uso   |
| ------ | ----- |
| 8080   | HTTP  |
| 8443   | HTTPS |

La [tabla de puertos](#ports-of-the-gateway) enumera los dos puertos.
:::

- Pon la leyenda inmediatamente antes del bloque, con una línea vacía entre
  ambos.
- Docbake asocia una leyenda al bloque situado inmediatamente después. Si ese
  bloque no puede tener una leyenda, Docbake la asocia al bloque situado
  inmediatamente antes. Las tablas, los bloques de código, las imágenes, los
  diagramas y los divs delimitados pueden tener una leyenda.
- Si no hay ningún bloque de ese tipo junto a la leyenda, esta es un párrafo
  normal. Docbake muestra un aviso con el texto `no adjacent captionable block`.
- Docbake crea el ID a partir del texto de la leyenda con las reglas de la
  sección [Identificadores de encabezado](text.md#text-heading-ids). En el
  ejemplo, el ID es `ports-of-the-gateway`.
- Para establecer el ID, escribe `{#id}` al final de la leyenda, por ejemplo
  `Table: Ports of the gateway {#gateway-ports}`.
- Un [enlace por título](#links-by-title) encuentra una leyenda que tiene un ID
  automático: `[table](# "Ports of the gateway")`.
- Los prefijos `table:`, `listing:` y `figure:` en minúsculas también funcionan.
- Usa el prefijo que corresponda al tipo de bloque. Si no coinciden, la salida
  PDF toma la palabra anterior al número del bloque y la salida DOCX la toma del
  prefijo.

HTML
:  El texto de la leyenda está encima del bloque. No tiene número.

PDF
:  Las leyendas de tablas y figuras están debajo del bloque. Las leyendas de
   listados están encima del bloque. Cada leyenda tiene una palabra y un número,
   por ejemplo «Tabla 1: Puertos de la pasarela». Las tablas, las figuras y los
   listados tienen secuencias de numeración independientes.

DOCX
:  La leyenda está encima del bloque, con una palabra y un número como en la
   salida PDF.

Confluence
:  El texto de la leyenda es un párrafo en cursiva debajo del bloque. No tiene
   número.

La palabra anterior al número depende del parámetro `lang` del documento.
Consulta la sección [Idioma](../document.md#document-lang).

## Notas al pie {#footnotes}

Una nota al pie añade una nota sin interrumpir el texto principal. La sintaxis
tiene dos partes: la referencia a la nota al pie `[^label]` en el texto y la
definición de la nota al pie, que empieza por `[^label]:`.

~~~markdown
Docbake numera las notas al pie[^order] según el orden de las referencias[^long].

[^order]: Una nota al pie con un párrafo.

[^long]:
    Una nota al pie con dos párrafos. El primer párrafo empieza en una línea nueva.

    Cada línea de los dos párrafos tiene una sangría de cuatro espacios.
~~~

:::related
# Resultado

Docbake numera las notas al pie[^order] según el orden de las
referencias[^long].

[^order]: Una nota al pie con un párrafo.

[^long]:
    Una nota al pie con dos párrafos. El primer párrafo empieza en una línea
    nueva.

    Cada línea de los dos párrafos tiene una sangría de cuatro espacios.
:::

- La etiqueta de una nota al pie es solo un nombre en el código fuente. La
  salida muestra un número en la posición de la referencia.
- Una definición puede tener más de un párrafo. Aplica una sangría de cuatro
  espacios a cada párrafo después del primero. El primer párrafo puede empezar
  en una línea nueva con la misma sangría.
- La definición puede estar antes o después de la referencia, pero debe estar en
  el mismo archivo. Cada archivo tiene su propio conjunto de etiquetas de notas
  al pie.
- Si una etiqueta de nota al pie no tiene definición en el archivo, la salida
  muestra la referencia como texto. La salida no muestra una definición que no
  tenga ninguna referencia.

HTML
:  En el formato de salida `page`, todas las notas al pie están al final del
   documento, en una única secuencia de numeración. En el formato de salida
   `site`, las notas al pie de cada página están al final de esa página. Los
   números empiezan por 1 en cada página. Cada nota al pie tiene un enlace de
   vuelta a su referencia. El parámetro de tema `footnotes` también permite
   mostrar el texto de cada nota al pie junto a su referencia en una pantalla
   ancha. Consulta la sección [Notas al
   pie](../builder/themes.md#themes-footnotes) del capítulo «Temas».

PDF
:  Cada nota al pie está en la parte inferior de la página que contiene su
   referencia. Los números siguen una única secuencia a lo largo de todo el
   documento.

DOCX
:  Igual que la salida PDF.

Confluence
:  Todas las notas al pie están en una sección al final de la página.

Markdown
:  Las definiciones están al final del archivo de salida.

Puedes usar una etiqueta de nota al pie en dos o más referencias. En la salida
HTML, estas referencias muestran el mismo número y la nota al pie tiene un
enlace de vuelta a cada referencia. En las salidas PDF y DOCX, cada referencia
crea una nota al pie independiente con su propio número.

## Temas relacionados {#links-related}

- [Encabezados](text.md#headings) -- encabezados y reglas para los ID
  automáticos.
- [Cadena de información ampliada](code.md#extended-info-string) -- el ID de un
  bloque de código.
- [Imágenes](images.md) -- enlaces a archivos de imagen y leyendas de figuras.
- [Estructura del documento](../document.md) -- archivos incluidos y directorio
  base.
- [Validar un documento (`check`)](../builder/cli.md#check) -- el comando de
  validación.
