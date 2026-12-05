---
lang: es-ES
source: ../en/document.md 993d0b7b9e6324e4f4435aa17c513d1c47fddb18
---
# Estructura del documento {#document-structure}

Un documento de Docbake es un árbol de archivos [Markdown](markdown.md) con un
archivo raíz. Lee este capítulo antes de dividir un documento en archivos.

En este capítulo:

- [Archivo raíz](#document-root-file) -- el archivo que se compila
- [Inclusión de archivos](#include) -- bloques de inclusión y niveles de
  encabezado
- [Directorio base](#base-dir) -- cómo encuentra Docbake un archivo a partir de
  una ruta
- [Metadatos iniciales](#document-front-matter) -- el bloque que establece los
  parámetros
- [Parámetros del documento](#document-parameters) -- la referencia de todos los
  parámetros

Los ejemplos utilizan el manual del capítulo [Inicio rápido](quick-start.md),
con tres archivos más:

~~~text
handbook/
  index.md          the root file
  first-day.md
  tools.md
  tools/
    git.md
  assets/
    logo.svg
~~~

## Archivo raíz {#document-root-file}

El archivo raíz es el archivo que pasas a la opción `-i`. Cumple dos funciones:

- Sus metadatos iniciales establecen los parámetros del documento, por ejemplo,
  el título.
- Su texto y sus bloques de inclusión establecen el orden de los capítulos.

Cualquier archivo Markdown puede ser un archivo raíz, por lo que puedes compilar
un solo capítulo. En ese caso, un enlace del capítulo a un archivo que no forme
parte de la compilación será un enlace roto. Consulta el capítulo [Línea de
comandos](builder/cli.md#cli-broken-links).

## Inclusión de archivos {#include}

Un bloque de inclusión introduce el contenido de otros archivos en un archivo.
El bloque comienza con la línea `:::include` y termina con la línea `:::`. Cada
línea del bloque es un encabezado que contiene un enlace a un archivo.

En el manual, el archivo raíz incluye dos archivos y `tools.md` incluye un
tercer archivo:

`index.md`
:  ~~~markdown
   # Bienvenida {#welcome}

   :::include
   # [Primer día](first-day.md)
   # [Herramientas del equipo](tools.md)
   :::
   ~~~

`tools.md`
:  ~~~markdown
   # Herramientas del equipo

   :::include
   ## [Git](tools/git.md)
   :::
   ~~~

`tools/git.md`
:  ~~~markdown
   # Git

   ## Nombres de ramas
   ~~~

El formato de salida `markdown` escribe el resultado en un solo archivo. Sus
encabezados muestran la estructura del documento:

~~~
$ docbake build -f markdown -i index.md -o out/handbook.md
$ grep "^#" out/handbook.md
# Welcome {#welcome}
# First day {#first-day}
# Team tools {#team-tools}
## Git {#git}
### Branch names {#branch-names}
~~~

La entrada de `tools/git.md` es un encabezado de nivel 2, por lo que cada
encabezado de este archivo desciende un nivel.

Estas son las reglas principales:

- El texto del enlace de una entrada solo sirve para quien escribe el documento.
  La salida muestra los encabezados del archivo incluido.
- Una ruta relativa parte del directorio del archivo que contiene el bloque. Una
  ruta que empieza por `/` parte del [directorio base](#base-dir).
- Un bloque de inclusión es un [div delimitado](markdown.md#fenced-divs): un
  bloque entre dos líneas que empiezan por `:::`. Debe estar en el nivel
  superior del archivo. No puede estar en una lista, en un aviso ni en otro div
  delimitado.
- Docbake elimina los metadatos iniciales de los archivos incluidos.

### Desplazamiento del nivel de encabezado {#document-level-shift}

El nivel de encabezado de una entrada del bloque de inclusión establece el
desplazamiento para los encabezados del archivo incluido. La tabla muestra el
resultado para un encabezado de nivel 1 y otro de nivel 2 del archivo.

Table: Desplazamiento del nivel de encabezado {#document-level-shift-table}

| Entrada en el bloque de inclusión | `# Title` pasa a ser | `## Section` pasa a ser |
| --------------------------------- | -------------------- | ----------------------- |
| `# [Title](file.md)`              | Nivel 1              | Nivel 2                 |
| `## [Title](file.md)`             | Nivel 2              | Nivel 3                 |
| `### [Title](file.md)`            | Nivel 3              | Nivel 4                 |

El nivel 6 es el nivel de encabezado más profundo. Si el desplazamiento produce
un nivel superior a 6, el encabezado recibe el nivel 6.

:::tip
Comienza cada archivo con un encabezado de nivel 1. Así, solo el bloque de
inclusión establece la profundidad del archivo en el documento y puedes utilizar
el mismo archivo a otra profundidad en otro documento.
:::

### Más reglas para los bloques de inclusión {#document-include-rules}

El contenido de un bloque:

- Un bloque puede tener dos o más entradas. Docbake incluye los archivos en el
  orden de las entradas.
- El texto del bloque que no sea un encabezado con un enlace detiene la
  compilación.
- El destino del enlace es una ruta de archivo sin fragmento (`#id`). El
  encabezado de una entrada no puede tener atributos.
- Un archivo puede tener más de un bloque de inclusión, con texto entre los
  bloques. El texto posterior a un bloque aparece después del texto de los
  archivos incluidos.

Los archivos incluidos:

- Si el archivo de una entrada no existe, la compilación se detiene con el error
  `failed to resolve` y la ruta completa que Docbake ha buscado. El mensaje no
  indica el archivo que contiene el bloque de inclusión.
- Un archivo incluido puede tener sus propios bloques de inclusión. Si un
  archivo se incluye a sí mismo, directamente o a través de otros archivos, la
  compilación se detiene con el error `include cycle detected`.
- Puedes incluir un archivo dos o más veces si sus encabezados no tienen ID
  explícitos. Docbake añade `-1`, `-2` a los ID automáticos de las copias. Un ID
  explícito repetido detiene la compilación.

El documento combinado:

- Un enlace a un archivo fuente se convierte en un enlace al encabezado
  correspondiente en la salida. Consulta el capítulo [Enlaces y notas al
  pie](markdown/links.md#document-links).
- En el formato de salida `site`, cada archivo incluido se convierte en una
  página HTML. Consulta el capítulo [Formatos de
  salida](builder/formats.md#formats-site).

## Directorio base {#base-dir}

El directorio base es la raíz de los archivos fuente del documento. Tiene dos
funciones:

- Una ruta que empieza por `/` parte del directorio base. Esta regla se aplica a
  los bloques de inclusión, los enlaces, las imágenes y el parámetro `logo`.
- Todos los archivos del documento deben estar en el directorio base. Una ruta
  que salga del directorio base produce un error: `escapes the project root`.

Si no estableces el directorio base, se utiliza el directorio del archivo raíz.
En el manual, este es el directorio `handbook`. La ruta `/assets/logo.svg` en el
archivo `tools/git.md` corresponde, por tanto, al archivo
`handbook/assets/logo.svg`.

Table: Resolución de rutas {#document-path-table}

| Ruta                                               | Punto de partida                               |
| -------------------------------------------------- | ---------------------------------------------- |
| `image.png` en un archivo Markdown                 | El directorio del archivo que contiene la ruta |
| `../assets/image.png` en un archivo Markdown       | El directorio del archivo que contiene la ruta |
| `logo: assets/logo.svg` en los metadatos iniciales | El directorio del archivo raíz                 |
| `/assets/image.png` en cualquier ubicación         | El directorio base                             |

La opción `-b` (`--base`) establece el directorio base. La necesitas cuando un
archivo hace referencia a un archivo situado por encima del directorio del
archivo raíz. Por ejemplo, el archivo raíz de esta guía es `doc/en/index.md` y
su logotipo es `../assets/logo.svg`. Cada comando de esta guía incluye la opción
`-b doc`:

~~~
$ docbake build -f page -i doc/en/index.md -o out.html -b doc
~~~

El directorio base tiene otros dos efectos:

- Los comandos [`serve`](builder/cli.md#serve) y [`watch`](builder/cli.md#watch)
  vuelven a compilar el documento cuando cambia un archivo del directorio base.
- La salida HTML copia las imágenes en el directorio `static` de la salida. Cada
  imagen conserva su ruta desde el directorio base. Consulta el capítulo
  [Formatos de salida](builder/formats.md#formats-html-files).

:::tip
Utiliza rutas relativas en los enlaces y las imágenes. Así puedes mover un
directorio de capítulos a otro documento y sus enlaces seguirán siendo
correctos.
:::

## Metadatos iniciales {#document-front-matter}

Los metadatos iniciales son un bloque de texto en formato de datos [YAML] al
principio del archivo raíz. El bloque comienza y termina con una línea de tres
guiones. Los metadatos iniciales del manual establecen siete parámetros del
documento:

~~~markdown
---
title:    Manual del equipo
subtitle: Para los nuevos miembros del equipo
author:   Jane Doe
version:  "1.0"
date:     2026-01-15
lang:     en-US
logo:     assets/logo.svg
---
# Bienvenida {#welcome}
~~~

Se aplican estas reglas:

- La primera línea de guiones debe ser la primera línea del archivo. Si hay
  texto o una línea vacía antes, Docbake interpreta el bloque como texto del
  documento y no establece ningún parámetro del documento.
- Docbake solo utiliza los metadatos iniciales del archivo raíz.
- Los metadatos iniciales deben ser un mapa YAML (líneas de la forma `key:
  value`). Si no lo son, la compilación se detiene con el error `invalid YAML
  front matter`.

:::warning
El tema integrado necesita el parámetro `title` para los formatos de salida
`page` y `site`. Sin `title`, la compilación se detiene con el error ``Variable
`title` is not defined``. Todos los demás parámetros del documento son
opcionales.
:::

## Parámetros del documento {#document-parameters}

Un parámetro del documento es una clave de los metadatos iniciales.

### Parámetros de la portada {#document-title-parameters}

Cinco parámetros describen el documento: `title`, `subtitle`, `author`,
`version` y `date`. El tema integrado los muestra en estos lugares:

HTML
:  El encabezado de la página muestra `title` y `subtitle`. En el formato de
   salida `page`, también muestra `author` y `date`. La pestaña del navegador
   muestra `title`. La salida HTML no muestra `version`.

PDF
:  La portada muestra los cinco valores. El encabezado de página muestra `title`
   y el pie de página muestra `version`. Las propiedades del archivo contienen
   `title` y `author`.

DOCX
:  La portada muestra los cinco valores. El encabezado de página muestra `title`
   y el pie de página muestra `version`. Las propiedades del archivo contienen
   `title`.

Markdown
:  El archivo de salida no tiene metadatos iniciales.

`title`
:  El título del documento. Docbake también lo utiliza como nombre del documento
   de Google Docs. Si no se establece `confluence.path`, `title` es el título de
   la página de Confluence.

`subtitle`
:  Una segunda línea debajo del título.

`author`
:  El autor del documento, como una sola cadena. Para dos o más autores, escribe
   los nombres en una sola cadena: `author: Jane Doe, John Roe`. Una lista YAML,
   por ejemplo `author: [Ann, Bob]`, solo funciona en la salida PDF, que muestra
   `Ann, Bob`. En ese caso, el formato de salida `page` y la salida DOCX no
   muestran ningún autor.

`version`
:  La versión del documento. En la portada de las salidas PDF y DOCX aparece la
   palabra «Versión» en el idioma del documento, seguida del valor. Escribe el
   valor entre comillas. Sin ellas, YAML interpreta `1.10` como el número 1,1.

`date`
:  La fecha del documento. Docbake muestra el texto tal como lo escribes y no
   examina su formato. El formato recomendado es `YYYY-MM-DD`.

:::warning
No utilices comillas dobles (`"`) en `title`, `subtitle`, `author` ni `date`. El
tema integrado introduce estos valores tal cual en el código fuente de Typst.
Una comilla doble detiene la compilación del PDF.
:::

### Idioma {#document-lang}

`lang`
:  La etiqueta de idioma del documento, por ejemplo `en-US` o `ru-RU`. El valor
   predeterminado es `en`. El estándar de Internet [RFC 5646] especifica el
   formato de la etiqueta.

Una etiqueta no válida detiene la compilación con el error `invalid language
tag`. El formato de salida `markdown` y el comando `publish confluence` no
examinan la etiqueta.

El idioma determina las palabras que Docbake añade a la salida:

- Los títulos predeterminados de los avisos, por ejemplo «Nota»
- Las palabras «Tabla», «Figura» y «Listado» en los títulos
- El título del índice y la palabra «Versión» en la portada
- El texto de las páginas HTML, por ejemplo «En esta página» («On this page» en
  inglés) y «Anterior»

El tema integrado incluye estas palabras en inglés, ruso y español. Para todos
los demás idiomas, aparecen en inglés. Un tema puede añadir un idioma o cambiar
las palabras. Consulta la sección
[Etiquetas](builder/theme-dev.md#theme-labels).

HTML
:  El atributo `lang` de la página recibe la etiqueta.

PDF
:  [Typst](install.md#install-typst) recibe el idioma y la región. Typst los
   utiliza para la separación silábica.

DOCX
:  El texto recibe el idioma.

### Logotipo {#document-logo}

`logo`
:  La ruta al archivo del logotipo del documento, por ejemplo `logo:
   assets/logo.svg`. El formato del archivo debe ser SVG, PNG o JPEG.

El logotipo del documento sustituye al logotipo del tema. Se aplican estas
reglas:

- Una ruta relativa parte del directorio del archivo raíz. Una ruta que empieza
  por `/` parte del [directorio base](#base-dir).
- El archivo debe estar en el directorio base.
- Si el archivo no existe o tiene otro formato, la compilación se detiene con un
  error.
- Si no estableces `logo`, el documento utiliza el logotipo del tema. Si el tema
  no tiene logotipo, el documento no tiene logotipo. Consulta el capítulo [Temas
  personalizados](builder/theme-dev.md#logo) para obtener información sobre el
  logotipo de un tema.

HTML
:  El encabezado de la página muestra el logotipo.

PDF
:  El logotipo aparece en la portada y en el encabezado de las páginas
   posteriores a la portada.

DOCX
:  El logotipo aparece en las mismas posiciones que en la salida PDF. Docbake
   convierte un logotipo SVG a PNG.

### Enlace al PDF {#document-pdf}

`pdf`
:  La ruta a un archivo PDF del documento, por ejemplo `pdf: ../guide.pdf`. El
   tema integrado muestra entonces un botón de PDF en el encabezado de la
   página, a la izquierda del botón del modo de color. El botón abre el archivo
   PDF.

El valor puede ser uno de los siguientes:

- Una cadena. Todos los idiomas utilizan esta ruta.
- Un mapa de códigos de idioma a rutas, por ejemplo `{en: ../pdf/en.pdf, ru:
  ../pdf/ru.pdf}`. Cada idioma utiliza la ruta correspondiente a su código. Un
  idioma sin ruta no tiene botón de PDF. El código de idioma es la primera parte
  del parámetro `lang` del documento, en minúsculas.

Se aplican estas reglas:

- Una ruta relativa parte de la raíz de salida. En un [conjunto de
  idiomas](builder/formats.md#formats-language-set), la raíz de salida de un
  idioma es el directorio de ese idioma, por ejemplo `out/en/`.
- Cada página de la salida `site` recibe el enlace relativo correcto al archivo
  PDF.
- Una ruta que empieza por `http://`, `https://` o `/` permanece sin cambios.
- Docbake no copia ni examina el archivo PDF. Coloca tú mismo el archivo PDF en
  la ruta indicada.
- Solo los formatos de salida `page` y `site` utilizan este parámetro.

El enlace al PDF forma parte de la presentación. Puedes establecerlo para una
compilación con la opción `--meta` y mantenerlo fuera de los metadatos
iniciales:

~~~
$ docbake build -f site -i en/index.md -i ru/index.md -o out/site \
    --meta pdf.en ../../pdf/guide-en.pdf --meta pdf.ru ../../pdf/guide-ru.pdf
~~~

En este ejemplo, los archivos PDF están en `out/pdf/`.

### Variantes {#document-variants}

`variants`
:  Una lista de nombres de variantes, por ejemplo `variants: ["enterprise",
   "internal"]`. El atributo `if-variant` de un div delimitado utiliza estos
   nombres para mostrar u ocultar el contenido del div delimitado.

El valor debe ser una lista YAML de cadenas. Cualquier otro valor detiene la
compilación. Consulta el capítulo [Contenido
condicional](markdown/conditional.md#if-variant).

### Destinos de publicación {#document-publish-parameters}

Dos parámetros indican al comando `publish` dónde colocar el documento.

`confluence`
:  La página de destino en Confluence, con las claves `server`, `space` y
   `path`. Consulta el capítulo [Publicación](builder/publish.md#confluence).

`google-docs`
:  El documento de destino en Google Docs, con las claves `id` y `folder`.
   Consulta el capítulo [Publicación](builder/publish.md#google-docs).

### Otras claves {#document-other-keys}

`abstract`
:  Un resumen del documento. Solo lo muestra el formato de salida `page`, en el
   encabezado de la página. El valor es texto HTML. El marcado Markdown no tiene
   efecto en él.

`abstract_title`
:  El encabezado del resumen. El valor predeterminado es «Abstract».

`glossary`
:  La ruta del archivo de glosario para el comando `translate`. La compilación
   no utiliza esta clave. Consulta el capítulo
   [Traducción](builder/translate.md#translate-glossary).

Puedes añadir tus propias claves a los metadatos iniciales. Docbake proporciona
cada clave de los metadatos iniciales como variable a las plantillas del tema.
El tema integrado solo utiliza los parámetros del documento de este capítulo.
Por ejemplo, no utiliza una clave `keywords`. Un tema personalizado puede
utilizar cualquier clave. Consulta el capítulo [Temas
personalizados](builder/theme-dev.md#templates).

### Anulación de parámetros {#document-parameter-override}

Las opciones `--meta`, `--meta-drop` y `--meta-file` cambian los parámetros del
documento para una compilación. No modifican el archivo raíz.

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf --meta version "1.1"
~~~

Consulta el capítulo [Línea de comandos](builder/cli.md#metadata-overrides).
Para leer un parámetro del documento en un script, utiliza el comando `meta`.
Consulta el capítulo [Línea de comandos](builder/cli.md#meta).

## Temas relacionados {#document-structure-related}

- [Enlaces y notas al pie](markdown/links.md) -- enlaces entre archivos e ID.
- [Contenido condicional](markdown/conditional.md#if-variant) -- el uso de
  `variants`.
- [Línea de comandos](builder/cli.md) -- el comando `build` y las opciones que
  cambian los parámetros del documento.
- [Publicación](builder/publish.md) -- uso de los parámetros `confluence` y
  `google-docs`.

[YAML]: https://yaml.org/

[RFC 5646]: https://tools.ietf.org/html/rfc5646
