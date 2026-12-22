---
lang: es-ES
source: ../../en/builder/reference.md 00fd17eed509b34b9cdb06d3a0362dec87a9aa2e
---
# Referencia de comandos {#command-reference}

Este capítulo es de consulta. Para cada comando de `docbake`, proporciona la
línea de uso, los argumentos y las opciones. También describe los comandos de
depuración, el código de salida, los flujos de salida y las variables de
entorno.

Para las tareas, consulta el capítulo [Línea de comandos](cli.md).

Cada línea de uso de este capítulo es la que imprime la opción `-h` del comando.
La opción `-h` imprime un texto de ayuda breve y la opción `--help` imprime un
texto más extenso. Docbake ajusta el texto de ayuda al ancho de la terminal,
hasta un máximo de 100 columnas. Docbake no ajusta las líneas de uso.

## docbake {#ref-docbake}

La primera parte de la salida de `docbake -h` enumera los comandos:

~~~
$ docbake -h
Produce single-page HTML, multi-page HTML, PDF, or DOCX from markdown

Usage: docbake [OPTIONS] <COMMAND>

Commands:
  build       Build a document in the specified format
  dump        Dump the document include-graph for a markdown file
  meta        Read a metadata value from the document's YAML front matter
  parse       Dump the parsed AST for a markdown file
  serve       Serve a document with live-reload on file changes
  watch       Watch source files and rebuild on changes
  check       Validate the document: check all links and render all diagrams
  fmt         Format markdown files in place
  translate   Translate a document into another language
  init-theme  Export the selected theme to a directory for customisation
  publish     Publish a document to an external platform
  auth        Manage authentication credentials for external platforms
  help        Print this message or the help of the given subcommand(s)
~~~

El comando `help` imprime la ayuda completa de un comando: `docbake help build`
y `docbake build --help` imprimen el mismo texto.

Cada comando acepta las opciones globales, antes o después del nombre del
comando:

