---
lang: es-ES
source: ../../en/builder/theme-dev.md d4a849995bec0f970d03cb104228d94fb77d986b
---
# Temas personalizados {#custom-themes}

Un tema personalizado es un directorio con plantillas, una hoja de estilos y
archivos de configuración. Crea un tema personalizado cuando los parámetros del
tema integrado no sean suficientes. Por ejemplo, cuando tus documentos deban
tener los colores, las fuentes y la maquetación de tu empresa.

Para usar un tema, consulta el capítulo [Temas](themes.md).

En este capítulo:

- [Crear un tema a partir del tema integrado](#custom-themes-start) -- el
  procedimiento para exportar un tema y cambiar un color.
- [Directorio del tema](#theme-dir) -- los archivos de un tema.
- [Archivo de parámetros del tema](#theme-yaml) y [Añadir un conjunto de
  fuentes](#custom-themes-font-set) -- tus propios parámetros del tema y
  fuentes.
- [Plantillas](#templates), [CSS y resaltado de sintaxis](#custom-themes-css),
  [Recursos estáticos](#custom-themes-assets) y [Logotipo del tema](#logo) --
  salida HTML y PDF.
- [Estilos DOCX](#docx-styles) -- salida DOCX.
- [Temas de diagramas](#diagram-themes) -- diagramas PlantUML, Mermaid y D2.

Los ejemplos usan el proyecto `handbook` del capítulo [Inicio
rápido](../quick-start.md).

## Crear un tema a partir del tema integrado {#custom-themes-start}

El comando `init-theme` exporta un tema a un directorio que crea. Sin la opción
`-t`, exporta el tema integrado. Los pasos siguientes cambian el color de acento
del tema.

1. Exporta el tema integrado. El directorio de destino no debe existir.

   ~~~
   $ docbake init-theme my-theme
   Theme 'default' exported to my-theme
   ~~~

2. Edita los archivos exportados. Tres archivos establecen el color de acento:

   - En `style.css`, cambia `--c-accent`, `--c-accent-hover` y `--c-accent-bg`
     (salida HTML). El archivo los define dos veces: en la regla `:root` para el
     modo claro y en la regla `:root[data-theme="dark"]` para el modo oscuro.
   - En `template.typ`, cambia la variable `hfcolor` (salida PDF). Es el color
     de la cabecera y del pie de página, de los encabezados de nivel 1 y de la
     línea de la portada. El color de los enlaces es un valor `rgb`
     independiente en la regla `#show link`.
   - En `docx.yaml`, cambia `accent` en la sección `colors` (salida DOCX).

3. Genera el documento con la opción `-t`.

   ~~~
   $ docbake -t my-theme build -f page -i handbook/index.md -o out/handbook.html
   ~~~

4. Para ver cada cambio en el navegador, inicia el comando `serve` con el tema.

   ~~~
   $ docbake -t my-theme serve -f page -i handbook/index.md
   ~~~

En el tema integrado, el color de acento de la salida HTML es verde y el de las
salidas PDF y DOCX es azul.

Los comandos `serve` y `watch` vuelven a generar el documento cuando cambia un
archivo del directorio del tema. El comando `check` no lee las plantillas ni el
archivo `docx.yaml`. Para probar un tema, genera el documento en cada formato de
salida que utilices.

:::note
Si falta un archivo en un tema personalizado, Docbake no usa el archivo del tema
integrado. Las únicas excepciones son `docx.yaml` y `labels.yaml`. Consulta la
sección [Directorio del tema](#theme-dir).
:::

## Directorio del tema {#theme-dir}

Un tema es un directorio con archivos que tienen nombres fijos:

~~~text
my-theme/
  template.html              Template for the page output format
  template-multipage.html    Template for the site output format
  template.typ               Template for PDF (Typst)
  style.css                  Style sheet for HTML
  theme.yaml                 Definitions of the theme parameters
  docx.yaml                  DOCX style settings
  labels.yaml                Words that Docbake adds to the output
  theme.puml                 PlantUML theme
  theme.mmd                  Mermaid theme
  theme.d2                   D2 theme
  theme.dark.puml            PlantUML theme for dark mode
  theme.dark.mmd             Mermaid theme for dark mode
  theme.dark.d2              D2 theme for dark mode
  assets/                    Static files and the theme logo
  fonts/                     Font files for PDF output
~~~

El tema integrado exportado tiene todos estos archivos, pero no tiene el
directorio `assets/`.

Todos los archivos son opcionales. Docbake solo lee los archivos que necesita el
formato de salida. La tabla muestra el resultado cuando falta un archivo.

Table: Archivos del tema {#theme-dir-files}

| Archivo                                              | Se usa para                              | Si falta el archivo                              |
| ---------------------------------------------------- | ---------------------------------------- | ------------------------------------------------ |
| `template.html`                                      | Formato de salida `page`                 | La generación se detiene con un error            |
| `template-multipage.html`                            | Formato de salida `site`                 | La generación se detiene con un error            |
| `template.typ`                                       | Formatos de salida `pdf` y `typst`       | La generación se detiene con un error            |
| `style.css`                                          | Plantillas HTML (la variable `style`)    | Docbake no establece la variable `style`         |
| `theme.yaml`                                         | Parámetros del tema                      | El tema no tiene parámetros                      |
| `docx.yaml`                                          | Formato de salida `docx`, `publish gdoc` | Docbake usa el archivo del tema integrado        |
| `labels.yaml`                                        | Palabras que Docbake añade a la salida   | Docbake usa el archivo del tema integrado        |
| `theme.puml`, `theme.mmd`, `theme.d2`                | Diagramas                                | Los diagramas de ese tipo no reciben tema        |
| `theme.dark.puml`, `theme.dark.mmd`, `theme.dark.d2` | Copias oscuras de los diagramas en HTML  | Los diagramas de ese tipo no tienen copia oscura |
| `assets/`                                            | Plantillas HTML y PDF, logotipo del tema | No hay archivos estáticos ni logotipo del tema   |
| `fonts/`                                             | Salida PDF                               | Typst solo usa las fuentes instaladas            |

Por tanto, un directorio que solo contiene `template.html` es un tema para el
formato de salida `page`. En ese caso, una generación en los formatos de salida
`site`, `pdf` o `typst` se detiene con un mensaje de error que indica el archivo
de plantilla que falta.

El formato de salida `docx` no necesita ningún archivo de un tema personalizado.
Si el tema no tiene un archivo `docx.yaml`, Docbake usa el archivo `docx.yaml`
del tema integrado. El archivo recibe entonces el valor predeterminado de cada
parámetro del tema integrado. Los parámetros del tema personalizado no lo
modifican. Cuando el comando `init-theme` exporta un tema sin `docx.yaml`,
escribe este archivo en el directorio de destino.

:::warning
Las plantillas, el archivo `docx.yaml` y los temas de diagramas del tema
integrado leen los parámetros del tema. Si eliminas `theme.yaml` de un tema
integrado exportado, cada generación HTML, PDF y DOCX se detiene con un error.
:::

## Archivo de parámetros del tema {#theme-yaml}

El archivo `theme.yaml` define los parámetros de un tema. Selecciona los valores
con la opción `--theme-set`. Consulta la sección [Establecer los parámetros del
tema](themes.md#theme-parameters) del capítulo «Temas». Cada parámetro del tema
tiene un valor predeterminado y una lista de valores:

~~~yaml
parameters:
  mode:
    default: light
    values: [light, dark]
  accent:
    default: blue
    values:
      blue: {color: "#1c5fb0"}
      green:
        color: "#0b7a55"
        assets: ["extra", "single.txt"]
~~~

`values` es una lista o un mapa:

- Una lista proporciona solo los nombres de los valores. Estos valores no tienen
  campos.
- Un mapa proporciona a cada valor un nombre y un conjunto de campos. Los campos
  pueden tener cualquier nombre, excepto `name`.

El valor de `default` debe ser uno de los nombres de `values`.

### La variable `theme` {#theme-yaml-variable}

Docbake proporciona los valores seleccionados a las plantillas, a `docx.yaml` y
a los temas de diagramas en la variable `theme`.

Figure: Destino de los valores de los parámetros del tema {#theme-yaml-flow}

~~~plantuml
@startuml
left to right direction
rectangle "theme.yaml\n(valores predeterminados)" as yaml
rectangle "--theme-set\nKEY=VALUE" as flag
rectangle "Variable theme" as var
rectangle "Plantillas\nHTML y PDF" as tpl
rectangle "docx.yaml" as docx
rectangle "Temas de diagramas" as dia
yaml --> var
flag --> var
var --> tpl
var --> docx
var --> dia
@enduml
~~~

Para cada parámetro del tema, `theme.<key>` es un mapa. Contiene los campos del
valor seleccionado y el campo `name`, que es el nombre del valor seleccionado.
Para el ejemplo anterior y las opciones `--theme-set mode=dark --theme-set
accent=green`:

- `theme.mode.name` es `dark`.
- `theme.accent.name` es `green`.
- `theme.accent.color` es `#0b7a55`.

Una plantilla lee estos valores del mismo modo que cualquier otra variable:

~~~html
<html lang="{{ lang }}" data-mode="{{ theme.mode.name }}">
<style>:root { --accent: {{ theme.accent.color }}; }</style>
~~~

Una clave con guion requiere la notación con corchetes de Tera, por ejemplo
`theme["web-fonts"].name`. Un tema sin `theme.yaml` proporciona una variable
`theme` vacía.

La variable `theme` sustituye a un parámetro del documento llamado `theme`. Una
plantilla puede leer este parámetro del documento como `front_matter.theme`.

### El campo `assets` {#theme-yaml-assets}

El campo `assets` de un valor es una lista de rutas relativas al directorio del
tema. Cada ruta corresponde a un archivo o directorio del directorio del tema.
Para la salida HTML (`page`, `site`, `serve` y `watch`), Docbake copia cada ruta
de los valores seleccionados a `assets/<path>` en el directorio de salida. En el
ejemplo anterior, `--theme-set accent=green` copia `extra/` a `assets/extra/` y
`single.txt` a `assets/single.txt`. Los demás formatos de salida no copian estas
rutas.

Docbake renderiza cada ruta con Tera y la variable `theme`, por lo que una ruta
puede contener el nombre de un valor seleccionado. El tema integrado copia de
este modo el directorio del conjunto de fuentes seleccionado:

~~~yaml
  web-fonts:
    default: cdn
    values:
      cdn: {}
      bundled:
        assets: ["fonts/{{ theme.fonts.name }}"]
~~~

Si una ruta no existe en el directorio del tema, la generación HTML se detiene
con un error.

### Exportar un tema con otros valores predeterminados {#theme-yaml-export}

Si pasas `--theme-set KEY=VALUE` al comando `init-theme`, el archivo
`theme.yaml` exportado tiene `VALUE` como valor predeterminado del parámetro del
tema `KEY`. El tema exportado usa entonces los valores seleccionados sin la
opción `--theme-set`:

~~~
$ docbake --theme-set fonts=corporate init-theme corporate-theme
Theme 'default' exported to corporate-theme
$ docbake -t corporate-theme build -f pdf -i handbook/index.md -o out/handbook.pdf
~~~

Docbake solo cambia la línea `default:` de cada parámetro del tema que
establezcas. Todas las demás líneas y todos los comentarios permanecen iguales.
Escribe cada parámetro del tema en estilo de bloque, con la clave `default:` en
una línea propia, como en los ejemplos anteriores. Si un parámetro del tema que
estableces no tiene esa línea, el comando se detiene y no exporta nada.

## Etiquetas {#theme-labels}

Docbake añade algunas palabras a la salida, por ejemplo los títulos
predeterminados de los avisos y las palabras de los títulos de tablas, figuras y
listados. El archivo `labels.yaml` del tema proporciona estas palabras, las
etiquetas, para cada idioma. El parámetro del documento `lang` selecciona el
idioma. Consulta la sección [Idioma](../document.md#document-lang).

Cada clave de nivel superior del archivo es una etiqueta de idioma, por ejemplo
`ru` o `pt-BR`. Bajo cada etiqueta de idioma, cada clave es el nombre de una
etiqueta y su valor es el texto correspondiente:

~~~yaml
ru:
  note: Примечание
  version: Версия
pt-BR:
  note: Nota
~~~

Para cada etiqueta, Docbake usa el primer valor que encuentra en este orden:

1. El archivo `labels.yaml` del tema, con la etiqueta de idioma completa del
   documento, por ejemplo `pt-BR`.
2. El archivo `labels.yaml` del tema, con la subetiqueta de idioma principal,
   por ejemplo `pt`.
3. El archivo `labels.yaml` del tema integrado, con la etiqueta de idioma
   completa.
4. El archivo `labels.yaml` del tema integrado, con la subetiqueta de idioma
   principal.
5. El archivo `labels.yaml` del tema integrado, con el idioma `en`.

Docbake compara las etiquetas de idioma sin distinguir entre mayúsculas y
minúsculas. Un archivo del tema puede proporcionar solo algunas etiquetas y
algunos idiomas. Si el tema no tiene un archivo `labels.yaml`, Docbake usa el
archivo del tema integrado. El tema integrado tiene etiquetas para inglés
(`en`), ruso (`ru`) y español (`es`). Si ninguno de los dos archivos tiene
etiquetas para el idioma del documento, Docbake muestra una advertencia y usa
las etiquetas en inglés.

Estos errores detienen la generación: una clave de nivel superior que no es una
etiqueta de idioma válida, un nombre de etiqueta que no figura en la tabla
siguiente y una etiqueta sin texto.

Table: Etiquetas {#theme-labels-keys}

| Etiqueta                                                    | Texto                                                                    | Texto en inglés |
| ----------------------------------------------------------- | ------------------------------------------------------------------------ | --------------- |
| `note`, `warning`, `important`, `caution`, `tip`, `related` | Título predeterminado de un aviso de este tipo                           | Note, Warning   |
| `table`, `figure`, `listing`                                | Palabra anterior al número del título en la salida PDF y DOCX            | Table, Figure   |
| `caption_separator`                                         | Texto entre el número y el texto del título, en PDF y DOCX               | `: `            |
| `contents`                                                  | Título del índice en la salida PDF                                       | Contents        |
| `version`                                                   | Palabra anterior a la versión en la portada de la salida PDF y DOCX      | Version         |
| `on_this_page`                                              | Título de la lista de encabezados de la página, formato de salida `site` | On this page    |
| `previous`, `next`                                          | Enlaces a la página anterior y a la siguiente, formato `site`            | Previous, Next  |
| `search`                                                    | Texto del marcador de posición del campo de búsqueda, salida HTML        | Search…         |
| `no_results`                                                | Texto cuando la búsqueda no encuentra resultados, salida HTML            | No results      |

Docbake escribe los títulos predeterminados de los avisos en cada formato de
salida y todas las etiquetas en la salida DOCX. En la salida Confluence, un
aviso sin encabezado no tiene título. Las plantillas reciben todas las etiquetas
en la variable `labels`, por ejemplo `{{ labels.on_this_page | escape }}`. Las
plantillas del tema integrado imprimen las demás etiquetas. Una plantilla
personalizada debe imprimirlas por sí misma.

## Añadir un conjunto de fuentes {#custom-themes-font-set}

El parámetro del tema `fonts` del tema integrado tiene un valor para cada
conjunto de fuentes. Para añadir las fuentes de tu empresa, sigue estos pasos en
un tema exportado. El ejemplo añade un conjunto de fuentes llamado `company`.

1. Crea el directorio `fonts/company/` en el directorio del tema.

2. Coloca los archivos de fuentes en este directorio como archivos TrueType con
   estos nombres:

   - `sans-400-normal.ttf`, `sans-400-italic.ttf`, `sans-700-normal.ttf` y
     `sans-700-italic.ttf`
   - Los mismos cuatro nombres con `serif-` en lugar de `sans-`
   - `mono-400-normal.ttf` y `mono-700-normal.ttf`

   El número es el grosor: 400 para normal y 700 para negrita.

3. En `theme.yaml`, añade al parámetro del tema `fonts` un valor con el nombre
   del directorio. Para que sea el conjunto de fuentes predeterminado, cambia la
   línea `default:`.

   ~~~yaml
     fonts:
       default: company
       values:
         company:
           serif: Source Serif 4
           sans: Source Sans 3
           mono: Source Code Pro
           mono_weights: [400, 700]
           ligatures: false
           google: "Source+Sans+3:wght@400;700&family=Source+Code+Pro"
   ~~~

4. Genera el documento en cada formato de salida que utilices.

Los campos del valor tienen estas funciones:

`serif`, `sans`, `mono`
:  Los nombres de las familias de fuentes, tal como aparecen en los archivos de
   fuentes.

`mono_weights`
:  Los grosores de los archivos de fuente monoespaciada que carga la salida
   HTML.

`ligatures`
:  `true` muestra el código con ligaduras en la salida HTML.

`google`
:  La consulta de familias de fuentes para Google Fonts, para el valor `cdn` de
   `web-fonts`. Si las fuentes no están en Google Fonts, establece el valor
   predeterminado de `web-fonts` en `bundled`.

Cada salida obtiene el conjunto de fuentes de una forma distinta:

HTML
:  Con `web-fonts=bundled`, Docbake copia `fonts/company/` a
   `assets/fonts/company/`. La página carga los archivos de las fuentes sin
   serifas y monoespaciadas mediante los nombres de archivo del paso 2.

PDF
:  Typst lee todos los archivos de fuentes bajo `fonts/` y encuentra cada fuente
   por el nombre de su familia.

DOCX
:  El archivo solo recibe los nombres de la fuente sin serifas y la fuente
   monoespaciada.

Los diagramas de PlantUML y Mermaid también reciben estos nombres de fuentes.
Consulta la sección [Fuentes y tamaño del texto](#diagram-themes-fonts).

## Plantillas {#templates}

El motor de plantillas [Tera](https://keats.github.io/tera/) renderiza las
plantillas. Cada plantilla del tema integrado tiene un comentario al principio
que enumera las variables disponibles.

Estas reglas se aplican a todas las plantillas:

- Cada parámetro del documento del archivo raíz es una variable, por ejemplo
  `title` o `version`. Los valores incluyen los cambios de las opciones
  `--meta`, `--meta-drop` y `--meta-file`.
- Si una plantilla imprime una variable que Docbake no ha establecido, la
  generación se detiene con un error. Para un valor opcional, usa una condición
  como `{% if title %}` o el filtro `default`.
- Docbake no escapa los valores que imprime una plantilla. Para escapar un valor
  de texto en HTML, usa el filtro `escape`, por ejemplo `{{ title | escape }}`.

:::note
Las plantillas HTML del tema integrado imprimen `title` sin una condición. Por
este motivo, los formatos de salida `page` y `site` del tema integrado necesitan
el parámetro del documento `title`.
:::

### Plantillas HTML {#html-template}

El formato de salida `page` usa `template.html`. El formato de salida `site` usa
`template-multipage.html`, y Docbake renderiza esta plantilla una vez por cada
página del sitio.

Listing: Un `template.html` mínimo {#custom-themes-example-html}

~~~html
<!DOCTYPE html>
<html lang="{{ lang }}">
<head>
  <meta charset="utf-8" />
  <title>{{ title | default(value="") | escape }}</title>
  <style>{{ style | safe }}</style>
</head>
<body>
  {% if title %}
  <header>
    <h1 class="title">{{ title | escape }}</h1>
    {% if subtitle %}<p class="subtitle">{{ subtitle | escape }}</p>{% endif %}
  </header>
  {% endif %}

  <nav id="toc" role="doc-toc">
    {{ toc | safe }}
  </nav>

  <main>
    {{ body | safe }}
  </main>
</body>
</html>
~~~

Listing: Un `template-multipage.html` mínimo {#custom-themes-example-multipage}

~~~html
<!DOCTYPE html>
<html lang="{{ lang }}">
<head>
  <meta charset="utf-8" />
  <title>{{ page_title | escape }}</title>
  <style>{{ style | safe }}</style>
</head>
<body>
  <nav>
    <a href="{{ root_href }}">Home</a>
    <ul>{{ toc | safe }}</ul>
  </nav>

  <main>
    {{ body | safe }}
  </main>

  <footer>
    {% if prev %}<a href="{{ prev.href }}">{{ prev.title | escape }}</a>{% endif %}
    {% if next %}<a href="{{ next.href }}">{{ next.title | escape }}</a>{% endif %}
  </footer>
</body>
</html>
~~~

Las dos plantillas reciben de los metadatos iniciales las variables siguientes.
Docbake solo establece cada variable cuando los metadatos iniciales contienen el
parámetro del documento correspondiente.

`title`, `subtitle`, `date`, `version`
:  Los valores de estos parámetros del documento.

`author`
:  Los autores como una sola cadena. Si el parámetro del documento `author` es
   una lista, Docbake une los nombres con una coma y un espacio.

`authors`
:  Una lista con un elemento, el autor. Docbake solo la establece cuando el
   parámetro del documento `author` es una cadena.

`abstract`
:  El valor del parámetro del documento `abstract`. Docbake no cambia este
   valor, por lo que puede contener HTML.

`abstract_title`
:  El valor del parámetro del documento `abstract_title`. El tema integrado
   muestra `Abstract` cuando el documento no lo establece.

`lang`
:  El idioma del documento, por ejemplo `en-US`. Si los metadatos iniciales no
   tienen el parámetro del documento `lang`, el valor es `en`.

`pdf`
:  El valor del parámetro del documento `pdf`: una ruta o un mapa de códigos de
   idioma a rutas. Consulta la sección [Enlace al
   PDF](../document.md#document-pdf).

`front_matter`
:  Un mapa con todos los parámetros del documento. Úsalo para tus propios
   parámetros del documento y para los que tienen el nombre de una variable de
   la lista siguiente.

Docbake establece las variables siguientes. Cada una sustituye a un parámetro
del documento con el mismo nombre.

`body`
:  El código HTML del cuerpo del documento. En `template-multipage.html`, es el
   cuerpo de la página actual.

`toc`
:  El índice. En `template.html`, es un elemento `<ul>` completo con todos los
   encabezados del documento.

`style`
:  El contenido del archivo `style.css` del tema. Si el tema no tiene un archivo
   `style.css`, Docbake no establece la variable. En ese caso, la expresión `{{
   style | safe }}` no imprime nada y no provoca ningún error.

`search_index`
:  La ruta del archivo del índice de búsqueda, relativa a la raíz de salida:
   `assets/search-index.js`. El archivo es un script. Establece la variable
   global `DOCBAKE_SEARCH_INDEX` como un array. Cada elemento tiene los campos
   `title`, `href`, `body` y `snippet`. El campo `href` es relativo a la raíz de
   salida. Para cargar el archivo, añade un elemento `<script>` con el atributo
   `src` `{{ asset_prefix }}{{ search_index }}`. Docbake solo establece la
   variable cuando el parámetro del tema `search` tiene el valor `on` o cuando
   el tema no tiene el parámetro `search`.

`search_index_data`
:  El índice de búsqueda como un array JSON, con los mismos elementos que el
   archivo de `search_index`. Docbake solo establece la variable cuando el
   parámetro del tema `search` tiene el valor `inline`. En el JSON, cada
   carácter `<` aparece como `\u003c`, por lo que puedes imprimirlo en un
   elemento `<script>` con `{{ search_index_data | safe }}`.

`asset_prefix`
:  La ruta relativa desde la página actual hasta la raíz de salida. Es una
   cadena vacía en `template.html`. En `template-multipage.html`, Docbake la
   calcula para cada página, por ejemplo `../`.

`logo`
:  La ruta al logotipo, relativa a la raíz de salida. Docbake no la establece si
   el documento no tiene logotipo. Consulta la sección [Logotipo del
   tema](#logo).

`theme`
:  Los parámetros del tema, por ejemplo `theme.fonts.sans`. Consulta la sección
   [Archivo de parámetros del tema](#theme-yaml).

`labels`
:  Las etiquetas del idioma del documento, por ejemplo `labels.search`. Consulta
   la sección [Etiquetas](#theme-labels).

`live_update`
:  Un elemento `<script>` que vuelve a cargar la página después de cada
   generación. Solo lo establece el comando `serve`. En todos los demás comandos
   es una cadena vacía. Imprímelo justo antes de la etiqueta `</body>`.

`lang_code`
:  El código de idioma del documento, por ejemplo `es` para `es-ES`. Docbake
   solo lo establece cuando genera un [conjunto de
   idiomas](formats.md#formats-language-set).

`languages`
:  Una lista de mapas, uno por cada idioma del [conjunto de
   idiomas](formats.md#formats-language-set), en el orden de los archivos raíz.
   Docbake solo la establece cuando genera un conjunto de idiomas. Cada mapa
   tiene estas claves:

   - `code` -- el código de idioma, por ejemplo `es`.
   - `tag` -- el parámetro del documento `lang` de ese idioma, por ejemplo
     `es-ES`.
   - `label` -- el código de idioma en mayúsculas, por ejemplo `ES`.
   - `href` -- el enlace relativo desde la página actual hasta la misma página
     en ese idioma. Si ese idioma no tiene una página con la misma ruta, el
     enlace lleva a su primera página.
   - `current` -- `true` para el idioma de la página actual.
   - `exact` -- `true` si ese idioma tiene una página con la misma ruta.

`template-multipage.html` recibe además estas variables:

`page_title`
:  El título de la página actual.

`toc`
:  El árbol de todas las páginas, como una secuencia de elementos `<li>` sin el
   elemento `<ul>` que los rodea. El elemento de la página actual tiene la clase
   `current`.

`toc_expanded`
:  El árbol de todas las páginas como un elemento `<ul>`. Debajo de cada página
   contiene los encabezados de esa página.

`toc_page`
:  Los encabezados de la página actual como un elemento `<ul>`, sin el título de
   la página. Es una cadena vacía si la página no tiene otros encabezados.

`root_href`
:  El enlace relativo desde la página actual hasta la primera página del sitio.

`breadcrumbs`
:  Una lista de mapas con las claves `href` y `title`: las páginas superiores de
   la página actual y, después, la página actual. El valor `href` del último
   elemento está vacío.

`prev`, `next`, `up`
:  La página anterior, la página siguiente y la página superior. Cada una es un
   mapa con las claves `href` y `title`. Docbake no establece una variable si no
   existe la página correspondiente.

### Plantilla PDF {#pdf-template}

Los formatos de salida `pdf` y `typst` usan `template.typ`. Tera renderiza esta
plantilla y el resultado es un archivo Typst. Para el formato de salida `pdf`,
Docbake compila después este archivo con `typst compile`.

La plantilla recibe las variables de los metadatos iniciales de las plantillas
HTML (`title`, `subtitle`, `date`, `author`, `version`, `front_matter` y tus
propios parámetros del documento). También recibe estas variables:

`body`
:  El cuerpo del documento como marcado Typst.

`lang`
:  La parte del parámetro del documento `lang` anterior al primer guion, por
   ejemplo `en` para `en-US`. El valor predeterminado es `en`.

`region`
:  La parte del parámetro del documento `lang` posterior al primer guion, por
   ejemplo `US` para `en-US`. Docbake no la establece si `lang` no tiene guion.

`asset_prefix`
:  Una cadena vacía.

`logo`
:  La ruta al logotipo, relativa al directorio del archivo Typst. Docbake no la
   establece si el documento no tiene logotipo. Consulta la sección [Logotipo
   del tema](#logo).

`theme`
:  Los parámetros del tema, por ejemplo `theme.fonts.serif`. Consulta la sección
   [Archivo de parámetros del tema](#theme-yaml).

`labels`
:  Las etiquetas del idioma del documento, por ejemplo `labels.contents`.
   Consulta la sección [Etiquetas](#theme-labels).

El cuerpo del documento llama a funciones que la plantilla debe definir. Si el
documento usa un elemento y la plantilla no define su función, `typst compile`
se detiene con el mensaje de error `unknown variable`.

Table: Funciones Typst que define la plantilla {#pdf-template-functions}

| Función                                    | Elemento                                                           |
| ------------------------------------------ | ------------------------------------------------------------------ |
| `code(body, lang: none, start-line: none)` | Bloque de código                                                   |
| `inline-code(body)`                        | Fragmento de código en línea                                       |
| `data-table(has-header: true, ..args)`     | Tabla. `args` son los argumentos de `table`                        |
| `admonition(kind, title, body)`            | Aviso                                                              |
| `task-checkbox(checked)`                   | Casilla de un elemento de una lista de tareas                      |
| `task-bullet()`                            | Viñeta de un elemento normal de una lista de tareas                |
| `thematic-break()`                         | Separador temático                                                 |
| `inline-image(..args)`                     | Imagen en una línea de texto. `args` son los argumentos de `image` |

El argumento `kind` de `admonition` es una cadena. El argumento `title` es
contenido y puede contener marcado en línea, enlaces y notas al pie. No uses
métodos de cadenas en `title`, por ejemplo `title.len()` o `title.split()`.

Un parámetro del documento en una cadena Typst necesita escapar los caracteres
`\` y `"`. El filtro `typst_string` del ejemplo siguiente los escapa. El filtro
también convierte un número en texto. En el marcado Typst, coloca el valor en
una cadena, por ejemplo `[Version #"{{ version | typst_string }}"]`.

El filtro `typst_date` convierte una fecha `YYYY-MM-DD` en una expresión
`datetime` de Typst. Para todos los demás valores, devuelve `auto`. Úsalo para
la fecha del documento, por ejemplo `#set document(date: {{ date | typst_date
}})`.

~~~typst {.as-code}
#set page(paper: "a4", margin: 2cm)
#set text(lang: "{{ lang | default(value="en") }}", size: 11pt)

// Functions that the document body calls.
#let code(body, lang: none, start-line: none) = block(
  width: 100%, fill: luma(240), inset: 8pt,
  raw(body, block: true, lang: lang),
)
#let inline-code(body) = raw(body)
#let data-table(has-header: true, ..args) = table(..args)
#let admonition(kind, title, body) = block(
  width: 100%, stroke: (left: 2pt), inset: 8pt,
  [*#title* \ #body],
)
#let task-checkbox(checked) = if checked { "[x] " } else { "[ ] " }
#let task-bullet() = sym.bullet
#let thematic-break() = line(length: 100%)
#let inline-image(..args) = box(height: 1em, image(..args))

{% if title %}
#align(center, text(size: 22pt, weight: "bold",
  "{{ title | typst_string }}"))
{% endif %}
{% if author %}
#align(center, text(size: 12pt,
  "{{ author | typst_string }}"))
{% endif %}

{{ body | safe }}
~~~

El archivo `template.typ` del tema integrado tiene más partes: las fuentes, los
colores, la cabecera y el pie de página, la portada y el índice. Para crear tu
propio diseño, parte de este archivo.

Para la salida PDF, Docbake ejecuta `typst compile` con `--font-path`
establecido en el directorio `fonts/` del tema. Consulta la sección [Fuentes en
cada formato de salida](themes.md#theme-fonts) del capítulo «Temas».

## CSS y resaltado de sintaxis {#custom-themes-css}

Si el directorio del tema tiene un archivo `style.css`, Docbake proporciona su
contenido a las plantillas HTML en la variable `style`. Este archivo es el
código de hojas de estilo en cascada (CSS) del tema. Una plantilla lo coloca en
un elemento `<style>`:

~~~html
<style>{{ style | safe }}</style>
~~~

Docbake no renderiza `style.css` con Tera. Para usar un parámetro del tema en
CSS, establece una propiedad personalizada de CSS en la plantilla. Consulta el
ejemplo en la sección [La variable `theme`](#theme-yaml-variable).

Para los modos de color, las plantillas del tema integrado establecen el
atributo `data-theme` del elemento `<html>` en `light` o `dark`. La regla
`:root` de `style.css` contiene los colores claros y la regla
`:root[data-theme="dark"]` contiene los colores oscuros. Consulta la sección
[Modos de color](themes.md#themes-color-modes) del capítulo «Temas».

### Clases en el cuerpo del documento {#custom-themes-css-classes}

El código HTML de la variable `body` usa estas clases:

- `admonition` y el tipo de aviso, por ejemplo `admonition note`, en el elemento
  `<div>` de un aviso. El título de un aviso tiene la clase `admonition-title`.
  Un aviso sin encabezado recibe el título predeterminado de su tipo.
- `listing` en el elemento `<figure>` de un bloque de código con título.
- `table-wrap` en el elemento `<div>` que rodea cada tabla. El tema integrado
  permite desplazar horizontalmente una tabla ancha en este elemento.
- `language-<name>` en el elemento `<code>` de un bloque de código, por ejemplo
  `language-python`.
- `line-numbers` en el elemento `<pre>` de un bloque de código con números de
  línea. Cada línea es un elemento `<span>` con la clase `code-line`.
- `inline-image` en una imagen en una línea de texto.
- `mermaid` en el elemento `<pre>` de un diagrama de Mermaid que renderiza el
  navegador. Cuando el parámetro de tema `mermaid` tiene el valor `svg`, Docbake
  escribe un elemento `<svg>` en lugar del elemento `<pre>`. Consulta la sección
  [Diagramas de Mermaid](themes.md#themes-mermaid) del capítulo «Temas». Para
  usar `--theme-set mermaid=svg` con un tema personalizado, el archivo
  `theme.yaml` del tema debe tener el parámetro `mermaid`.
- `diagram-light` y `diagram-dark` en los elementos `<div>` que rodean las dos
  copias de un diagrama, cuando el parámetro de tema `diagram-variants` tiene el
  valor `both`. Un diagrama con una sola copia no tiene estos elementos. La
  plantilla debe ocultar uno de los dos elementos, como hace el segundo elemento
  `<style>` de las plantillas integradas. Consulta la sección [Variantes de
  diagramas](themes.md#themes-diagram-variants) del capítulo «Temas». Para usar
  `--theme-set diagram-variants=both` con un tema personalizado, el archivo
  `theme.yaml` del tema debe tener el parámetro `diagram-variants`.
- `footnotes` en el elemento `<div>` con las notas al pie, `footnote-ref` en un
  enlace a una nota al pie y `footnote-backref` en el enlace de vuelta al texto.
  Cuando el parámetro de tema `footnotes` tiene el valor `sidenotes`, Docbake
  escribe el texto de algunas notas al pie después de sus referencias. El texto
  está en un elemento `<span>` con la clase `footnote-body` y el atributo
  `hidden`. Consulta la sección [Notas al pie](themes.md#themes-footnotes) del
  capítulo «Temas». Para usar `--theme-set footnotes=sidenotes` con un tema
  personalizado, el archivo `theme.yaml` del tema debe tener el parámetro
  `footnotes`.

### Resaltado de sintaxis {#custom-themes-highlighting}

En la salida HTML, Docbake resalta cada bloque de código que tiene un lenguaje.
Cada token de sintaxis es un elemento `<span>` con clases `hl-`, una clase por
cada parte del nombre de ámbito del token. Por ejemplo, el ámbito
`string.quoted.double` proporciona las clases `hl-string hl-quoted hl-double`.
Las clases de un token de código Rust terminan con `hl-rust`.

La hoja de estilos del tema establece los colores de estas clases. El tema
integrado usa reglas de esta forma:

~~~css
pre code .hl-comment { color: var(--hl-comment); }
pre code .hl-string  { color: var(--hl-string); }
~~~

## Recursos estáticos {#custom-themes-assets}

Docbake copia el directorio `assets/` del tema a `assets/` en el directorio de
salida. Lo hace para los formatos de salida `page`, `site` y `typst`, y para el
comando `serve`. Para el formato de salida `pdf`, Docbake copia el directorio a
un directorio de generación temporal y Typst lee los archivos desde allí.

Una plantilla hace referencia a estos archivos con una ruta relativa a la raíz
de salida. Coloca la variable `asset_prefix` antes de la ruta:

~~~html
<img src="{{ asset_prefix }}assets/banner.svg" alt="" />
~~~

Para los demás archivos del directorio de salida, consulta la sección [Archivos
del documento y archivos del tema](formats.md#formats-html-files) del capítulo
«Formatos de salida».

## Logotipo del tema {#logo}

El logotipo del tema es el primer archivo de esta lista que se encuentra en el
directorio `assets/` del tema:

1. `logo.svg`
2. `logo.png`
3. `logo.jpg`
4. `logo.jpeg`

El logotipo del tema es opcional. El tema integrado no tiene logotipo.

El parámetro del documento `logo` establece el logotipo de un documento, y este
logotipo sustituye al del tema. Consulta la sección
[Logotipo](../document.md#document-logo) del capítulo «Estructura del
documento».

Las plantillas reciben la ruta al logotipo en la variable `logo`. La ruta es
relativa a la raíz de salida: `assets/logo.svg` para un logotipo del tema y una
ruta bajo `static/` para un logotipo del documento. Si el documento no tiene
logotipo, Docbake no establece la variable `logo`. Por este motivo, una
plantilla solo muestra el logotipo cuando la variable tiene un valor:

~~~html
{% if logo %}
<img src="{{ asset_prefix }}{{ logo }}" alt="logo" />
{% endif %}
~~~

La salida DOCX coloca el logotipo en la portada y en la cabecera de página. La
sección `logo` de `docx.yaml` establece la altura del logotipo en estas dos
ubicaciones.

## Estilos DOCX {#docx-styles}

La salida DOCX no usa ninguna plantilla. El archivo `docx.yaml` establece la
página, las fuentes, los colores y los estilos del archivo DOCX. El formato de
salida `docx` y el comando `publish gdoc` usan el mismo archivo.

Docbake renderiza `docx.yaml` con Tera y la variable `theme` antes de leer el
archivo, por lo que este puede usar parámetros del tema:

~~~yaml
fonts:
  body: "{{ theme.fonts.sans }}"
~~~

El tema integrado también tiene filtros `replace` en estas líneas. Estos escapan
`\` y `"` en una cadena YAML entre comillas dobles.

### Secciones del archivo {#docx-styles-sections}

`page`
:  El tamaño del papel y los márgenes de página. `size` es `a4` o `letter`.
   `margins` tiene las claves `top`, `bottom`, `left`, `right`, `header` y
   `footer`. Los valores de `header` y `footer` son distancias desde el borde de
   la página.

`logo`
:  La altura del logotipo en la portada (`title_height`) y en la cabecera de
   página (`header_height`). El ancho mantiene la proporción de la imagen.

`fonts`
:  Un mapa de funciones de fuente a nombres de fuente. La función `body` es
   necesaria. El tema integrado tiene las funciones `body`, `heading` y `mono`.
   Un estilo selecciona una fuente mediante el nombre de una función.

`colors`
:  Un mapa de nombres de color a valores de color. Las demás secciones pueden
   usar estos nombres.

`table`
:  Los márgenes de las celdas (`cell_margins`), el borde de las celdas
   (`border`) y el color de relleno de la fila de encabezado (`header`).

`lists`
:  La sangría de cada nivel de lista (`indent`) y la sangría francesa del
   marcador (`hanging`). `BulletList` contiene los caracteres de viñeta de los
   seis niveles de lista. `OrderedList` contiene los formatos de numeración de
   los seis niveles de lista: `decimal`, `lower_letter`, `upper_letter`,
   `lower_roman` o `upper_roman`. `TaskList` contiene los caracteres para una
   casilla marcada y una sin marcar.

`styles`
:  Los estilos de párrafo y de carácter. Cada clave es el ID de un estilo del
   archivo DOCX.

Estas reglas se aplican a los valores:

- Una longitud tiene una unidad: `pt`, `cm`, `mm`, `in` o `tw` (twips, 1 pt = 20
  tw).
- El tamaño de fuente, el ancho de borde y el espacio del borde usan `pt`.
- `line` sin unidad es un múltiplo de la altura de línea sencilla. `line` con
  una unidad es una altura de línea exacta.
- Un color es un nombre de `colors` o seis dígitos hexadecimales (`RRGGBB`). Pon
  entre comillas un valor que solo tenga dígitos, por ejemplo `"333333"`.

### Estilos {#docx-styles-styles}

Un estilo tiene estas propiedades. Todas son opcionales.

- `based_on` -- el ID del estilo superior. El estilo recibe las propiedades del
  estilo superior que no establece por sí mismo.
- `font` -- una función de fuente de `fonts`.
- `size`, `bold`, `italic`, `underline`, `superscript`, `color` -- el formato
  del texto.
- `align` -- `left`, `center`, `right` o `justify`.
- `before`, `after`, `line` -- el espacio antes y después del párrafo y el
  interlineado.
- `indent` -- la sangría izquierda. También reduce el ancho que puede tener una
  imagen en un párrafo con este estilo.
- `fill` -- el color de fondo.
- `border`, `border_top`, `border_bottom` -- bordes con las claves `width`,
  `color` y `space`.
- `keep_next`, `hyphenate`, `char_spacing`, `kern`, `proofing`, `snap_to_grid`,
  `contextual_spacing` -- ajustes tipográficos del procesador de textos.

Por ejemplo, el primer nivel de encabezado del tema integrado:

~~~yaml
  Heading1:
    based_on: Normal
    font: heading
    size: 28pt
    bold: true
    color: accent
    align: left
    before: 18pt
    after: 6pt
    line: 1
    keep_next: true
    border_bottom: {width: 0.5pt, color: accent, space: 1pt}
~~~

El archivo debe definir cada estilo que usa Docbake:

- Texto del documento: `Normal`. Este estilo no puede tener una propiedad
  `based_on`.
- Portada: `Title`, `Subtitle`, `DocumentAuthor`, `DocumentDate`,
  `DocumentVersion`.
- Índice: `TOC1`, `TOC2`, `TOC3`. El número es el nivel de encabezado.
- Cabecera y pie de página: `Header`, `Footer`.
- Encabezados: de `Heading1` a `Heading6`.
- Bloques de texto: `Quote`, `ThematicBreak`, `InlineCode`, `CodeBlock`,
  `Caption`.
- Listas: `ListParagraph`, `DefinitionTerm`, `DefinitionBody`.
- Tablas e imágenes: `TableCell`, `TableHeader`, `ImageBlock`, `DiagramError`.
- Avisos: un estilo de encabezado y otro de cuerpo para cada tipo de aviso, por
  ejemplo `AdmonitionNoteHeader` y `AdmonitionNoteBody`.
- Enlaces y notas al pie: `Hyperlink`, `FootnoteReference`, `FootnoteText`.

`InlineCode`, `Hyperlink` y `FootnoteReference` son estilos de carácter. No
pueden tener propiedades de párrafo como `align` o `indent`. El archivo puede
definir más estilos, por ejemplo un estilo base para un grupo de estilos.

Si el archivo no es correcto, la generación se detiene. El mensaje de error
indica la ruta de la clave, por ejemplo:

~~~
styles.Footer.color: unknown colour 'acent'
styles: missing style 'Quote'
~~~

### Estilos y ancho de las imágenes {#docx-styles-images}

El estilo de párrafo de una imagen establece el ancho que puede tener: el ancho
de texto de la página menos la sangría izquierda del estilo. Si el estilo no
establece ninguna sangría, se aplica la sangría de su estilo base (`based_on`).
Una imagen recibe el estilo de su párrafo:

- `ImageBlock` -- una imagen sola en un párrafo y un diagrama.
- `Normal` -- una imagen en una línea de texto.
- `Quote`, `DefinitionBody` o el estilo de cuerpo del aviso -- una imagen en una
  cita en bloque, en una definición o en un aviso. El más cercano de estos
  bloques que rodea la imagen establece el estilo.
- De `Heading1` a `Heading6`, `DefinitionTerm`, `Caption` -- una imagen en un
  encabezado, en un término o en un título.

En un elemento de lista, el ancho es el ancho de texto menos la sangría del
nivel de lista. Un diagrama y una imagen con título en un elemento de lista usan
el ancho de `ImageBlock`. En una celda de tabla, el ancho es el ancho de la
celda menos los márgenes izquierdo y derecho de la celda. El ancho de una celda
combinada es la suma de los anchos de sus columnas.

## Temas de diagramas {#diagram-themes}

Docbake aplica los archivos `theme.puml`, `theme.mmd` y `theme.d2` a cada
diagrama del tipo correspondiente. Como resultado, todos los diagramas del
documento reciben las mismas fuentes, colores y estilos.

Docbake primero renderiza cada archivo con Tera y la variable `theme`. Después
elimina las líneas vacías y las líneas de comentarios: las líneas que empiezan
por `'`, por `#` o por `%%`. Conserva una línea que empieza por `%%{`, porque se
trata de una directiva de Mermaid. El texto que empieza por `{{`, `{%` o `{#` es
sintaxis de Tera, incluso en una línea de comentario.

Docbake prepara los tres archivos para cada generación HTML, PDF y DOCX, incluso
cuando el documento no tiene diagramas. Un error de Tera en uno de estos
archivos detiene la generación.

La clave de un diagrama en la caché de artefactos es el código fuente del
diagrama junto con el tema. Por este motivo, Docbake vuelve a renderizar un
diagrama cuando un valor de `--theme-set` cambia su tema. Consulta la sección
[Caché de artefactos](cli.md#cache) del capítulo «Línea de comandos».

### Modo oscuro {#diagram-themes-dark}

Con `--theme-set diagram-variants=both`, la salida HTML tiene una segunda copia
de cada diagrama para el modo oscuro. Para esta copia, Docbake usa
`theme.dark.puml`, `theme.dark.mmd` y `theme.dark.d2` en lugar de `theme.puml`,
`theme.mmd` y `theme.d2`. Las reglas para Tera y para las líneas de comentarios
son las mismas. Docbake solo lee los archivos oscuros para la salida HTML con
este parámetro de tema.

Si falta un archivo oscuro o solo contiene comentarios, los diagramas de ese
tipo solo tienen la copia clara. Docbake no usa el archivo claro en su lugar.

La copia oscura está directamente sobre el fondo de la página. Establece un
fondo transparente y texto claro en cada archivo oscuro, como hace el tema
integrado. Un diagrama de Draw.io no necesita ningún archivo: Draw.io selecciona
los colores oscuros.

Si un diagrama tiene dos copias, Docbake añade el prefijo `light-` o `dark-` a
cada valor de `id` del SVG.

### Fuentes y tamaño del texto {#diagram-themes-fonts}

PlantUML y Mermaid CLI (`mmdc`) miden el texto con las fuentes instaladas en el
ordenador. Si las fuentes del tema no están instaladas, la herramienta calcula
los tamaños de los cuadros con otra fuente. Las salidas HTML y PDF muestran
entonces el texto con la fuente del tema, y el texto puede ser más ancho que su
cuadro. Para evitar este problema, instala las fuentes en el ordenador que
genera el documento. Consulta la sección [Fuentes para
diagramas](../install.md#diagram-fonts) del capítulo «Instalación».

En la salida HTML, el navegador renderiza los diagramas de Mermaid con las
fuentes de la página. Con `--theme-set mermaid=svg`, `mmdc` los renderiza con
las fuentes instaladas. La salida DOCX recibe imágenes PNG, que la herramienta
de diagramas crea con las fuentes instaladas.

### PlantUML {#diagram-themes-plantuml}

Docbake inserta el contenido de `theme.puml` en cada diagrama de PlantUML justo
después de la primera línea (la línea `@start...`). El tema integrado establece
la fuente sin serifas y la fuente monoespaciada del conjunto de fuentes:

~~~
skinparam defaultFontName "{{ theme.fonts.sans }}"
skinparam defaultMonospacedFontName "{{ theme.fonts.mono }}"
~~~

PlantUML lee como valor todo el texto entre la primera y la última comilla de
una línea `skinparam`. Un nombre de fuente no necesita caracteres de escape.

### Mermaid {#diagram-themes-mermaid}

Docbake inserta el contenido de `theme.mmd` antes del código fuente de cada
diagrama de Mermaid. Si el código fuente empieza por metadatos iniciales YAML
(entre dos líneas `---`), Docbake inserta el contenido después de los metadatos
iniciales. Normalmente este contenido es una directiva `%%{init:
...}%%`. Esta directiva establece la fuente sin serifas del conjunto de fuentes:

~~~
%%{init: {"theme": "base", "themeVariables": {"fontFamily": "{{ theme.fonts.sans }}"}}}%%
~~~

El tema integrado también tiene filtros `replace` en esta línea. Estos escapan
`\` y `"` en la cadena JSON.

Si un diagrama contiene su propia directiva `%%{init`, o la clave `config` en
sus metadatos iniciales, Docbake no aplica el tema a ese diagrama. En ese caso,
se aplica la configuración del diagrama. Docbake tampoco aplica el tema a un
diagrama cuyos metadatos iniciales tienen sangría.

El renderizador de Mermaid integrado en Docbake ignora el tema. Docbake lo usa
cuando `mmdc` no está en `PATH` o falla.

### D2 {#diagram-themes-d2}

Docbake inserta el contenido de `theme.d2` antes del código fuente de cada
diagrama de D2. D2 tiene su propio sistema de temas. Consulta la [documentación
de D2](https://d2lang.com/tour/themes). El archivo `theme.d2` del tema integrado
solo contiene comentarios, por lo que los diagramas de D2 no reciben ningún
tema. El archivo `theme.dark.d2` del tema integrado selecciona un tema oscuro de
D2.

## Temas relacionados {#custom-themes-related}

- [Temas](themes.md) -- selección de temas, parámetros del tema y fuentes en
  cada formato de salida.
- [Formatos de salida](formats.md) -- los archivos que escribe cada formato de
  salida.
- [Diagramas](../markdown/diagrams.md) -- los tipos de diagramas y sus
  herramientas.
- [Estructura del documento](../document.md#document-parameters) -- los
  parámetros del documento que reciben las plantillas como variables.
- [Referencia de comandos](reference.md#ref-init-theme) -- el texto de ayuda del
  comando `init-theme`.
