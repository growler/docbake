---
lang: es-ES
source: ../../en/markdown/conditional.md 1580c037f3d8ff5d46531742e868b37720c90516
---
# Contenido condicional {#conditional-content}

Un conjunto de archivos fuente puede generar distintos documentos: un sitio HTML
y un archivo PDF, o una variante comunitaria y una variante empresarial. El
contenido condicional es un bloque del documento que solo es visible en
determinados formatos de salida o en determinadas variantes del documento. Este
capítulo presenta los dos atributos condicionales, sus reglas y un ejemplo
completo.

La siguiente frase es un ejemplo. Es distinta en cada salida de esta guía.

:::{if-format="html"}
Estás leyendo la salida HTML de esta guía.
:::

:::{if-format="pdf"}
Estás leyendo la salida PDF de esta guía.
:::

:::{if-format="docx"}
Estás leyendo la salida DOCX de esta guía.
:::

:::{if-format="confluence"}
Estás leyendo esta guía en una página de Confluence.
:::

:::{if-format="markdown"}
Estás leyendo la salida Markdown de esta guía.
:::

## Bloques para determinados formatos de salida {#if-format}

Para limitar un bloque a determinados formatos de salida, colócalo en un [div
delimitado](../markdown.md#fenced-divs) con el atributo `if-format`. El valor es
un nombre de perfil, o dos o más nombres de perfil separados por espacios.

~~~markdown
:::{if-format="html confluence"}
Usa el campo de búsqueda de la parte superior de la página para encontrar un comando.
:::

:::{if-format="pdf docx"}
Usa el índice para encontrar un comando.
:::
~~~

Resultado:

:::{if-format="html confluence"}
Usa el campo de búsqueda de la parte superior de la página para encontrar un
comando.
:::

:::{if-format="pdf docx"}
Usa el índice para encontrar un comando.
:::

## Perfiles {#format-profiles}

Un perfil es un grupo de formatos de salida que muestran el mismo contenido
condicional. El atributo `if-format` y la opción `check -f` aceptan un nombre de
perfil. Hay cinco nombres de perfil, escritos en minúsculas. Cada comando que
lee un documento utiliza un perfil:

`html`
:   `build -f page`, `build -f site` y `serve`.

`pdf`
:   `build -f pdf` y `build -f typst`.

`docx`
:   `build -f docx` y `publish gdoc`.

`confluence`
:   `publish confluence`.

`markdown`
:   `build -f markdown`.

El comando `watch` usa el perfil correspondiente a su valor de `-f`, igual que
`build`.

## Bloques para determinadas variantes {#if-variant}

Una variante es una forma del documento con un nombre, por ejemplo `enterprise`
o `internal`. Para limitar un bloque a determinadas variantes, usa el atributo
`if-variant`. El valor es un nombre de variante, o dos o más nombres separados
por espacios.

~~~markdown
:::{if-variant="enterprise"}
## Servidor de licencias

Configura la dirección del servidor de licencias en `gateway.yaml`.
:::
~~~

El resultado depende de las variantes activas de la compilación, por lo que este
ejemplo no tiene resultado aquí. El bloque es visible cuando al menos uno de sus
nombres está activo.

Para activar una variante en todas las compilaciones, añádela al parámetro de
documento `variants`. Consulta la sección
[Variantes](../document.md#document-variants) del capítulo «Estructura del
documento».

~~~yaml
variants: ["enterprise", "internal"]
~~~

Para activar una variante en una sola compilación, usa la opción `--meta
variants`. Consulta la sección sobre variantes del capítulo [Línea de
comandos](../builder/cli.md#cli-meta-variants).

~~~
$ docbake build -f page -i guide.md -o out/ --meta variants enterprise
~~~

Los nombres de variante distinguen entre mayúsculas y minúsculas: `Enterprise` y
`enterprise` son dos nombres distintos. Una compilación sin variantes activas
oculta todos los bloques que tienen el atributo `if-variant`.

## Reglas para condiciones combinadas {#conditional-rules}

Estas reglas determinan si un bloque es visible:

- Si un atributo tiene dos o más valores, basta con que coincida uno de ellos.
- Si un bloque tiene `if-format` e `if-variant`, las dos condiciones deben
  cumplirse.
- Un div delimitado sin atributos condicionales siempre es visible.
- Un bloque condicional dentro de un bloque oculto está oculto.

Por ejemplo, este bloque tiene los dos atributos:

~~~markdown
:::{if-format="html pdf" if-variant="enterprise internal"}
Este texto es para la salida HTML y PDF de las variantes empresarial e interna.
:::
~~~

Table: Visibilidad del bloque de ejemplo {#conditional-rules-example}

| Comando                                    | Bloque  |
| ------------------------------------------ | ------- |
| `build -f page`                            | Oculto  |
| `build -f page --meta variants beta`       | Oculto  |
| `build -f page --meta variants enterprise` | Visible |
| `build -f pdf --meta variants internal`    | Visible |
| `build -f docx --meta variants enterprise` | Oculto  |

:::note
Solo los atributos `if-format` e `if-variant` controlan la visibilidad. Las
clases como `:::pdf` o `:::{.html .pdf}` son clases normales de un div
delimitado, y el bloque es visible en todas las salidas.
:::

## Contenido de un bloque oculto {#conditional-hidden}

Un bloque oculto no forma parte del documento para el perfil seleccionado.
Docbake no usa su contenido para:

- El texto de la salida.
- El índice y la navegación.
- El índice de búsqueda de la salida HTML.
- Los números de las notas a pie de página.
- Los diagramas. Docbake no ejecuta la herramienta de diagramas para un diagrama
  oculto.
- Las copias de los archivos de imagen en el directorio de salida.

Un enlace roto en un bloque oculto no detiene la compilación. Docbake muestra el
mensaje sobre el enlace y continúa.

Docbake asigna a cada encabezado su identificador (ID) antes de ocultar los
bloques. Esto tiene dos consecuencias:

- No puedes usar el mismo ID explícito en dos bloques, aunque ninguna salida
  muestre los dos bloques juntos. Docbake se detiene con un mensaje que empieza
  por `duplicate explicit heading id`.
- Un enlace desde texto visible a un ID en un bloque oculto no es un error. Coloca
  ese enlace en un bloque con la misma condición.

Los formatos de salida muestran estos dos casos de la siguiente manera:

HTML
:   Un bloque visible es un elemento `<div>` sin los atributos condicionales. Un
    enlace a un ID en un bloque oculto no tiene destino.

PDF
:   Un enlace a un ID en un bloque oculto se muestra como texto sin formato.

Markdown
:   Un bloque visible conserva sus atributos condicionales.

:::tip
Ejecuta `docbake check` una vez por cada perfil y cada variante que publiques.
Un error en un bloque que un perfil oculta solo aparece en un perfil que muestra
el bloque. Consulta la sección `check` del capítulo [Línea de
comandos](../builder/cli.md#check).
:::

## Avisos y bloques de inclusión condicionales {#conditional-elements}

Los atributos condicionales se aplican a cualquier div delimitado. Los avisos y
los bloques de inclusión son divs delimitados, por lo que puedes añadirles una
condición mediante la forma con atributos. Estos dos ejemplos no tienen
resultado aquí, porque el primero solo se muestra en una página de Confluence y
el segundo necesita un segundo archivo.

Un aviso con una condición tiene el nombre del tipo como clase:

~~~markdown
:::{.warning if-format="confluence"}
No edites esta página. Docbake genera esta página a partir de archivos fuente Markdown.
:::
~~~

Un bloque de inclusión con una condición tiene la clase `.include`. Este ejemplo
añade un capítulo solo a la variante `enterprise`:

~~~markdown
:::{.include if-variant="enterprise"}
# [Servidor de licencias](license.md)
:::
~~~

Los atributos condicionales no tienen efecto en encabezados, bloques de código,
imágenes ni fragmentos entre corchetes. En estos elementos son atributos
normales.

## Mensajes de error {#conditional-errors}

Un atributo condicional incorrecto detiene la compilación en todos los perfiles,
incluso cuando el perfil oculta el bloque. La excepción es un bloque dentro de
otro bloque oculto: Docbake no lee sus atributos. El mensaje no indica el nombre
del archivo ni el número de línea.

`empty if-format attribute`, `empty if-variant attribute`
:   El atributo no tiene valor, por ejemplo `if-format=""`.

``unknown format `page` in if-format; expected one of: html pdf docx confluence markdown``
:   El valor no es un nombre de perfil. Los nombres de los formatos de salida, como
    `page` o `site`, no son nombres de perfil. Una coma entre los nombres también
    provoca este error.

``metadata key `variants` must be an array of strings``
:   El parámetro de documento `variants` es una sola cadena. Escribe una lista:
    `variants: ["enterprise"]`.

``metadata key `variants` must contain only string values``
:   La lista `variants` contiene un valor que no es una cadena, por ejemplo un
    número.

`--meta: 'variants' is not an array`
:   Has usado `--meta variants` y el parámetro de documento `variants` en los
    metadatos iniciales no es una lista.

## Ejemplo: dos variantes a partir de una fuente {#conditional-example}

El archivo `guide.md` es la fuente de una variante comunitaria y una variante
empresarial. También tiene un aviso para la página de Confluence y una frase
para la salida PDF y DOCX.

~~~markdown
---
title: Guía de Gateway
---
:::{.warning if-format="confluence"}
No edites esta página. Docbake genera esta página a partir de archivos fuente Markdown.
:::

# Instalación

Instala el paquete `gateway`.

:::{if-variant="enterprise"}
## Servidor de licencias

Configura la dirección del servidor de licencias en `gateway.yaml`.
:::

# Funcionamiento

Inicia el servicio.

:::{if-format="pdf docx"}
La versión en línea de esta guía tiene un campo de búsqueda.
:::
~~~

Compila la variante comunitaria. La página tiene las secciones «Instalación» y
«Funcionamiento».

~~~
$ docbake build -f page -i guide.md -o community/
~~~

Compila la variante empresarial. La página también tiene la sección «Servidor de
licencias».

~~~
$ docbake build -f page -i guide.md -o enterprise/ --meta variants enterprise
~~~

Valida los perfiles que publiques. El número de anclajes muestra que la variante
empresarial tiene un encabezado más.

~~~
$ docbake check -f html -i guide.md
check passed: 2 anchors, 0 links, 0 diagrams
$ docbake check -f html -i guide.md --meta variants enterprise
check passed: 3 anchors, 0 links, 0 diagrams
$ docbake check -f confluence -i guide.md --meta variants enterprise
check passed: 3 anchors, 0 links, 0 diagrams
~~~

Cuando el aviso es el primer bloque de la página de Confluence, `publish
confluence` lo coloca encima del índice. Consulta la sección [Aviso antes del
índice](../builder/publish.md#publishing-confluence-warning) del capítulo
«Publicación».

## Temas relacionados {#conditional-related}

- [Avisos](admonitions.md#admonitions-types) -- los tipos de aviso que puedes usar
  con una condición.
- [Estructura del documento](../document.md#include) -- los bloques de inclusión y
  el parámetro de documento `variants`.
- [Línea de comandos](../builder/cli.md#metadata-overrides) -- las opciones
  `--meta`, `--meta-drop` y `--meta-file`.
- [Formatos de salida](../builder/formats.md#formats-comparison) -- los formatos
  de salida correspondientes a cada perfil.