`-t <THEME>`, `--theme <THEME>`
:  El nombre de un tema integrado o la ruta de un directorio de tema. Docbake
   busca primero un tema integrado con este nombre. Un valor con `./` o con una
   `/` final es siempre una ruta. Por defecto se usa el tema integrado, que se
   llama `default` en Docbake 0.3.0 y versiones posteriores. Consulta la sección
   [Seleccionar un tema](themes.md#themes-select).

`--theme-set <KEY=VALUE>`
:  Establece un parámetro del tema. Puedes indicar esta opción más de una vez.
   Consulta la sección [Establecer los parámetros del
   tema](themes.md#theme-parameters). Docbake 0.3.0 y las versiones posteriores
   disponen de esta opción.

`--cache <CACHE>`
:  El directorio de la caché de artefactos. Consulta la sección [Caché de
   artefactos](cli.md#cache) del capítulo «Línea de comandos».

`--no-cache`
:  Desactiva la caché de artefactos.

`--debug-dump`
:  Imprime mensajes de progreso en `stderr`. Consulta la sección [Mensajes de
   progreso](#ref-debugging-flag).

`-h`, `--help`
:  Imprime el texto de ayuda.

`-V`, `--version`
:  Imprime la versión. Solo `docbake` sin un comando acepta esta opción.

Cada comando carga primero el tema. Un error en `-t` o `--theme-set` también
detiene los comandos que no utilizan el tema, por ejemplo `fmt` y `meta`.

## docbake build {#ref-build}

Genera el documento en un formato de salida. Consulta la sección [Generar un
documento](cli.md#build) del capítulo «Línea de comandos» y el capítulo
[Formatos de salida](formats.md).

~~~text
Usage: docbake build [OPTIONS] --format <FORMAT> --input <INPUT>... --output <OUTPUT>
~~~

`-f <FORMAT>`, `--format <FORMAT>`
:  Obligatoria. El formato de salida: `page`, `site`, `pdf`, `typst`, `markdown`
   o `docx`. La opción también acepta los nombres `html` para `page`,
   `html-multi` para `site` y `docx-gdoc` para `docx`.

`-i <INPUT>...`, `--input <INPUT>...`
:  Obligatoria. El archivo raíz. Para `page` y `site`, puedes indicar más de un
   archivo raíz, uno por cada idioma. Consulta la sección [Conjunto de
   idiomas](formats.md#formats-language-set) del capítulo «Formatos de salida».

`-o <OUTPUT>`, `--output <OUTPUT>`
:  Obligatoria. El archivo o directorio de salida. Consulta la sección
   [Seleccionar la ruta de salida](cli.md#cli-output-path) del capítulo «Línea
   de comandos».

`-b <BASE>`, `--base <BASE>`
:  El directorio base. Por defecto es el directorio del archivo raíz. Consulta
   la sección [Directorio base](../document.md#base-dir) del capítulo
   «Estructura del documento».

`--broken-links <BROKEN_LINKS>`
:  La acción para un enlace roto: `warn` o `error`. El valor predeterminado es
   `error`. Consulta la sección [Gestionar enlaces
   rotos](cli.md#cli-broken-links) del capítulo «Línea de comandos».

`--meta <KEY> <VALUE>`
:  Establece un parámetro del documento. La clave acepta notación con puntos.
   Puedes indicar esta opción más de una vez.

`--meta-drop <KEY>`
:  Elimina un parámetro del documento antes de que Docbake aplique `--meta`. La
   clave acepta notación con puntos. Puedes indicar esta opción más de una vez.

`--meta-file <PATH>`
:  Combina las claves de nivel superior de un archivo YAML con los metadatos
   iniciales. Solo puedes indicar esta opción una vez.

Para las tres opciones `--meta`, consulta la sección [Sobrescribir parámetros
del documento](cli.md#metadata-overrides) del capítulo «Línea de comandos». Si
hay más de un archivo raíz, las tres opciones se aplican a cada archivo raíz.

## docbake serve {#ref-serve}

Muestra el documento en un navegador y lo genera de nuevo después de cada
cambio. Consulta la sección [Previsualizar un documento (`serve`)](cli.md#serve)
del capítulo «Línea de comandos».

~~~text
Usage: docbake serve [OPTIONS] --format <FORMAT> --input <INPUT>
~~~

El comando acepta las opciones de `build` salvo `-o`, con estas diferencias:

`-f <FORMAT>`, `--format <FORMAT>`
:  Solo `page` y `site`.

`-p <PORT>`, `--port <PORT>`
:  El puerto del servidor. Por defecto es un puerto libre que selecciona
   Docbake.

`--broken-links <BROKEN_LINKS>`
:  El valor predeterminado es `warn`.

## docbake watch {#ref-watch}

Vuelve a generar el documento después de cada cambio en un archivo fuente.
Consulta la sección [Volver a generar tras cada cambio (`watch`)](cli.md#watch)
del capítulo «Línea de comandos».

~~~text
Usage: docbake watch [OPTIONS] --format <FORMAT> --input <INPUT> --output <OUTPUT>
~~~

El comando acepta las opciones de `build`. El valor predeterminado de
`--broken-links` es `warn`.

## docbake check {#ref-check}

Valida los enlaces y los diagramas del documento para un perfil. Consulta la
sección [Validar un documento (`check`)](cli.md#check) del capítulo «Línea de
comandos».

~~~text
Usage: docbake check [OPTIONS] --format <FORMAT> --input <INPUT>
~~~

`-f <FORMAT>`, `--format <FORMAT>`
:  Obligatoria. El perfil: `html`, `pdf`, `docx`, `confluence` o `markdown`.

El comando también acepta `-i` (obligatoria), `-b`, `--meta`, `--meta-drop` y
`--meta-file`, como `build`. No tiene las opciones `-o` ni `--broken-links`.

## docbake fmt {#ref-fmt}

Formatea los archivos Markdown. Consulta la sección [Formatear los archivos
fuente (`fmt`)](cli.md#fmt) del capítulo «Línea de comandos».

~~~text
Usage: docbake fmt [OPTIONS] <PATH>
~~~

`<PATH>`
:  Un archivo Markdown o un directorio que contiene archivos Markdown.

`--check`
:  Imprime las diferencias y no escribe ningún archivo.

## docbake translate {#ref-translate}

Traduce el documento a otro idioma. Consulta el capítulo
[Traducción](translate.md).

~~~text
Usage: docbake translate [OPTIONS] --lang <TAG> <SOURCE-INDEX> <TARGET-DIR>
~~~

`<SOURCE-INDEX>`
:  El archivo raíz del documento de origen.

`<TARGET-DIR>`
:  El directorio para los archivos traducidos.

`--lang <TAG>`
:  Obligatoria. La etiqueta de idioma de destino, por ejemplo `ru-RU`.

`-b <DIR>`, `--base <DIR>`
:  El directorio base. Por defecto es el directorio de `<SOURCE-INDEX>`.

`--translator <NAME>`
:  El traductor del archivo de configuración. Por defecto es el valor de la
   clave `default`.

`--translator-config <FILE>`
:  El archivo de configuración del traductor. Consulta la sección [Configuración
   del traductor](translate.md#translate-config) del capítulo «Traducción».

`--file <PATH>`
:  Procesa solo este archivo de origen. Puedes indicar esta opción más de una
   vez. La ruta es relativa al directorio actual.

`--force`
:  Traduce también los archivos actualizados y los archivos no gestionados.

`--full`
:  Traduce el texto fuente completo sin calcular diferencias.

`--check`
:  Enumera el estado de cada archivo y no traduce nada. Consulta la sección
   [Modo de comprobación](translate.md#translate-check-mode) del capítulo
   «Traducción».

`--touch`
:  Escribe el hash actual del archivo fuente en cada archivo de destino
   desactualizado y no traduce nada. Consulta la sección [Aceptar una traducción
   sin volver a traducir](translate.md#translate-touch) del capítulo
   «Traducción».

## docbake meta {#ref-meta}

Imprime un valor de los metadatos iniciales del archivo raíz. Consulta la
sección [Leer un parámetro del documento (`meta`)](cli.md#meta) del capítulo
«Línea de comandos».

~~~text
Usage: docbake meta [OPTIONS] --input <INPUT> <KEY>
~~~

`-i <INPUT>`, `--input <INPUT>`
:  Obligatoria. El archivo raíz.

`<KEY>`
:  La clave del parámetro del documento. Un punto selecciona una clave en un
   mapa anidado, por ejemplo `confluence.server`.

## docbake init-theme {#ref-init-theme}

Copia el tema seleccionado a un directorio nuevo, donde puedes modificarlo.
Consulta la sección [Crear un tema a partir del tema
integrado](theme-dev.md#custom-themes-start).

~~~text
Usage: docbake init-theme [OPTIONS] <TARGET>
~~~

`<TARGET>`
:  El directorio que se va a crear. El directorio no debe existir.

Sin `-t`, el comando copia el tema integrado. Con `--theme-set KEY=VALUE`, el
archivo `theme.yaml` de la copia tiene este valor como valor predeterminado del
parámetro del tema.

## docbake publish {#ref-publish}

Publica el documento en Confluence o en Google Docs. Consulta el capítulo
[Publicación](publish.md).

~~~text
Usage: docbake publish [OPTIONS] <COMMAND>
~~~

### docbake publish confluence {#ref-publish-confluence}

Publica el documento como una página de Confluence. Consulta la sección
[Confluence](publish.md#confluence) del capítulo «Publicación».

~~~text
Usage: docbake publish confluence [OPTIONS] --input <INPUT>
~~~

El comando acepta `-i` (obligatoria), `-b`, `--broken-links`, `--meta`,
`--meta-drop` y `--meta-file`, como `build`. El valor predeterminado de
`--broken-links` es `error`.

### docbake publish gdoc {#ref-publish-gdoc}

Publica el documento como un documento de Google Docs. Consulta la sección
[Google Docs](publish.md#google-docs) del capítulo «Publicación».

~~~text
Usage: docbake publish gdoc [OPTIONS] --input <INPUT>
~~~

El comando acepta las opciones de `publish confluence` y una opción más:

`--write-id`
:  Después de crear un documento, el comando escribe su ID en los metadatos
   iniciales del archivo raíz.

## docbake auth {#ref-auth}

Almacena las credenciales para los comandos `publish`. Consulta la sección
[Credenciales](publish.md#credentials) del capítulo «Publicación».

~~~text
Usage: docbake auth [OPTIONS] <COMMAND>
~~~

### docbake auth confluence {#ref-auth-confluence}

Almacena un token de Confluence para un servidor: un token de acceso personal
(PAT) para Confluence Server y Data Center, o un token de API para Confluence
Cloud.

~~~text
Usage: docbake auth confluence [OPTIONS] <SERVER> [TOKEN]
~~~

`--email <EMAIL>`
:  El correo electrónico de la cuenta de Atlassian para Confluence Cloud. Con
   esta opción, Docbake utiliza autenticación Basic con el correo electrónico y
   el token. Sin esta opción, Docbake envía el token como un token Bearer y
   elimina el correo electrónico almacenado para el servidor.

`<SERVER>`
:  La URL del servidor de Confluence, por ejemplo
   `https://confluence.example.com`. Para Confluence Cloud, usa la URL del sitio
   con `/wiki`, por ejemplo `https://example.atlassian.net/wiki`. La URL debe
   empezar por `https://`. Si no es así, el comando se detiene con un error y no
   guarda el token.

`[TOKEN]`
:  El token. Sin este argumento, el comando lee el token de `stdin`. Si `stdin`
   es una terminal, el comando muestra una solicitud.

### docbake auth gdoc {#ref-auth-gdoc}

Almacena las credenciales de Google para `publish gdoc`.

~~~text
Usage: docbake auth gdoc [OPTIONS]
~~~

`--service-account <SERVICE_ACCOUNT>`
:  La ruta del archivo de clave JSON de una cuenta de servicio de Google. El
   comando almacena la clave y no abre ningún navegador. Sin esta opción, el
   comando abre un navegador en la página de consentimiento de Google.

## docbake dump {#ref-dump}

Imprime el grafo de inclusiones del documento. Consulta la sección
[Depuración](#debugging).

~~~text
Usage: docbake dump [OPTIONS] <PATH>
~~~

`<PATH>`
:  El archivo raíz.

`-b <BASE>`, `--base <BASE>`
:  El directorio base, como en `build`.

## docbake parse {#ref-parse}

Imprime el árbol sintáctico de cada archivo del documento. Consulta la sección
[Depuración](#debugging). El comando tiene el argumento y la opción de `dump`.

~~~text
Usage: docbake parse [OPTIONS] <PATH>
~~~

## Depuración {#debugging}

Dos comandos y una opción global muestran cómo Docbake lee un documento. Úsalos
cuando un enlace, un ID de encabezado o un bloque produzca un resultado
incorrecto.

Los ejemplos utilizan el proyecto `handbook` del capítulo [Inicio
rápido](../quick-start.md). En la salida, `/home/jane/handbook` es la ruta del
directorio del proyecto.

### Grafo de inclusiones: dump {#ref-debugging-dump}

El comando `dump` imprime en `stdout` un bloque por cada archivo del documento.
El archivo raíz es `Document[0]`. Un bloque tiene tres listas:

`includes`
:  Cada archivo incluido, con el desplazamiento de sus niveles de encabezado y
   su ruta.

`headings`
:  Cada encabezado del archivo, con su desplazamiento de nivel, su ID y su
   texto.

`rewrites`
:  Cada enlace y cada imagen del archivo, con el destino que Docbake escribe en
   la salida.

~~~
$ docbake dump index.md
Document[0] /home/jane/handbook/index.md
  includes:
    NodeRef(cell:5, id:5) -> Document[1] shift=0 target=/home/jane/handbook/first-day.md
  headings:
    NodeRef(cell:2, id:2) shift=0 id=welcome text=Welcome
  rewrites:
    NodeRef(cell:12, id:12) => #first-day

Document[1] /home/jane/handbook/first-day.md
  includes: none
  headings:
    NodeRef(cell:1, id:1) shift=0 id=first-day text=First day
  rewrites:
    NodeRef(cell:33, id:34) => #welcome
    NodeRef(cell:37, id:38) => #tools
~~~

Usa este comando para encontrar el ID que Docbake asigna a un encabezado. La
salida también muestra el archivo al que hace referencia un bloque de inclusión
o un enlace.

### Árbol sintáctico: parse {#ref-debugging-parse}

El comando `parse` imprime en `stdout` el árbol de sintaxis abstracta (AST) del
archivo raíz y de cada archivo incluido. Cada nodo muestra su tipo, su posición
en el código fuente (`Pos`), sus atributos y sus nodos hijos. El ejemplo muestra
las primeras líneas de la salida.

~~~
$ docbake parse index.md
== Document[0] /home/jane/handbook/index.md ==
Document {
  Ref: NodeRef(cell:0, id:0)
  Pos: None
  Source: []
  HasBlankPreviousLine: false
  Heading {
    Level: 1
    Ref: NodeRef(cell:2, id:2)
    Pos: 73
~~~

Si una tabla o un div delimitado aparece como texto sin formato, usa este
comando para ver cómo Docbake lee el bloque.

Los dos comandos terminan con el código de salida 1 ante cualquier enlace roto.
Esto incluye un enlace en un bloque condicional oculto y un enlace a un ID del
mismo archivo.

### Mensajes de progreso {#ref-debugging-flag}

La opción global `--debug-dump` imprime mensajes de progreso en `stderr`. Los
mensajes indican el archivo raíz, el formato de salida, cada archivo analizado,
cada imagen copiada y cada archivo escrito.

~~~
$ docbake --debug-dump build -f page -i index.md -o out/handbook.html
building index from /home/jane/handbook/index.md as Html
parsing /home/jane/handbook/index.md
parsing /home/jane/handbook/first-day.md
prepared document `index`
wrote out/handbook.html
~~~

Para los formatos de salida `pdf`, `typst` y `docx`, la opción también imprime
advertencias que la generación no muestra sin ella. Un ejemplo es el mensaje de
error de una herramienta de diagramas que falla:

~~~
warning: failed to render PlantUml diagram for Typst: ERROR
4
Syntax Error? (Assumed diagram type: sequence)
~~~

## Código de salida {#ref-exit-status}

`0`
:  El comando se ejecutó correctamente.

`1`
:  El comando encontró un error. Docbake imprime en `stderr` una línea que
   empieza por `Error:`. Algunos ejemplos son un enlace roto, un error de
   diagrama en `check` o `build`, un archivo que `fmt --check` debe modificar y
   un archivo raíz sin metadatos iniciales en `meta`. Otros ejemplos son un
   archivo que `translate` no pudo traducir y un archivo que `translate --check`
   muestra como ausente o desactualizado.

`2`
:  La línea de comandos es incorrecta. Algunos ejemplos son una opción que no
   existe, una opción obligatoria que falta y un valor que la opción no acepta.
   Docbake imprime en `stderr` una línea que empieza por `error:`.

Estos casos tienen el código de salida 0:

- `publish gdoc` cuando falla una herramienta de diagramas. Consulta la sección
  [Generar un documento](cli.md#build) del capítulo «Línea de comandos».
- `check` y `build` cuando un enlace hace referencia a un ID que no existe en el
  mismo archivo. Consulta la sección [Gestionar enlaces
  rotos](cli.md#cli-broken-links) del capítulo «Línea de comandos».
- `meta` cuando la clave no existe.
- `translate` cuando la comprobación de enlaces del documento de destino
  encuentra errores o no se ejecuta. Consulta la sección [Comprobación de
  enlaces del documento de destino](translate.md#translate-link-check) del
  capítulo «Traducción».

Los comandos `serve` y `watch` se ejecutan hasta que los detienes con `Ctrl+C`.

## Flujos de salida {#ref-streams}

Docbake escribe datos en `stdout` y mensajes en `stderr`.

`stdout`
:  El valor que imprime `meta`, la salida de `dump` y `parse`, las diferencias
   de `fmt --check` y la lista de `translate --check`.

`stderr`
:  Todo el demás texto: la línea `check passed`, las líneas `broken link`, las
   líneas `warning:`, las líneas `Error:` y los mensajes de `--debug-dump`. Este
   flujo también recibe los mensajes de `fmt`, `init-theme`, `auth`, `serve`,
   `watch`, `publish` y `translate`, así como la URL que imprime `publish gdoc`.

Por tanto, un script puede leer el valor de `meta` desde `stdout`, pero debe
leer la URL de `publish gdoc` desde `stderr`.

## Variables de entorno {#ref-environment}

Docbake lee estas variables de entorno:

`PATH`
:  Docbake busca en `PATH` las herramientas externas: `typst`, `plantuml`,
   `mmdc`, `d2` y `drawio`. Consulta la sección [Herramientas
   externas](../install.md#external-tools) del capítulo «Instalación». El
   comando `translate` también busca en `PATH` `git`, `sh` para una expresión de
   la forma `$(COMMAND)` y el programa de un traductor agente. Consulta la
   sección [Traductor agente](translate.md#translate-agent) del capítulo
   «Traducción».

`COLUMNS`
:  El ancho del texto de ayuda cuando la salida no es una terminal. El máximo es
   de 100 columnas. Si la variable no está definida, el ancho es de 100
   columnas.

`CONFLUENCE_TOKEN`
:  El token de Confluence para `publish confluence`. Esta variable tiene
   prioridad sobre el token que almacena `auth confluence`.

`CONFLUENCE_EMAIL`
:  El correo electrónico de la cuenta de Atlassian para usar `publish
   confluence` con Confluence Cloud. Cuando Docbake dispone de un correo
   electrónico, utiliza autenticación Basic. Esta variable tiene prioridad sobre
   el correo electrónico que almacena `auth confluence --email`.

`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET`
:  El ID y el secreto del cliente OAuth de Google para `auth gdoc` y `publish
   gdoc`. Estas variables tienen prioridad sobre el archivo de credenciales.

`GOOGLE_APPLICATION_CREDENTIALS`
:  La ruta del archivo de clave de una cuenta de servicio de Google para
   `publish gdoc`. Esta variable tiene prioridad sobre las credenciales de
   Google almacenadas.

`JAVA_TOOL_OPTIONS`
:  Docbake pasa esta variable a PlantUML y añade la opción
   `-Djava.awt.headless=true` a su valor. Usa esta variable para tus opciones de
   Java.

`JAVA_OPTS`
:  Docbake pasa esta variable a PlantUML sin modificarla.

`XDG_CACHE_HOME`, `XDG_CONFIG_HOME`
:  En Linux, estas variables establecen el directorio padre de la caché de
   artefactos, del archivo de credenciales y del archivo de configuración del
   traductor. Docbake ignora cualquier variable que no sea una ruta absoluta.

`ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`
:  El comando `translate` envía las solicitudes de un traductor API a través del
   proxy de la primera variable con una URL válida, en este orden: `ALL_PROXY`,
   `all_proxy`, `HTTPS_PROXY`, `https_proxy`, `HTTP_PROXY`, `http_proxy`.
   Docbake solo admite proxies HTTP. Si la variable seleccionada tiene una URL
   de proxy SOCKS, Docbake se conecta directamente al endpoint. `NO_PROXY`
   enumera los hosts que no usan el proxy. Consulta la sección [Traductor
   API](translate.md#translate-api) del capítulo «Traducción».

Variables de la configuración del traductor
:  El archivo de configuración del traductor puede indicar variables de entorno
   mediante expresiones de la forma `$NAME`. Docbake lee estas variables para el
   traductor seleccionado. Consulta la sección [Sustitución de
   valores](translate.md#translate-substitution) del capítulo «Traducción».

Docbake ignora las variables `CONFLUENCE_TOKEN`, `CONFLUENCE_EMAIL`,
`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET` o
`GOOGLE_APPLICATION_CREDENTIALS` que estén vacías. Para el uso de estas
variables, consulta la sección [Variables de
entorno](publish.md#publishing-credentials-env) del capítulo «Publicación».

## Temas relacionados {#command-reference-related}

- [Línea de comandos](cli.md) -- las tareas que realizas con los comandos.
- [Publicación](publish.md) -- los comandos `publish` y `auth`.
- [Salida reproducible](formats.md#formats-reproducible) -- la salida
  reproducible, la variable `SOURCE_DATE_EPOCH` y el acceso a la red de los
  comandos.
