---
lang: es-ES
source: ../../en/builder/translate.md efcf8ac80cc62a92b5bce2cb3fbcfe013fa38596
---
# Traducción {#translation}

El comando `translate` mantiene sincronizada una copia traducida de un documento
con su fuente. El comando lee el grafo de inclusiones del documento fuente. Para
cada archivo fuente, busca el archivo de destino. Si falta el archivo de destino
o si el archivo fuente ha cambiado desde la última traducción, el comando
ejecuta un traductor. Después, Docbake comprueba el resultado y registra el hash
del archivo fuente en el archivo de destino.

El traductor es uno de los siguientes:

- Una API de completado de chat compatible con OpenAI. Docbake ejecuta el bucle
  de herramientas con el modelo.
- Un agente de línea de comandos, por ejemplo Claude Code. El agente se ejecuta
  en el directorio base y edita el archivo de destino.

La configuración del traductor está en un archivo externo al documento. El
documento solo contiene una referencia al glosario.

Docbake procesa los archivos de uno en uno, en el orden de inclusión. No crea
commits de git. Examina los cambios con `git diff`.

Los ejemplos utilizan un proyecto en el directorio `/home/jane/project`. Los
archivos fuente están en `docs/en` y los archivos traducidos van a `docs/ru`.
Ejecuta los comandos en el directorio del proyecto.

En este capítulo:

- [Traducir un documento](#translate-procedure) -- el procedimiento
- [Comando](#translate-command) -- los argumentos, las opciones y el estado de
  salida
- [Correspondencia de archivos](#translate-file-mapping) -- la ruta de destino y
  el estado de cada archivo
- [Metadatos iniciales de los archivos de destino](#translate-front-matter)
- [Detección de cambios](#translate-change-detection) -- el hash y la versión de
  referencia
- [Glosario](#translate-glossary) -- los términos de la traducción
- [Configuración del traductor](#translate-config)
- [Tarea de traducción](#translate-task) -- el texto que recibe el traductor
- [Traductor API](#translate-api) y [Traductor agente](#translate-agent)
- [Comprobaciones](#translate-checks) de cada archivo traducido
- [Reparación y errores](#translate-repair)
- [Salida de una ejecución](#translate-output)
- [Modo de comprobación](#translate-check-mode) -- la lista de archivos que
  necesitan traducción

## Traducir un documento {#translate-procedure}

1. Escribe el archivo de configuración del traductor. Consulta [Configuración
   del traductor](#translate-config).

2. Opcionalmente, escribe un glosario y añade la clave `glossary` a los
   metadatos iniciales del índice fuente. Consulta
   [Glosario](#translate-glossary).

3. Ejecuta el comando:

   ~~~
   $ docbake translate -b docs --lang ru-RU docs/en/index.md docs/ru
   ~~~

4. Lee la salida. Consulta [Salida de una ejecución](#translate-output). Examina
   los cambios con `git diff`.

5. Compila el documento de destino:

   ~~~
   $ docbake build -f page -b docs -i docs/ru/index.md -o out/ru.html
   ~~~

6. Después de modificar los archivos fuente, repite el paso 3. Docbake solo
   traduce los archivos que faltan o están desactualizados.

Utiliza un directorio base que contenga el directorio fuente y el directorio de
destino. Así, una ruta que comienza por `/` tiene el mismo significado en el
documento fuente y en el documento de destino. La comprobación de enlaces
posterior a la ejecución necesita este directorio base. También lo necesita un
agente que solo edite archivos de su directorio de trabajo.

## Comando {#translate-command}

~~~text
Usage: docbake translate [OPTIONS] --lang <TAG> <SOURCE-INDEX> <TARGET-DIR>
~~~

Argumentos:

`<SOURCE-INDEX>`
:  El archivo Markdown raíz del documento fuente.

`<TARGET-DIR>`
:  El directorio para los archivos traducidos. Docbake lo crea si no existe.
   Docbake lo crea antes de comprobar las rutas de destino. Si la ejecución se
   detiene después con un error, el directorio permanece. Con `--check` o
   `--touch`, Docbake no lo crea.

Opciones:

`--lang <TAG>`
:  Obligatoria. El idioma de destino como etiqueta BCP 47, por ejemplo `ru-RU`.
   Una etiqueta no válida es un error de la línea de comandos:

   ~~~
   $ docbake translate --lang ru_RU docs/en/index.md docs/ru
   error: invalid value 'ru_RU' for '--lang <TAG>': invalid language tag 'ru_RU'

   For more information, try '--help'.
   ~~~

`-b <DIR>`, `--base <DIR>`
:  El directorio base, igual que para `build`. Docbake lo utiliza para las rutas
   que comienzan por `/`. Por defecto es el directorio de `<SOURCE-INDEX>`. Las
   herramientas del traductor API solo leen y buscan archivos en este
   directorio. Un agente se ejecuta en este directorio. Consulta [Directorio
   base](../document.md#base-dir).

`--translator <NAME>`
:  El nombre de un traductor en el archivo de configuración. Por defecto es el
   valor de la clave `default` del archivo de configuración.

`--translator-config <FILE>`
:  El archivo de configuración. Para la ruta predeterminada, consulta
   [Configuración del traductor](#translate-config).

`--file <PATH>`
:  Procesa solo este archivo fuente. Puedes indicar esta opción más de una vez.
   La ruta es relativa al directorio actual. Si la ruta no corresponde a un
   archivo fuente del documento, Docbake se detiene con un error antes de
   traducir ningún archivo. Docbake también se detiene cuando el archivo no
   tiene ruta de destino.

`--force`
:  Traduce los archivos seleccionados también cuando están actualizados. También
   traduce los archivos no gestionados y les añade el campo `source`.

`--full`
:  Traduce a partir del texto fuente actual sin diferencias. El traductor recibe
   la traducción actual solo como referencia terminológica.

`--check`
:  No traduce. Enumera cada archivo con su estado. Consulta [Modo de
   comprobación](#translate-check-mode).

`--touch`
:  No traduce. Escribe el hash actual del archivo fuente en cada archivo de
   destino desactualizado. No puedes usar esta opción con `--check`, `--force`
   ni `--full`. Consulta la sección [Aceptar una traducción sin volver a
   traducir](#translate-touch).

El comando también acepta las [opciones globales](cli.md#cli-global-flags).

Estado de salida:

`0`
:  Ningún archivo ha fallado.

`1`
:  Al menos un archivo ha fallado o la ejecución se ha detenido con un error.
   Con `--check`: al menos un archivo falta o está desactualizado. Con
   `--touch`: al menos un archivo falta o no está gestionado, o la ejecución se
   ha detenido con un error.

`2`
:  La línea de comandos no es válida.

Los errores de enlaces, una comprobación de enlaces que no se haya ejecutado,
las advertencias y los archivos huérfanos no cambian el estado de salida.

## Correspondencia de archivos {#translate-file-mapping}

Docbake lee el grafo de inclusiones de `<SOURCE-INDEX>`. Lee todos los bloques
de inclusión, incluidos los que tienen un atributo `if-format` o `if-variant`.
Cada archivo Markdown del grafo es un archivo fuente. Si el documento incluye un
archivo más de una vez, Docbake lo procesa una sola vez, en su primera
inclusión.

La ruta de destino de un archivo fuente es su ruta relativa al directorio de
`<SOURCE-INDEX>`, añadida a `<TARGET-DIR>`:

~~~text
docs/en/index.md            -> docs/ru/index.md
docs/en/markdown/tables.md  -> docs/ru/markdown/tables.md
~~~

Reglas:

- El destino de una inclusión debe estar en el directorio base. Un destino de
  inclusión fuera del directorio base detiene el comando con un error.
- Un archivo fuente en el directorio base y fuera del directorio de
  `<SOURCE-INDEX>` no tiene ruta de destino. Algunos ejemplos son `../common.md`
  y `/shared/legal.md` cuando `/shared` está en el directorio base. Docbake
  muestra una advertencia y no traduce el archivo. Con `--touch`, Docbake ignora
  el archivo y no muestra ninguna advertencia. Los archivos de destino incluyen
  el mismo archivo.
- Docbake utiliza la ruta resuelta de cada archivo fuente. Un enlace simbólico
  en el directorio fuente a un archivo fuera de este directorio no tiene ruta de
  destino. Un enlace simbólico a un archivo del directorio fuente recibe la ruta
  de destino del archivo al que apunta. Docbake no crea el enlace en el
  directorio de destino, por lo que el índice de destino incluye un nombre que
  no existe. Crea el mismo enlace en el directorio de destino.
- Si la ruta de destino resuelta de un archivo fuente es un archivo fuente del
  documento, Docbake se detiene con un error antes de escribir ningún archivo.
  Un ejemplo es un `<TARGET-DIR>` que sea el directorio de `<SOURCE-INDEX>`. La
  comprobación también detecta un archivo fuente a través de un enlace simbólico
  o de una diferencia entre mayúsculas y minúsculas.
- Docbake no copia imágenes ni otros archivos que no sean Markdown.
- Las rutas de inclusión en los archivos de destino son las mismas que en los
  archivos fuente. El índice de destino incluye los archivos de destino.
- Docbake no cambia los enlaces. Los archivos a los que apunta un enlace o una
  imagen relativos de un archivo fuente deben existir para el archivo de destino
  antes de la ejecución. Esta regla se aplica a todos los archivos que no son
  Markdown, por ejemplo `../assets/cat.svg`. Copia estos archivos en la misma
  posición relativa o utiliza rutas que comiencen por `/`. Consulta
  [Comprobación de archivos enlazados](#translate-linked-files).

Cada archivo fuente tiene uno de estos estados:

`missing`
:  El archivo de destino no existe. Docbake lo crea.

`stale`
:  El archivo de destino tiene un campo `source` y su hash es diferente del hash
   del archivo fuente. Docbake actualiza el archivo de destino.

`current`
:  Los dos hashes son iguales. Docbake omite el archivo. Con `--force`, Docbake
   lo traduce.

`unmanaged`
:  El archivo de destino existe y no tiene campo `source`. Docbake lo omite y
   muestra una advertencia. Con `--force`, Docbake traduce el archivo y añade el
   campo `source`.

Docbake lee el archivo de destino de cada archivo seleccionado antes de traducir
ningún archivo, también en el modo de comprobación. Docbake se detiene con un
error en estas condiciones:

- Docbake no puede leer un archivo de destino. Por ejemplo, la ruta de destino
  es un directorio o el texto no es UTF-8 válido.
- Los metadatos iniciales o el campo `source` de un archivo de destino no son
  válidos.

Una ruta de destino debe ser un archivo regular o no existir. No coloques un
archivo especial, por ejemplo una FIFO, en una ruta de destino: la lectura puede
bloquearse.

Un archivo huérfano es un archivo Markdown en `<TARGET-DIR>` que tiene un campo
`source` y no es el destino de un archivo fuente. La causa es un archivo fuente
que has eliminado o renombrado. Después de procesar los archivos de una
ejecución, Docbake escribe una línea `orphan: <path>` por cada archivo huérfano.
La ruta es relativa al directorio base. Docbake no elimina los archivos
huérfanos. La búsqueda de archivos huérfanos no sigue enlaces simbólicos. Una
línea `orphan:` no es una advertencia.

## Metadatos iniciales de los archivos de destino {#translate-front-matter}

Docbake añade dos campos a los metadatos iniciales de cada archivo de destino:

~~~yaml
lang: ru-RU
source: ../../en/markdown/tables.md 9d5a4e0f1c2b3a4d5e6f708192a3b4c5d6e7f809
~~~

`lang`
:  El valor de `--lang`. En el índice de destino, este campo establece el idioma
   del documento de destino. Consulta [Idioma](../document.md#document-lang).

`source`
:  La ruta del archivo fuente, relativa al directorio del archivo de destino,
   seguida de un espacio y del hash del archivo fuente en la última traducción.
   Docbake divide el valor por el último espacio, por lo que la ruta puede
   contener espacios.

Docbake escribe `lang` y `source`. El traductor solo traduce los valores de
`title`, `subtitle` y `abstract`. Para las demás claves se aplican estas reglas:

- Cuando Docbake crea un archivo de destino, copia todas las demás claves del
  archivo fuente, excepto `confluence`, `google-docs` y `glossary`. Los destinos
  de publicación son diferentes para cada idioma. La ruta de `glossary` es
  relativa al índice fuente.
- Cuando Docbake actualiza un archivo de destino, conserva los valores de todas
  las demás claves del archivo de destino. Por tanto, un cambio posterior de una
  de estas claves en el archivo fuente, por ejemplo `version`, no se traslada al
  archivo de destino. Realiza este cambio en el archivo de destino.

El traductor puede editar todo el archivo de destino, incluidos los metadatos
iniciales. Después de que el traductor termine, Docbake vuelve a crear los
metadatos iniciales según las reglas anteriores. Solo toma un valor traducido
cuando el archivo fuente tiene la clave y el valor de la salida del traductor es
una cadena. Si los metadatos iniciales de la salida del traductor no son YAML
válido o no son un mapa, Docbake no toma ningún valor de ellos y las
comprobaciones dan un error en la línea 1.

Docbake vuelve a escribir los metadatos iniciales de un archivo de destino en
cada actualización. No conserva los comentarios de los metadatos iniciales.

Los metadatos iniciales de un archivo fuente deben comenzar y terminar con una
línea que sea exactamente `---`. La compilación también acepta otras líneas, por
ejemplo `----`. Se aplican estas reglas:

- Si los metadatos iniciales del archivo raíz tienen otras líneas, Docbake se
  detiene antes del primer archivo. Esta comprobación no se ejecuta en el modo
  de comprobación ni con `--touch`.
- Si Docbake traduce otro archivo fuente y sus metadatos iniciales tienen otras
  líneas o no son YAML válido, el archivo falla. La ejecución continúa.
- Un archivo fuente puede tener metadatos iniciales con otras líneas que tampoco
  constituyan un mapa YAML válido. En ese caso, Docbake se detiene con un error
  antes del primer archivo. Esta comprobación también se ejecuta en el modo de
  comprobación.

En una ejecución de traducción, el archivo de destino solo recibe el nuevo hash
después de que la traducción supere las comprobaciones. Con `--touch`, Docbake
escribe el nuevo hash sin traducción y sin comprobaciones. Para el valor de
`source` durante una ejecución, consulta [Reparación y
errores](#translate-repair).

## Detección de cambios {#translate-change-detection}

El hash es el ID de blob de git del archivo fuente: el SHA-1 de `blob
<length>\0<content>`, como 40 dígitos hexadecimales. Docbake lo calcula a partir
de los bytes del archivo. No ejecuta git para ello.

El texto fuente de la última traducción es la versión de referencia. Para
obtenerla, Docbake ejecuta `git cat-file blob -- <hash>` en el directorio del
archivo fuente. Docbake selecciona uno de estos modos para cada archivo:

`create`
:  El archivo de destino no existe.

`update`
:  El hash del archivo de destino es diferente del hash del archivo fuente, el
   repositorio git tiene la versión de referencia y no se ha indicado `--full`.
   El traductor recibe un diff unificado entre la versión de referencia y el
   texto fuente actual.

`full update`
:  Todos los demás casos, por ejemplo `--full`, ausencia de una versión de
   referencia, un archivo actualizado con `--force` o un archivo no gestionado
   con `--force`. El traductor recibe el texto fuente actual y la traducción
   actual, sin diff.

No hay versión de referencia en estas condiciones. La línea `translate:` del
archivo muestra el motivo:

- `git not found` -- git no está en `PATH`.
- `not in a git repository` -- el directorio del archivo fuente no está en un
  repositorio git.
- `the git repository does not contain blob <hash>` -- `git cat-file` termina
  con un estado distinto de 0, por cualquier motivo.
- `the git repository uses the <format> object format` -- el repositorio utiliza
  un formato de objetos distinto de SHA-1.

Estos errores de git hacen que falle el archivo: un programa git que no puede
iniciarse y un repositorio que `git rev-parse` no puede abrir. Una versión de
referencia que no sea UTF-8 válido también hace que falle el archivo.

Después de que una traducción supere las comprobaciones, Docbake ejecuta `git
hash-object -w --no-filters -- <source>` en el directorio del archivo fuente.
Este paso escribe el texto fuente en el repositorio git como un blob. La
siguiente ejecución tendrá así la versión de referencia, incluso cuando el
archivo fuente no esté en un commit. Si este paso falla, Docbake muestra una
advertencia y escribe el archivo de destino.

Git elimina un blob que ningún commit utiliza una vez transcurrido el tiempo de
`gc.pruneExpire`. El valor predeterminado es de dos semanas. Después de ese
plazo, la siguiente ejecución no tiene versión de referencia y realiza una
actualización completa. Incluye los archivos fuente en un commit para conservar
las versiones de referencia.

### Aceptar una traducción sin volver a traducir {#translate-touch}

Algunos cambios de un archivo fuente no necesitan una nueva traducción, por
ejemplo la corrección de una errata. Después de un cambio así, el archivo de
destino está desactualizado. Usa `--touch` para que el archivo de destino pase a
estar actualizado sin traducirlo:

~~~
$ docbake translate -b docs --lang ru-RU --touch --file docs/en/index.md \
    docs/en/index.md docs/ru
touch: en/index.md -> ru/index.md
~~~

Docbake sustituye el hash del campo `source` de cada archivo de destino
desactualizado que se haya seleccionado. Todos los demás bytes del archivo
permanecen iguales. Docbake no cambia los archivos actualizados. No ejecuta el
traductor ni las comprobaciones, y no lee la configuración del traductor.

Sin `--file`, Docbake selecciona todos los archivos fuente. En ese caso, todos
los archivos de destino desactualizados pasan a estar actualizados, también
aquellos cuyos cambios en el archivo fuente no has traducido. Usa `--file` para
seleccionar solo los archivos que no necesitan una nueva traducción.

Después de la interrupción de una ejecución de un agente, un archivo de destino
puede contener texto que Docbake no ha comprobado. Ese archivo puede estar
desactualizado, y `--touch` hace que pase a estar actualizado. En ese caso, la
siguiente ejecución no lo traduce. Examina estos archivos antes de usar
`--touch`. Consulta la sección [Reparación y errores](#translate-repair).

Docbake examina todos los archivos de destino seleccionados antes de cambiar
ningún archivo. Escribe una línea `error:` por cada archivo que cumple una de
estas condiciones:

- El archivo de destino falta o no está gestionado.
- Docbake no puede leer el archivo de destino, o sus metadatos iniciales o su
  campo `source` no son válidos.
- La ruta de destino de un archivo desactualizado es un enlace simbólico.
- El hash del campo `source` de un archivo desactualizado contiene secuencias de
  escape de YAML.

Si hay alguna de estas líneas, Docbake se detiene con el estado de salida 1 y no
cambia ningún archivo.

Como después de una traducción, Docbake escribe el texto fuente en el
repositorio git como un blob. La siguiente ejecución tendrá así la versión de
referencia. Si este paso falla, Docbake muestra una advertencia y escribe el
archivo de destino.

## Glosario {#translate-glossary}

Los metadatos iniciales del índice fuente pueden indicar un archivo de glosario:

~~~yaml
glossary: glossary.md
~~~

La ruta es relativa al índice fuente. Una ruta que comienza por `/` es relativa
al directorio base. El archivo debe estar en el directorio base. Un único
archivo de glosario contiene todos los idiomas de destino.

Docbake solo lee el glosario cuando un archivo seleccionado necesita traducción.
Un error en la clave `glossary` o en el archivo de glosario detiene la ejecución
antes del primer archivo.

Una ejecución con `--check` no lee el glosario ni informa de errores del
glosario.

El glosario es un archivo Markdown con una estructura estricta:

~~~text
Use formal address. Keep product names in English.

:ru-RU
:   Use the quotation marks « » and the dash « — ». Write each heading as a noun
    phrase.

        «Публикация документа»

    Use «хост» for a computer.

:es-ES
:   Use the Spanish of Spain.

# include directive | include directives

The `:::include` block that inserts another file.

:ru-RU

    директива включения
    директивы включения
    !инклюд

# Docbake

The product name.

:*

    Docbake
~~~

El [comando `fmt`](cli.md#fmt) da formato a cada archivo con la extensión `md`.
Asigna esta extensión al archivo de glosario para que `fmt` le dé formato.

Partes del archivo:

Preámbulo
:  Los bloques anteriores al primer bloque de idioma del preámbulo y al primer
   encabezado de entrada. El preámbulo contiene instrucciones para todos los
   idiomas de destino. El traductor recibe el preámbulo en cada tarea, con su
   marcado Markdown. El preámbulo es opcional.

Bloque de idioma del preámbulo
:  Un elemento de una [lista de
   definiciones](../markdown/lists.md#definition-lists). La primera línea del
   elemento es una cabecera de bloque: `:` y una etiqueta de idioma, o `:*` para
   todos los idiomas de destino. La definición contiene las instrucciones para
   ese idioma. Puede tener más de un bloque. Escribe el marcador de definición
   como `:` y tres espacios, como en el ejemplo. Así, un bloque de código dentro
   de la definición tiene una sangría de ocho espacios: cuatro para la
   definición y cuatro para el bloque de código. El traductor recibe la
   definición del bloque seleccionado en cada tarea, después del preámbulo.

Encabezado de entrada
:  Un encabezado de nivel 1 inicia una entrada. El texto del encabezado es el
   término fuente. A continuación pueden aparecer más formas del término fuente,
   cada una después de ` | `. El encabezado es texto plano: Docbake no
   interpreta en él el marcado Markdown.

Nota
:  Los bloques entre el encabezado de entrada y el primer bloque de idioma de la
   entrada. La nota proporciona al traductor el contexto del término, con su
   marcado Markdown. La nota es opcional.

Bloque de idioma de una entrada
:  Una cabecera de bloque en un párrafo de una línea, seguida de una línea vacía
   y de un [bloque de código con sangría](../markdown/code.md#code-indented). La
   cabecera de bloque es `:` y una etiqueta de idioma, o `:*` para todos los
   idiomas de destino. Cada línea del bloque de código tiene una sangría de
   cuatro espacios. Las líneas son texto plano.

Las líneas de un bloque de idioma de una entrada:

- La primera línea es la traducción preferida.
- Cada línea posterior es una forma permitida, por ejemplo una forma flexionada.
- Una línea que comienza por `!` es una traducción prohibida.

Una entrada es una entrada que no debe traducirse cuando la forma preferida o
una forma permitida de su bloque `*` es igual a una forma fuente del encabezado.
En el ejemplo, la entrada `Docbake` es una entrada que no debe traducirse.

Dos entradas pueden tener el mismo término fuente. Utiliza esto para un término
con más de un significado. Escribe una nota en cada entrada.

### Selección del idioma {#translate-glossary-lang}

Docbake busca un bloque en este orden: la etiqueta completa de destino, después
la etiqueta sin su última subetiqueta en cada paso y, por último, `*`. Utiliza
el primer bloque que encuentra. Para `ru-RU`, el orden es `:ru-RU`, `:ru`, `:*`.
Para `zh-Hant-TW`, el orden es `:zh-Hant-TW`, `:zh-Hant`, `:zh`, `:*`. La
comparación no distingue entre mayúsculas y minúsculas.

Docbake utiliza un solo bloque y no combina bloques. La misma regla selecciona
el bloque de idioma del preámbulo. Si una entrada no tiene bloque para el idioma
de destino, la entrada no se aplica a ese idioma.

### Reglas Markdown del glosario {#translate-glossary-markdown}

Se aplican estas reglas:

- Docbake lee el glosario con el analizador Markdown de los documentos y solo
  examina los bloques de nivel superior. Un encabezado o una cabecera de bloque
  dentro de un bloque de código, un elemento de lista, una cita en bloque o un
  div delimitado es texto de ese bloque.
- Docbake lee tanto los encabezados en la forma `#` como los que tienen una
  línea de caracteres `=` o `-` debajo del texto. Una línea de texto seguida
  inmediatamente de una línea `---` es un encabezado de nivel 2 y, por tanto, un
  error. Una línea vacía antes de la línea `---` lo evita.
- El término fuente no incluye una secuencia de cierre de caracteres `#` de un
  encabezado en la forma `#`. Tampoco incluye un bloque `{...}` que el
  analizador Markdown interpreta como bloque de atributos del encabezado. Así,
  `# printf {args}` da el término fuente `printf`. Una barra invertida delante
  de `{` conserva el texto `{...}` y la barra invertida en el término fuente: `#
  x \{args}` da el término fuente `x \{args}`. Docbake no resuelve los escapes
  con barra invertida (consulta la sección «[Coincidencia de
  términos](#translate-term-matching)»). Por tanto, este término solo coincide
  con texto que tenga la misma barra invertida.
- El glosario puede comenzar con [metadatos
  iniciales](../document.md#document-front-matter). Docbake no utiliza sus
  claves. Los metadatos iniciales deben ser un mapa YAML. Una primera línea que
  solo contiene caracteres `-` inicia los metadatos iniciales. Si no hay una
  línea de cierre, los metadatos iniciales abarcan todo el archivo. Entonces el
  glosario no tiene entradas o la ejecución se detiene con un error de metadatos
  iniciales.
- Una línea de un párrafo de nivel superior que comienza por `:` es una cabecera
  de bloque. El comando `fmt` ajusta las líneas de un párrafo. Puede desplazar
  al principio de una línea una palabra que comienza por `:` y tiene más
  caracteres, por ejemplo `:::include`. La siguiente ejecución de `translate` se
  detiene entonces con el error `a block header must be a paragraph of one
  line`. Escribe esa palabra como código en línea.
- Un div delimitado, un bloque de código delimitado o un comentario HTML sin
  cierre en el texto del preámbulo abarca el resto del archivo. En ese caso, el
  resto del archivo es texto del preámbulo: el glosario no tiene entradas y
  Docbake no da ningún error.
- Docbake ignora una marca de orden de bytes al principio del archivo.

### Errores del glosario {#translate-glossary-errors}

Docbake rechaza el glosario con un error que indica el archivo y la línea en
estas condiciones:

- Los metadatos iniciales no son un mapa YAML. Este error solo indica el
  archivo.
- Un encabezado tiene un nivel distinto de 1.
- El término fuente está vacío o una forma está vacía.
- Una forma del encabezado comienza o termina con `|`.
- Un bloque de idioma tiene una etiqueta que no es una etiqueta BCP 47 válida y
  no es `*`.
- Una entrada o el preámbulo tiene dos bloques con la misma etiqueta. Las
  etiquetas que solo se diferencian en mayúsculas y minúsculas son la misma
  etiqueta.
- Un párrafo de nivel superior de más de una línea tiene una línea que comienza
  por `:`. Consulta la sección «[Reglas Markdown del
  glosario](#translate-glossary-markdown)».
- Un bloque de código delimitado aparece inmediatamente después de una cabecera
  de bloque de una entrada. El mensaje es `language block '<tag>' must be an
  indented code block`.
- No hay ningún bloque de código inmediatamente después de una cabecera de
  bloque de una entrada. El mensaje es `language block '<tag>' has no lines`. Un
  bloque de código de diagrama después de una cabecera de bloque también produce
  este mensaje. Un bloque de código de diagrama es un bloque de código
  delimitado con el idioma `mermaid`, `plantuml`, `typst` o `d2`, y sin la clase
  `.as-code`.
- Una línea de un bloque de idioma de una entrada tiene una sangría de más de
  cuatro espacios.
- Un bloque de idioma de una entrada tiene una línea vacía entre dos líneas.
- La primera línea de un bloque de idioma de una entrada comienza por `!`.
- Una forma prohibida está vacía, por ejemplo una línea con solo `!`.
- Una lista de definiciones del preámbulo tiene una cabecera de bloque y también
  un término de lista de definiciones que no es una cabecera de bloque.
- Una cabecera de bloque del preámbulo no tiene una definición propia o tiene
  más de una definición.
- La definición de una cabecera de bloque del preámbulo está vacía.
- El preámbulo tiene una cabecera de bloque en un párrafo.
- Una entrada tiene una cabecera de bloque en una lista de definiciones.
- Hay texto después de un bloque de idioma en la misma entrada o en el
  preámbulo.
- Una entrada no tiene bloque de idioma.

### Coincidencia de términos {#translate-term-matching}

Docbake encuentra un término en el texto con estas reglas:

- Una coincidencia no tiene un carácter de palabra inmediatamente antes ni
  inmediatamente después. Un carácter de palabra es una letra, marca o dígito
  decimal Unicode, o un carácter conector como `_`. Por tanto, `.NET` no
  coincide en `ASP.NET`, y `term` coincide en `long-term`.
- En texto sin espacios entre palabras, por ejemplo chino, japonés o tailandés,
  un término solo coincide entre caracteres que no son caracteres de palabra.
- Si la forma contiene una letra mayúscula, la coincidencia distingue entre
  mayúsculas y minúsculas. En caso contrario, no las distingue.
- Cada secuencia de caracteres de espacio en blanco en una forma coincide con
  uno o más caracteres de espacio en blanco en el texto. Los saltos de línea y
  los espacios de no separación son caracteres de espacio en blanco.

Docbake busca por separado en el texto de cada bloque, por ejemplo un párrafo,
un encabezado, un párrafo de un elemento de lista, una celda de tabla o un
término de definición. Un término no coincide a través de dos bloques. El código
en línea, una etiqueta HTML en línea y un enlace automático dividen el texto de
un bloque. Un término no coincide a través de ellos. Docbake busca en el texto
de los enlaces y en el texto alternativo de las imágenes.

Docbake no busca en estas partes:

- Los bloques de código, incluidos los bloques de código de diagramas, y los
  bloques HTML.
- El código en línea, los enlaces automáticos, los destinos de enlaces y los
  títulos de enlaces e imágenes.
- Los prefijos de leyenda `Table:`, `Figure:` y `Listing:` al principio de un
  párrafo, y las mismas palabras con la primera letra en minúscula. Tampoco el
  bloque de atributos al final de dicho párrafo.
- Las claves de los metadatos iniciales distintas de `title`, `subtitle` y
  `abstract`.

Docbake busca en el texto tal como aparece en el archivo. No resuelve escapes
con barra invertida (`C\#`) ni referencias de caracteres (`&nbsp;`). Las mismas
reglas se aplican a las formas fuente y a las formas de destino.

## Configuración del traductor {#translate-config}

El archivo de configuración predeterminado es `translate.yaml` en el directorio
`docbake` del directorio de configuración del usuario:

Linux
:  `$XDG_CONFIG_HOME/docbake/translate.yaml`. Si la variable no está definida o
   no es una ruta absoluta, la ruta es `~/.config/docbake/translate.yaml`.

macOS
:  `~/Library/Application Support/docbake/translate.yaml`

Windows
:  `%APPDATA%\docbake\translate.yaml`

La opción `--translator-config` selecciona otro archivo.

Docbake solo lee el archivo de configuración cuando al menos un archivo
seleccionado necesita traducción. Lee el archivo una vez, antes del primer
archivo. Una ejecución sin nada que traducir no necesita archivo de
configuración. Un error de configuración detiene la ejecución antes del primer
archivo.

El archivo es YAML:

~~~yaml
default: claude

translators:
  gpt:
    type: api
    endpoint: https://api.openai.com/v1
    model: gpt-5
    api-key: $(gpg --quiet --decrypt ~/.secrets/openai.gpg)
    max-turns: 60
    timeout: 300
    headers:
      X-Project: $DOCBAKE_PROJECT

  local:
    type: api
    endpoint: http://localhost:11434/v1
    model: qwen3:32b
    api-key: $OLLAMA_KEY
    temperature: 0.2

  claude:
    type: agent
    command: [claude, -p, "{prompt}", --permission-mode, acceptEdits]
    timeout: 1800
~~~

`default`
:  El nombre del traductor que utiliza Docbake cuando no se indica
   `--translator`.

`translators`
:  Una entrada por cada traductor. El campo `type` es `api` o `agent`.

El archivo debe ser YAML válido en su totalidad. Un error de sintaxis o una
clave duplicada en cualquier nivel es un error, incluso en un traductor que no
esté seleccionado. Docbake solo examina el nivel superior del archivo y los
campos del traductor seleccionado:

- `default` y cada nombre de traductor son cadenas YAML. Un nombre que YAML
  interprete como número, booleano o null necesita comillas.
- Cada clave del traductor seleccionado es una cadena.
- Una clave desconocida en el nivel superior o en el traductor seleccionado es
  un error.
- Los tipos son estrictos. Docbake no convierte un número o un booleano en una
  cadena. Pon comillas alrededor de un elemento numérico de `command` y de un
  nombre o valor numérico de `headers`, por ejemplo `"2"`.

### Campos de un traductor API {#translate-config-api}

`endpoint`
:  La URL base. Docbake elimina cada `/` del final y envía las solicitudes a
   `<endpoint>/chat/completions`. Docbake no sigue redirecciones: un estado 3xx
   es un error que indica que se debe establecer `endpoint` en la URL final.

`model`
:  El nombre del modelo.

`api-key`
:  Opcional. Docbake la envía como `Authorization: Bearer <api-key>`. Si el
   valor está vacío, Docbake no envía ninguna cabecera `Authorization`.

`temperature`
:  Opcional. Ausente o `null`: Docbake no envía temperatura y el servidor
   utiliza su valor predeterminado. Algunos modelos solo aceptan su temperatura
   predeterminada. Para esos modelos, elimina el campo `temperature`.

`reasoning-effort`
:  Opcional. Una cadena que Docbake envía como `reasoning_effort` sin cambios,
   por ejemplo `none`, `low` o `high`. El servidor examina el valor. Ausente o
   `null`: Docbake no envía el esfuerzo de razonamiento y el servidor utiliza su
   valor predeterminado. Algunos modelos no aceptan herramientas de función en
   `/chat/completions` con su esfuerzo de razonamiento predeterminado. El
   servidor envía entonces HTTP 400. Para esos modelos, establece
   `reasoning-effort: none`.

`max-turns`
:  El número máximo de respuestas del modelo para un archivo, incluida la ronda
   de reparación. El valor predeterminado es 60. Cada [reparación de
   enlaces](#translate-link-repair) de un archivo tiene un recuento
   independiente.

`timeout`
:  El límite de tiempo para una solicitud HTTP, en segundos. El valor es 1 o
   superior. El valor predeterminado es 300. Un valor muy grande no establece
   límite de tiempo.

`headers`
:  Opcional. Cabeceras HTTP adicionales. Una clave `Authorization` en `headers`
   junto con `api-key` envía dos cabeceras `Authorization`.

### Campos de un traductor agente {#translate-config-agent}

`command`
:  El programa y sus argumentos, como una lista de cadenas. La lista no debe
   estar vacía. Docbake ejecuta el programa sin intérprete de comandos. El
   directorio de trabajo es el directorio base. Para la búsqueda del programa,
   consulta [Traductor agente](#translate-agent).

`timeout`
:  El límite de tiempo para una ejecución, en segundos. El valor es 1 o
   superior. El valor predeterminado es 1800. Un valor muy grande no establece
   límite de tiempo. El valor `0` es un error.

Los elementos de `command` pueden contener estos marcadores de posición:

`{prompt}`
:  El texto completo de la tarea.

`{prompt-file}`
:  La ruta de un archivo temporal que contiene el texto de la tarea.

`{target}`
:  La ruta del archivo de destino, tal como la indica la tarea. Puede comenzar
   por `..`. Consulta [Tarea de traducción](#translate-task).

`{base}`
:  La ruta absoluta del directorio base.

Docbake sustituye los marcadores de posición en cada elemento de `command`,
incluido el programa, en una sola pasada. No vuelve a examinar el texto
insertado. El texto entre llaves que no sea un marcador de posición permanece
igual. No existe una forma de escape.

Las opciones del ejemplo de `claude` (`-p`, `--permission-mode`) son opciones
del programa agente. Para las opciones de un agente, consulta su documentación.

### Sustitución de valores {#translate-substitution}

Docbake sustituye estas formas en algunos valores de cadena del archivo de
configuración:

`$NAME`
:  El valor de la variable de entorno `NAME`. `NAME` comienza por una letra
   ASCII o `_` y contiene letras ASCII, dígitos ASCII y `_`. Si la variable no
   está definida o su valor no es Unicode válido, Docbake se detiene con un
   error.

`$(COMMAND)`
:  La salida estándar de `COMMAND`, sin los saltos de línea finales. Docbake
   ejecuta `sh -c COMMAND`. En Windows, Docbake ejecuta `cmd /D /S /C
   "COMMAND"`. El comando se ejecuta en el directorio actual de Docbake. Termina
   en el `)` que equilibra el primer `(`. Docbake no interpreta las comillas del
   comando. El comando utiliza el terminal de Docbake para la entrada estándar y
   el error estándar, de modo que `gpg` puede solicitar una frase de contraseña.
   Si el comando termina con un estado distinto de 0 o su salida no es Unicode
   válido, Docbake se detiene con un error.

`$$`
:  Un `$` literal.

Un `$` que no inicia una de estas formas es un error. Un `$(` sin un `)` que lo
cierre es un error. Por tanto, en un elemento `sh -c` de `command`, escribe
`$$1` para la variable del intérprete `$1`:

~~~yaml
command: [sh, -c, 'my-agent --task-file "$$1"', sh, "{prompt-file}"]
~~~

En Windows, no se admite un `$(COMMAND)` con un salto de línea: es un error.

El estado de salida de una tubería es el estado de su último comando. Si `gpg`
falla en `$(gpg --quiet --decrypt key.gpg | tr -d '\n')`, el estado de `tr` es 0
y el valor está vacío. Un valor vacío es válido. Con un `api-key` vacío, Docbake
no envía ninguna cabecera `Authorization`.

Docbake solo realiza la sustitución para el traductor seleccionado, una vez por
cada ejecución, antes del primer archivo. La sustitución se aplica a estos
campos, en este orden: `endpoint`, `model`, `api-key`, los valores de `headers`
en el orden de bytes de los nombres de las cabeceras y los elementos de
`command`. No se aplica a `type`, `temperature`, `reasoning-effort`,
`max-turns`, `timeout` ni a las claves de `headers`. Docbake ejecuta cada
`$(COMMAND)` una vez por cada aparición. El primer error detiene la sustitución,
por lo que no se inicia ningún comando posterior. Docbake no vuelve a examinar
un valor sustituido en busca de formas con `$`. Docbake sustituye los marcadores
de posición de `command` después de la sustitución, por lo que también sustituye
un marcador de posición en un valor sustituido.

Docbake no escribe los valores sustituidos en los mensajes de error. Un mensaje
de error indica el archivo de configuración, el traductor, el campo y el nombre
de una variable. No indica el texto de un comando ni un valor. Un mensaje sobre
un valor de tipo incorrecto puede citar el texto literal del archivo:

~~~
Error: translate.yaml: translator 'number': invalid type: integer `2`, expected a string
~~~

Por tanto, escribe cada secreto como una forma `$NAME` o `$(COMMAND)`.

## Tarea de traducción {#translate-task}

Para cada archivo que debe traducirse, Docbake crea una tarea. La tarea contiene
estas partes, en este orden:

1. Las reglas. Las reglas indican al traductor que traduzca del idioma fuente al
   de `--lang` y conserve la estructura Markdown que comparan las
   comprobaciones. El código en línea, los destinos de enlaces, los destinos de
   imágenes y los prefijos de leyenda `Table:`, `Figure:` y `Listing:`
   permanecen sin cambios. Los bloques de código permanecen sin cambios, excepto
   las etiquetas de texto de un bloque de código de diagrama y el texto de un
   bloque de código `markdown`. En los metadatos iniciales, el traductor solo
   traduce `title`, `subtitle` y `abstract`. Solo edita el archivo de destino.
   El título de un [enlace por título](../markdown/links.md#links-by-title) es
   el texto traducido del encabezado.
2. El preámbulo del glosario y su bloque de idioma para el idioma de destino.
3. Las entradas del glosario que coinciden con el archivo fuente, para el idioma
   de destino, con sus notas.
4. Las rutas del archivo fuente y del archivo de destino.
5. El modo: creación, actualización o actualización completa.
6. Para una actualización: el diff unificado entre la versión de referencia y el
   texto fuente actual, y la instrucción de cambiar solo el texto de destino que
   corresponda al texto fuente modificado.
7. El texto fuente actual.
8. El texto de destino actual, si el archivo existe.

En una actualización completa, la tarea indica al traductor que vuelva a
traducir todo el texto fuente y utilice el texto de destino actual solo como
referencia terminológica.

Las rutas de la tarea son relativas al directorio base, con `/`. Cuando
`<TARGET-DIR>` está fuera del directorio base, la ruta de destino comienza por
`..`.

El idioma fuente es el campo `lang` de `<SOURCE-INDEX>`. Si el campo está
ausente o es null, el idioma fuente es `en`. Una etiqueta no válida detiene la
ejecución con un error. Docbake no compara el idioma fuente con `--lang`.

Un bloque de código de diagrama es un bloque de código delimitado con el idioma
`mermaid`, `plantuml`, `typst` o `d2`, y sin la clase `.as-code`. El traductor
puede traducir las etiquetas de texto de un bloque de código de diagrama. Un
bloque de código con la clase `.as-code` es un bloque de código ordinario y el
traductor no lo cambia. Consulta [Diagramas](../markdown/diagrams.md) y [Fuente
del diagrama como código](../markdown/code.md#code-as-code).

Un bloque de código con el idioma `markdown` es un ejemplo de texto Markdown. El
traductor traduce su texto y conserva el idioma, la sintaxis Markdown, los
anclajes `{#id}`, el código en línea, los destinos de enlaces y de imágenes, y
los prefijos de leyenda. La comprobación de estructura solo compara el idioma de
un bloque de código de este tipo. Utiliza el idioma `markdown` para un ejemplo
que muestre texto que debe traducirse. Utiliza otro idioma, por ejemplo `text`,
para un ejemplo que deba permanecer sin cambios.

Los prefijos de leyenda `Table:`, `Figure:` y `Listing:` permanecen en inglés.
Un prefijo traducido convierte la leyenda en un párrafo ordinario y las
comprobaciones dan un error. El documento compilado muestra las palabras de las
leyendas en el idioma de `lang` cuando el formato de salida lo permite. Consulta
[Idioma](../document.md#document-lang).

## Traductor API {#translate-api}

Docbake envía un mensaje de sistema y un mensaje de usuario. El mensaje de
sistema contiene las reglas y la instrucción de cambiar el texto de destino solo
con las herramientas. El mensaje de usuario contiene las demás partes de la
tarea. Docbake envía las definiciones de herramientas con `tool_choice: auto`.
Envía `temperature` y `reasoning_effort` solo cuando están en la configuración.

Docbake ejecuta todas las llamadas a herramientas de una respuesta en orden. Una
llamada a herramienta que falla devuelve un resultado de error al modelo y el
bucle continúa. El bucle termina cuando una respuesta contiene una llamada a
`finish` o no contiene llamadas a herramientas. Si el bucle alcanza `max-turns`,
el archivo falla.

Docbake mantiene el texto de destino en memoria durante el bucle y la ronda de
reparación. Solo escribe el archivo de destino después de las comprobaciones.

Docbake no reintenta una solicitud. Estas condiciones hacen que falle el
archivo:

- Una solicitud falla.
- El servidor envía un estado distinto de 2xx.
- La respuesta no es JSON o no tiene un objeto de mensaje en `choices[0]`.

La siguiente ejecución solo traduce los archivos que faltan o están
desactualizados, por lo que vuelve a traducir un archivo fallido que falte o
esté desactualizado. Para un archivo que falló en una ejecución con `--force`,
vuelve a utilizar `--force`.

El error de una solicitud muestra el estado HTTP y hasta 500 caracteres de texto
del servidor, o el texto del error de red. En este texto, Docbake sustituye la
clave API y cada valor de una forma `$NAME` o `$(COMMAND)` por `***`. Un secreto
que el servidor modifica antes de devolverlo no se sustituye. El texto puede
mostrar texto literal del archivo de configuración, por ejemplo el host o el
modelo. Por tanto, un secreto debe ir en una forma con `$`.

Docbake envía las solicitudes a través del proxy de la primera variable con una
URL válida, en este orden: `ALL_PROXY`, `all_proxy`, `HTTPS_PROXY`,
`https_proxy`, `HTTP_PROXY`, `http_proxy`. Este orden también se aplica a un
endpoint con `http://`. Docbake solo admite proxies HTTP. Si la variable
seleccionada tiene una URL de proxy SOCKS, Docbake se conecta directamente al
endpoint. `NO_PROXY` enumera los hosts que no utilizan el proxy. Para un
endpoint local, añade su host a `NO_PROXY`.

### Herramientas del traductor API {#translate-api-tools}

`read_file(path)`
:  Devuelve el texto de un archivo del directorio base. Una ruta que no es un
   archivo regular, un archivo de más de 256 KiB y un texto que no es UTF-8
   producen un resultado de error.

`search_files(pattern, path?)`
:  Busca con una expresión regular en los archivos con la extensión `md`, con
   cualquier combinación de mayúsculas y minúsculas, bajo el directorio base o
   bajo `path`. Si `path` es un archivo, Docbake busca en él con cualquier
   extensión. El patrón utiliza la sintaxis de la crate `regex` de Rust y
   distingue entre mayúsculas y minúsculas. Comienza el patrón con `(?i)` para
   ignorar esa distinción. El resultado tiene como máximo 200 líneas
   `path:line:text`, en orden de ruta, seguidas de una línea de nota si hay más
   coincidencias. Docbake corta el texto de una línea después de 500 caracteres.

`glossary_lookup(query)`
:  Devuelve cada entrada del glosario con una forma fuente que contiene `query`
   y un bloque de idioma que se aplica al idioma de destino. Consulta [Selección
   del idioma](#translate-glossary-lang). La comparación no distingue entre
   mayúsculas y minúsculas. Docbake solo ofrece esta herramienta cuando el
   documento tiene un glosario.

`git_diff(path, revision?)`
:  Devuelve el diff de git del archivo `path` con respecto a `revision`. La
   revisión predeterminada es `HEAD`. Una revisión que comienza por `-` o
   contiene `:` produce un resultado de error. Un diff de más de 256 KiB produce
   un resultado de error. Docbake solo ofrece esta herramienta cuando git está
   en `PATH` y el directorio base está en un árbol de trabajo de git.

`read_target()`
:  Devuelve el texto de destino actual, con todas las ediciones.

`edit_target(old, new)`
:  Sustituye `old` por `new` en el texto de destino. `old` debe aparecer
   exactamente una vez.

`write_target(content)`
:  Sustituye todo el texto de destino.

`finish(summary)`
:  Termina el bucle después de las demás llamadas de la respuesta.

Las rutas de `read_file`, `search_files` y `git_diff` son relativas al
directorio base. Una ruta que comienza por `/` también es relativa al directorio
base. Docbake rechaza estas rutas antes de leer el sistema de archivos:

- Una ruta con un prefijo de unidad o de red.
- Una ruta con una raíz.
- Una ruta que asciende por encima del directorio base con `..`.

Después, Docbake resuelve los enlaces simbólicos. Rechaza una ruta fuera del
directorio base y una ruta con un nombre bajo el directorio base que comienza
por `.`.

El recorrido de `search_files` no sigue enlaces simbólicos. Omite cada nombre
que comienza por `.` o no es UTF-8 válido. Omite cada archivo que no puede leer
o que supera los 8 MiB. No lee `.gitignore`.

:::warning
El modelo puede leer cada archivo bajo el directorio base que no tenga ningún
nombre que comience por `.`. El texto de estos archivos se envía al proveedor de
la API. La búsqueda no lee `.gitignore`, por lo que los archivos ignorados
también están disponibles. Indica un directorio `-b` que contenga solo la
documentación.
:::

## Traductor agente {#translate-agent}

Docbake ejecuta el comando del agente una vez para la traducción y una vez más
para una ronda de reparación. Cada ejecución es un proceso nuevo. El agente
edita el archivo de destino.

El agente se ejecuta en el directorio base. Algunos agentes solo permiten
ediciones en su directorio de trabajo. Para esos agentes, indica un directorio
`-b` que contenga el directorio de destino.

Docbake no establece límites para los archivos que un agente puede leer o
modificar. Se aplica la configuración de permisos del agente. La [comprobación
del estado del directorio](#translate-agent-state) solo detecta cambios después
de la ejecución y solo en el directorio base.

Docbake encuentra el programa de `command` con estas reglas:

- Docbake busca un nombre de programa sin separador de ruta en `PATH`.
- Un nombre de programa relativo con un separador de ruta es relativo al
  directorio actual de Docbake.
- En Windows, Docbake también prueba cada extensión de `PATHEXT`.

El texto de la tarea se envía al agente mediante un marcador de posición:

- `{prompt-file}`: Docbake escribe el texto de la tarea en un archivo nuevo en
  el directorio temporal del sistema. En Unix, solo el usuario puede leer este
  archivo. Docbake elimina el archivo después de la ejecución. Si Docbake se
  detiene durante la ejecución, por ejemplo después de `Ctrl+C`, el archivo
  permanece. Un agente con acceso limitado a archivos debe tener acceso de
  lectura al directorio temporal. En caso contrario, utiliza `{prompt}`.

- `{prompt}`: el texto completo de la tarea, con el texto fuente y el texto de
  destino, es un argumento. El sistema operativo limita la longitud de un
  comando. Si el sistema operativo rechaza el comando por ser demasiado largo,
  el archivo falla con este error:

  ~~~text
  the agent command is too long for the operating system; use `{prompt-file}` in place of `{prompt}`
  ~~~

En Windows, un agente que sea un archivo `.cmd` o `.bat` necesita
`{prompt-file}`. Windows no acepta un salto de línea en un argumento de un
programa de este tipo.

El agente recibe el entorno de Docbake y una entrada estándar vacía. Su salida
estándar y su error estándar se envían a una misma tubería. Docbake conserva los
últimos 256 KiB de esta salida.

Un estado de salida distinto de 0 hace que falle el archivo, sin comprobaciones
ni ronda de reparación. Un tiempo de espera agotado también hace que falle el
archivo. Al agotarse el tiempo de espera, Docbake detiene el proceso del agente.
En Windows, Docbake también detiene los procesos hijos del agente. En Unix, un
proceso hijo del agente puede continuar después de agotarse el tiempo de espera.
Después de que termine el proceso del agente, Docbake espera como máximo 5
segundos a que termine la salida.

Docbake solo muestra la salida del agente cuando el archivo falla. Muestra la
salida tal como está, después de la línea `agent output:`. Cuando Docbake no ha
recibido toda la salida, la línea es `agent output (not complete):`. Ejemplo:

~~~
translate: en/guide/setup.md -> ru/guide/setup.md (full update)
error: ru/guide/setup.md: the agent failed: exit status: 3
agent output:
agent says hi
~~~

Por tanto, proporciona un secreto al agente mediante una variable de entorno. No
pongas un secreto en un elemento de `command`. Un mensaje de error identifica un
elemento de `command` como `command[N]` y no muestra su valor.

### Estado del directorio {#translate-agent-state}

Antes y después de cada ejecución del agente, Docbake registra el estado del
directorio base:

- En un árbol de trabajo de git, Docbake ejecuta `git --no-optional-locks status
  --porcelain -z -uall -- .` en el directorio base. El estado de cada ruta son
  sus letras de estado y su ID de blob de git.
- Fuera de un árbol de trabajo de git, el estado es el ID de blob de git de cada
  archivo Markdown que encuentra el recorrido de `search_files`.

Si el agente ha cambiado un archivo distinto del archivo de destino, el archivo
falla. Docbake escribe esta línea y después cada ruta modificada en una línea
propia:

~~~text
error: <target>: the agent changed files other than the target file:
~~~

Docbake no revierte los archivos modificados. En un árbol de trabajo de git,
`git add` y `git commit` realizados por el agente son cambios: modifican las
letras de estado o eliminan rutas de la lista.

No modifiques archivos en el directorio base durante una ejecución. Un cambio
que tú u otro programa realicéis durante una ejecución es un cambio y el archivo
falla.

Docbake no detecta estos cambios:

- Un cambio en un archivo ignorado.
- Un cambio en un archivo fuera del directorio base.
- Un cambio en un archivo de un submódulo que git muestra como modificado antes
  de la ejecución.
- Un cambio en un archivo de un repositorio en el directorio base que no es un
  submódulo.
- Un cambio que el agente revierte antes de terminar.
- Un cambio en un archivo que es un enlace duro al archivo de destino.
- Un cambio que realiza un proceso hijo del agente después de que Docbake
  registre el estado posterior a la ejecución.
- Un cambio en un archivo rastreado cuando el índice y el disco tienen
  diferentes mayúsculas y minúsculas para el directorio base o un directorio
  superior. En ese caso, git no enumera ningún archivo rastreado bajo el
  directorio base.
- Fuera de un árbol de trabajo de git, un cambio en uno de estos archivos:
  - Un archivo que no es Markdown.
  - Un enlace simbólico.
  - Un archivo con un nombre que no es UTF-8.
  - Un archivo con un nombre oculto o un archivo en un directorio oculto.

Si un archivo falla después de la ejecución del agente, puede haber una
traducción del archivo en `<target>.rejected`. Consulta [Reparación y
errores](#translate-repair).

## Comprobaciones {#translate-checks}

Docbake ejecuta las comprobaciones sobre el resultado de cada ejecución del
traductor. La comprobación de archivos enlazados se ejecuta antes del traductor.

Docbake analiza cada archivo por separado. No expande los bloques de inclusión.
Las líneas de los metadatos iniciales cuentan, por lo que los números de línea
son los del archivo.

Una comprobación produce incidencias. Una incidencia tiene la forma
`<file>:<line>: <message>`, con la etiqueta `error:` o `warning:`. Una
incidencia por un elemento que falta indica el archivo fuente y la línea. Una
incidencia por un elemento añadido o modificado indica el archivo de destino y
la línea. Una incidencia de conservación indica el archivo de destino y la
línea. Ejemplo:

~~~
error: en/guide/setup.md:3: level 2 heading is missing in the target
error: en/guide/setup.md:3: anchor {#install} is missing in the target
~~~

### Comprobación de archivos enlazados {#translate-linked-files}

Docbake ejecuta esta comprobación antes del traductor, sobre el texto fuente.
Para cada enlace o imagen relativos del archivo fuente que se resuelvan desde el
archivo fuente, la misma ruta debe existir desde el directorio del archivo de
destino. Un enlace a un archivo con la extensión `md` en minúsculas no se
incluye en la comprobación. Una imagen siempre se incluye en la comprobación. Si
un archivo no existe, el archivo falla. Docbake no ejecuta el traductor y no
escribe ningún archivo `<target>.rejected`.

Docbake no comprueba los enlaces que comienzan por `/`, porque se resuelven a
través del directorio base de la misma manera desde cada archivo. Para corregir
un fallo, copia los archivos enlazados en la misma posición relativa o utiliza
rutas que comiencen por `/`.

### Comprobaciones de estructura {#translate-structure-checks}

Cada fallo es un error. El archivo fuente y el archivo de destino deben tener:

- El mismo número y los mismos niveles de encabezados.
- Los mismos anclajes explícitos (`{#id}`), en el mismo orden.
- Los mismos bloques de código, en el mismo orden. Para un bloque de código de
  diagrama, el idioma del diagrama debe ser el mismo. Para un bloque de código
  con el idioma `markdown`, el idioma debe ser el mismo. Para un bloque de
  código ordinario, el idioma y el contenido deben ser los mismos. Una clase
  `.as-code` eliminada o añadida es un error.
- Los mismos fragmentos de código en línea, con el mismo número de apariciones
  de cada uno, en cualquier orden.
- Los mismos destinos de enlaces y de imágenes, con el mismo número de
  apariciones de cada uno, en cualquier orden.
- Los mismos divs delimitados, con las mismas clases y valores de atributos, en
  el mismo orden. Un bloque de inclusión debe tener las mismas rutas. Esta regla
  también se aplica a los avisos.
- El mismo número de filas y columnas en cada tabla, en el mismo orden.
- Los mismos tipos de leyenda (tabla, figura, listado), en el mismo orden.

Estas reglas se aplican a las comprobaciones de estructura:

- Los finales de línea de un bloque de código pueden cambiar entre `\r\n` y
  `\n`. Las comprobaciones no comparan la descripción después del idioma ni los
  atributos de un bloque de código, excepto `{#id}`. La comprobación de anclajes
  compara cada `{#id}`.
- Un anclaje de destino que sea el ID automático de un encabezado o una leyenda
  del archivo fuente no produce un error. Consulta la sección «[ID automáticos
  enlazados](#translate-linked-ids)».
- Un prefijo de leyenda debe seguir siendo `Table:`, `Figure:` o `Listing:`. Un
  prefijo traducido produce un error.
- Una URL sin formato debe seguir siendo un enlace. Por ejemplo, una URL entre
  las comillas « » que el analizador no interpreta como enlace produce un error
  sobre el destino del enlace. Una URL sin formato que se convierte en un enlace
  automático (`<https://...>`) se considera igual.
- Una incidencia por un encabezado, bloque de código, div delimitado, tabla o
  leyenda que falta puede indicar la línea de un elemento adyacente del mismo
  tipo.
- Una incidencia por un fragmento de código en línea, un destino de enlace o un
  destino de imagen puede indicar la línea de otra aparición del mismo elemento.

### Comprobación de conservación {#translate-preservation-check}

Esta comprobación solo se ejecuta para una actualización. Detecta cambios en el
texto de destino en las posiciones donde el texto fuente no cambió. Cada fallo
es un error.

- La comprobación compara bloques de nivel superior: por ejemplo, un párrafo,
  una lista, una tabla o un div delimitado.
- Un cambio en un elemento de una lista, en una fila de una tabla o en un
  párrafo de un div delimitado libera el bloque completo. El traductor puede
  entonces cambiar todo el bloque.
- La comprobación no se ejecuta cuando la última traducción y el texto fuente de
  ese momento tienen un número diferente de bloques de nivel superior.
- La comprobación no protege un bloque que las demás comprobaciones necesitan
  cambiar. Antes de esta comprobación, Docbake ejecuta la comprobación de
  estructura y las comprobaciones del glosario sobre el texto de destino
  anterior a la ejecución. Se liberan estos bloques:
  - Cada bloque con una incidencia de estructura, en el texto fuente o en el
    texto de destino. Una incidencia puede estar en la línea de un elemento
    adyacente, por lo que también puede liberarse el bloque de ese elemento.
  - Cada bloque del texto de destino con una forma prohibida de un término del
    glosario.
  - Para un término del glosario sin ninguna forma preferida o permitida en el
    texto de destino, cada bloque en el que el texto fuente tenga una forma del
    término.
- Un cambio de los finales de línea no es un cambio. Un cambio de los espacios
  al final de una línea sí lo es.
- La incidencia muestra el texto del bloque anterior a la ejecución.

### Comprobaciones del glosario {#translate-glossary-checks}

Las comprobaciones del glosario solo utilizan las entradas que se aplican al
idioma de destino y tienen una forma fuente en el archivo fuente. Consulta
[Selección del idioma](#translate-glossary-lang) y [Coincidencia de
términos](#translate-term-matching).

- Una forma prohibida de una entrada en el texto de destino es un error. Docbake
  indica un error por cada forma y por cada línea donde comienza una parte de
  texto.
- La ausencia de traducción de un término es una advertencia. Para una entrada
  que no debe traducirse, cuando Docbake selecciona el bloque `*` para el idioma
  de destino, la ausencia de una forma es un error.
- Para dos entradas que tienen una forma fuente común (el mismo texto, incluidas
  las mayúsculas y minúsculas), basta con una de las traducciones.

Ejemplos de incidencias:

~~~
error: ru/guide/setup.md:8: the text that starts at this line has the forbidden form `инсталлятор` of the glossary term `installer`. Use `установщик` or an allowed form.
warning: en/guide/setup.md:5: translation of the glossary term `installer` is missing in the target. Use `установщик` or an allowed form.
~~~

Sigue estas reglas para el glosario:

- Si el texto debe mostrar una forma incorrecta, escríbela como código en línea.
  Docbake no busca en el código en línea.
- No prohíbas una palabra cuando forme parte de una forma preferida o permitida
  del mismo bloque. Esa forma produce un error cada vez.
- La línea de una incidencia del glosario es la línea donde comienza el bloque o
  la parte de texto. Para un valor de los metadatos iniciales, la línea es la 1.
- Después de un cambio en el glosario, vuelve a ejecutar la traducción con
  `--full`. Añade `--force` para los archivos que están actualizados. Una
  actualización solo cambia los bloques que libera la comprobación de
  conservación.

### ID automáticos enlazados {#translate-linked-ids}

Un encabezado o una leyenda sin `{#id}` recibe un ID automático a partir de su
texto. Un texto traducido genera un ID automático diferente. Docbake conserva el
ID fuente de cada encabezado y leyenda al que hace referencia un enlace con un
fragmento `#id`. El enlace puede estar en el mismo archivo o en otro archivo del
documento fuente.

Cuando un archivo supera las comprobaciones, Docbake busca el encabezado o la
leyenda de destino que ocupa la misma posición entre los encabezados o las
leyendas del archivo. Si este elemento no tiene `{#id}` y su texto genera un ID
automático diferente, Docbake añade el ID fuente al final de su texto. Por
ejemplo, el encabezado fuente `## Install` y el encabezado de destino `##
Установка` dan como resultado `## Установка {#install}`.

Docbake no añade ningún ID en estas condiciones:

- El enlace es un [enlace por título](../markdown/links.md#links-by-title). El
  traductor escribe el texto traducido del encabezado en el atributo title.
  Consulta la sección «[Reparación de enlaces](#translate-link-repair)».
- El ID automático del encabezado fuente tiene un sufijo que indica un ID
  repetido, por ejemplo `-1`.
- El archivo del encabezado o de la leyenda no forma parte de la ejecución.
  Docbake solo añade ID a los archivos de destino que escribe.

### Reparación de enlaces {#translate-link-repair}

Después de todos los archivos, Docbake realiza la reparación de enlaces de los
archivos que ha escrito en la ejecución. Cada ronda de reparación de enlaces
tiene estos pasos:

1. Docbake lee el documento de destino del índice de destino, como hace la
   comprobación de enlaces. Encuentra los [enlaces por
   título](../markdown/links.md#links-by-title) que no se resuelven y que la
   comprobación de enlaces indica como incidencia.
2. Para cada archivo de la ejecución que tiene esos enlaces, en orden de
   inclusión, Docbake escribe la línea `translate: <source> -> <target> (link
   repair)` y ejecuta el traductor con una tarea de enlaces. Las comprobaciones,
   la ronda de reparación y el resultado son los mismos que para una traducción.
   Consulta [Reparación y errores](#translate-repair).

Docbake realiza como máximo dos rondas. Una ronda sin esos enlaces termina la
reparación de enlaces. La reparación de enlaces no se ejecuta cuando la
comprobación de enlaces no puede ejecutarse.

La tarea de enlaces contiene las reglas, las partes del glosario, las rutas, el
modo, las reglas de enlaces, los problemas, el texto fuente y el texto de
destino actual. Las reglas de enlaces indican cómo crea Docbake un ID de
encabezado y cómo resuelve un enlace por título. Indican al traductor que cambie
solo el título de cada enlace. Los problemas son las incidencias de la
comprobación de enlaces y los mensajes `broken link` de estos enlaces.

La reparación de enlaces solo cambia los títulos de enlaces, porque las
comprobaciones de estructura comparan los destinos de enlaces con el archivo
fuente. Todos los demás errores de enlaces permanecen en el resultado de la
comprobación de enlaces.

- Traductor API: cada reparación de enlaces es una conversación nueva con las
  herramientas del traductor API.
- Traductor agente: Docbake ejecuta el comando con la tarea de enlaces.

Una reparación de enlaces fallida no hace que falle el archivo y el resumen no
lo cuenta como archivo fallido. El archivo de destino conserva la traducción de
la ejecución. Las advertencias de la reparación de enlaces se incluyen en el
recuento de advertencias.

### Formato de los archivos de destino {#translate-format}

Después de la reparación de enlaces, Docbake da formato a cada archivo de
destino que ha escrito durante la ejecución. Utiliza el formateador del [comando
`fmt`](cli.md#fmt). Docbake no escribe ninguna línea por un archivo formateado.
El valor de `source` no cambia, porque contiene el hash del texto fuente.

Si Docbake no puede leer o dar formato a un archivo de destino, escribe una
advertencia y conserva el archivo. El archivo permanece en el recuento de
`translated`.

Cuando el formateador no puede dar formato a un bloque de un archivo de destino,
el bloque se queda como está y Docbake escribe esta advertencia:

~~~text
warning: <target>:<line>: the block is not formatted: <reason>
~~~

`<line>` es la línea del bloque en el archivo de destino formateado. El archivo
permanece en el recuento de `translated` y el recuento de advertencias incluye
la advertencia.

### Comprobación de enlaces del documento de destino {#translate-link-check}

Después de todos los archivos, Docbake ejecuta la comprobación de enlaces de
`docbake check` sobre el índice de destino, `<TARGET-DIR>/<index name>`, con el
directorio base de la ejecución. La comprobación se ejecuta para cada perfil:
`html`, `pdf`, `docx`, `confluence` y `markdown`. Docbake escribe cada
incidencia diferente una vez, como una línea `error: <issue>`. Para ver el
resultado de un formato, ejecuta [`docbake check`](cli.md#check) con `-f
<format>` sobre el índice de destino.

Los errores de enlaces y una comprobación de enlaces que no se haya ejecutado no
cambian el estado de salida.

La comprobación de enlaces solo se ejecuta cuando el índice de destino existe y
está bajo el directorio base. Tampoco se ejecuta cuando Docbake no puede leer el
documento de destino, por ejemplo cuando falta un destino de inclusión. Cuando
la comprobación de enlaces no se ejecuta, Docbake escribe una línea `note:` con
la causa.

Con el directorio base predeterminado, un directorio de destino junto al
directorio fuente no está bajo el directorio base:

~~~
$ docbake translate --lang ru-RU docs/en/index.md docs/ru
note: the link check did not run: ../ru/index.md is not below the base directory /home/jane/project/docs/en (use -b)
summary: translated 0, skipped 2, failed 0, warnings 0, orphans 0, link errors not checked
~~~

Indica un directorio `-b` que contenga el directorio fuente y el directorio de
destino.

Un enlace roto puede aparecer dos veces: como una línea `broken link` de la
resolución de enlaces y como una línea `error:` de la comprobación de enlaces.
Consulta [Gestionar enlaces rotos](cli.md#cli-broken-links).

:::tip
Docbake solo conserva los [ID automáticos enlazados](#translate-linked-ids) en
los archivos de la ejecución. Cuando un enlace nuevo hace referencia al ID
automático de un encabezado de un archivo de destino actualizado, el enlace se
rompe en el documento de destino. Vuelve a ejecutar la traducción del archivo
que contiene el encabezado con `--force --file <source>`.
:::

## Reparación y errores {#translate-repair}

Si una comprobación produce errores o advertencias, Docbake ejecuta una ronda de
reparación. La ronda de reparación recibe el texto de destino que han leído las
comprobaciones y las incidencias.

- Traductor API: Docbake envía las incidencias en la misma conversación. Los
  turnos de la ronda de reparación cuentan para `max-turns`.
- Traductor agente: Docbake escribe en el archivo de destino el texto que han
  leído las comprobaciones y vuelve a ejecutar el comando con una tarea de
  reparación.

Después de la ronda de reparación, Docbake vuelve a ejecutar las comprobaciones.
Entonces:

- Si no hay errores, Docbake escribe las advertencias, añade los [ID automáticos
  enlazados](#translate-linked-ids) y almacena el blob del archivo fuente.
  Después escribe el archivo de destino con el nuevo hash y elimina
  `<target>.rejected`.
- Si hay errores, el archivo falla. Docbake escribe las incidencias. Para un
  traductor agente, Docbake restaura el archivo de destino a su estado anterior
  a la primera ejecución o lo elimina si no existía. Docbake escribe el
  resultado con el nuevo hash en `<target>.rejected`.

Un resultado que las comprobaciones han rechazado tiene el nuevo hash. Para
aceptarlo, renombra `<target>.rejected` como el archivo de destino. La siguiente
actualización solo tiene una versión de referencia cuando el repositorio git
tiene el texto fuente de esa versión. Por ejemplo, `git add` o `git commit` del
archivo fuente añade este texto.

Después de una ejecución fallida, `<target>.rejected` contiene el texto tal como
lo dejó el traductor. Su campo `source` tiene el valor anterior a la ejecución,
o el valor temporal de una ejecución de reparación, o el campo está ausente.
Utiliza este archivo solo como referencia. No lo renombres como el archivo de
destino.

Una ejecución del traductor falla en estas condiciones:

- Traductor API: falla una solicitud, el servidor envía un estado distinto de
  2xx, la respuesta no es JSON o no tiene un objeto de mensaje, o el bucle
  alcanza `max-turns`.
- Traductor agente: el agente no se inicia, termina con un estado distinto de 0
  o alcanza el tiempo de espera. El agente cambia un archivo distinto del
  archivo de destino. Después de la ejecución, el archivo de destino falta, no
  es UTF-8 válido, no es un archivo regular o no puede leerse. Docbake no puede
  registrar el estado del directorio base.

Después de una ejecución fallida, Docbake no ejecuta comprobaciones ni una ronda
de reparación. Restaura el archivo de destino. Si falla la ejecución de
reparación, Docbake no escribe las incidencias de la primera comprobación.
Docbake solo escribe el texto del traductor en `<target>.rejected` si este texto
es diferente del texto de destino anterior a la ejecución.

Estos errores también hacen que falle un archivo. Docbake escribe el error y
continúa con el siguiente archivo.

- Un error en los metadatos iniciales del archivo fuente.
- Un error de archivo enlazado.
- Un error de la ruta de `source`.
- Una ruta de destino que no es un archivo regular, por ejemplo un enlace
  simbólico.
- Un error de la versión de referencia.
- Un error del glosario.
- Un archivo de destino que Docbake no puede leer, o un archivo de destino con
  metadatos iniciales no válidos. Esto se aplica cuando el error aparece después
  de que Docbake lea el estado del archivo. Antes de eso, un error de este tipo
  detiene la ejecución.

Docbake elimina `<target>.rejected` después de un resultado satisfactorio. Un
fallo que no escribe un archivo `<target>.rejected` conserva uno antiguo.

Un enlace simbólico en la ruta de destino de un archivo que necesita traducción
hace que falle el archivo. Docbake reemplaza el archivo de destino en cada
escritura. Escribe el texto en un archivo nuevo `.<name>.docbake-tmp` en el
directorio del archivo de destino, donde `<name>` es el nombre del archivo de
destino. Después renombra el archivo nuevo con la ruta de destino. Así, una
escritura de Docbake no pasa por un enlace simbólico ni por un enlace duro. Un
enlace duro al archivo de destino conserva el contenido que tenía antes de la
escritura. El archivo nuevo tiene los permisos predeterminados. Docbake escribe
`<target>.rejected` de la misma manera.

Un agente que edita el archivo de destino directamente también cambia cada
enlace duro al archivo de destino. Docbake no detecta este cambio y no restaura
el enlace duro.

Un error de E/S cuando Docbake escribe o elimina un archivo detiene la
ejecución. Si una escritura falla, por ejemplo por un disco lleno, el archivo de
destino y `<target>.rejected` permanecen como estaban antes de la escritura.
Docbake elimina el archivo nuevo. Si la escritura se produjo después de una
ejecución del agente, el archivo de destino puede contener el texto que escribió
el agente. Docbake no terminó su trabajo sobre este texto. Examina el archivo
con `git diff`. Después restaura la versión del archivo de destino incluida en
un commit o ejecuta `docbake translate --force --full --file <source>` para este
archivo.

Si Docbake se detiene durante una escritura, puede quedar un archivo
`.<name>.docbake-tmp` en el directorio del archivo de destino. La siguiente
escritura de Docbake en la misma ruta elimina este archivo. También puedes
eliminarlo tú.

No ejecutes dos comandos `docbake translate` para el mismo directorio de destino
al mismo tiempo. Dos escrituras simultáneas en el mismo archivo pueden producir
un archivo incompleto.

Antes de una ejecución de reparación de un agente, Docbake escribe un valor
`source` temporal en el archivo de destino. Este valor tiene el hash que el
campo `source` tenía antes de la ejecución. Si no había tal hash o si era igual
al nuevo hash, el valor tiene 40 ceros. Si Docbake se detiene durante una
ejecución, por ejemplo después de `Ctrl+C`, un archivo de destino puede estar en
uno de estos estados:

- El campo `source` tiene un hash de 40 ceros. El estado es desactualizado y la
  siguiente ejecución realiza una actualización completa.
- El archivo de destino no tiene campo `source`. El estado es no gestionado.
  Utiliza `--force` o elimina el archivo.
- Después de una interrupción de una ejecución del agente, el archivo de destino
  puede contener texto que Docbake no ha comprobado. Esto se aplica a todos los
  estados, incluido `current`. Examina el archivo con `git diff`. Después
  restaura la versión del archivo de destino incluida en un commit o ejecuta
  `docbake translate --force --full --file <source>` para este archivo.

El traductor API no cambia el archivo de destino en el disco. Para un traductor
API, Docbake solo escribe el archivo de destino después de las comprobaciones.
Por tanto, una interrupción de una ejecución API deja el archivo de destino como
estaba.

## Salida de una ejecución {#translate-output}

Docbake escribe los mensajes de una ejecución en `stderr`. Con `--touch`, la
salida solo tiene líneas `touch:`, `warning:` y `error:`, sin línea de resumen.
Esta sección presenta la salida de una ejecución de traducción.

Antes de ejecutar el traductor para un archivo, Docbake escribe esta línea:

~~~text
translate: <source> -> <target> (<mode>)
~~~

`<source>` y `<target>` son las rutas de la tarea. `<mode>` es `create`,
`update`, `full update`, `full update; no baseline: <reason>` o `link repair`.
Un archivo que falla antes de que Docbake seleccione el modo solo recibe sus
líneas `error:`.

Docbake escribe las líneas de una ejecución en este orden:

1. Una advertencia por cada archivo fuente que no tiene ruta de destino.
2. Una advertencia por cada archivo no gestionado seleccionado que Docbake no
   traduce.
3. Para cada archivo que debe traducirse, en orden de inclusión: su línea
   `translate:`, sus incidencias, sus líneas `error:` y advertencias, y su
   salida del agente.
4. Las líneas de la reparación de enlaces, con las mismas líneas para cada
   archivo.
5. Una advertencia por cada archivo de destino al que Docbake no puede dar
   formato y por cada bloque de un archivo de destino al que el formateador no
   da formato.
6. Las líneas `orphan:`.
7. Las líneas de la comprobación de enlaces: las líneas `broken link` y las
   líneas `error:`, o una línea `note:`.
8. La línea de resumen.

La línea de resumen es la última línea del informe de ejecución:

~~~text
summary: translated <n>, skipped <n>, failed <n>, warnings <n>, orphans <n>, link errors <n>
~~~

Cuando un archivo ha fallado, la línea `Error: translate: <n> file(s) failed`
sigue a la línea de resumen. Cuando la comprobación de enlaces no se ha
ejecutado, el último elemento es `link errors not checked`.

`translated`
:  Los archivos que Docbake ha traducido y escrito.

`skipped`
:  Los archivos seleccionados que no necesitan traducción: los archivos
   actualizados y los archivos no gestionados sin `--force`.

`failed`
:  Los archivos que han fallado.

`warnings`
:  Las líneas `warning:`. Las líneas de la salida de un agente no se incluyen en
   este recuento.

`orphans`
:  Los archivos huérfanos.

`link errors`
:  Las distintas incidencias de la comprobación de enlaces.

La suma de `translated`, `skipped` y `failed` es el número de archivos
seleccionados. Una ejecución que se detiene con un error no escribe líneas de
archivos huérfanos, líneas de comprobación de enlaces ni línea de resumen.
Termina con una línea `Error: <cause>`. Pueden seguir líneas con la causa
(`Caused by:`).

La primera ejecución crea los archivos de destino. El índice fuente enlaza al ID
automático de un encabezado de `guide/setup.md`. Docbake añade este ID al
encabezado traducido:

~~~
$ docbake translate -b docs --lang ru-RU docs/en/index.md docs/ru
translate: en/index.md -> ru/index.md (create)
translate: en/guide/setup.md -> ru/guide/setup.md (create)
summary: translated 2, skipped 0, failed 0, warnings 0, orphans 0, link errors 0
~~~

Después de un cambio en `docs/en/guide/setup.md`, la siguiente ejecución solo
actualiza este archivo. El directorio de destino tiene un archivo huérfano:

~~~
$ docbake translate -b docs --lang ru-RU docs/en/index.md docs/ru
translate: en/guide/setup.md -> ru/guide/setup.md (update)
orphan: ru/guide/old.md
summary: translated 1, skipped 1, failed 0, warnings 0, orphans 1, link errors 0
~~~

Una ejecución con un archivo fallido. En este ejemplo, el traductor `fail` es un
comando de agente que escribe una línea y termina con el estado 3:

~~~
$ docbake translate -b docs --lang ru-RU --translator fail --force --file docs/en/guide/setup.md docs/en/index.md docs/ru
translate: en/guide/setup.md -> ru/guide/setup.md (full update)
error: ru/guide/setup.md: the agent failed: exit status: 3
agent output:
agent says hi
summary: translated 0, skipped 0, failed 1, warnings 0, orphans 0, link errors 0
Error: translate: 1 file(s) failed
~~~

## Modo de comprobación {#translate-check-mode}

`docbake translate --check` enumera cada archivo seleccionado con su estado.
También enumera los archivos huérfanos y los archivos fuente que no tienen ruta
de destino. Cada línea tiene una de estas formas:

- `<state> <path>`, donde `<state>` es `missing`, `stale`, `current` o
  `unmanaged`, y `<path>` es la ruta absoluta del archivo fuente.
- `orphan <path>`, donde `<path>` es la ruta absoluta del archivo huérfano.
- `no-target <path>`, donde `<path>` es la ruta absoluta del archivo fuente.

Docbake escribe la lista en `stdout`. Si un archivo falta o está desactualizado,
el estado de salida es 1 y Docbake escribe una línea `Error:` en `stderr`:

~~~
$ docbake translate --check -b docs --lang ru-RU docs/en/index.md docs/ru
unmanaged /home/jane/project/docs/en/index.md
stale /home/jane/project/docs/en/guide/setup.md
orphan /home/jane/project/docs/ru/old.md
Error: translate --check: 1 file(s) need translation
~~~

El modo de comprobación no lee la configuración del traductor ni escribe en el
sistema de archivos. Si `<TARGET-DIR>` no existe, falta cada archivo
seleccionado y no hay archivos huérfanos. Un archivo de destino que Docbake no
puede leer, o un archivo de destino con metadatos iniciales no válidos, detiene
el modo de comprobación con un error.

Utiliza el modo de comprobación en CI para encontrar traducciones que no están
actualizadas. Por ejemplo, añade este paso a un trabajo de GitHub Actions
después de la acción de Docbake:

~~~yaml
  - run: docbake translate --check -b docs --lang ru-RU docs/en/index.md docs/ru
~~~

Consulta [Más comandos de Docbake en un
trabajo](github-action.md#github-action-more-commands).

## Temas relacionados {#translate-related}

- [Referencia de comandos](reference.md#ref-translate) -- las opciones de
  `translate`.
- [Validar un documento (`check`)](cli.md#check) -- la comprobación de enlaces
  para un formato del documento de destino.
- [Conjunto de idiomas](formats.md#formats-language-set) -- una página o un
  sitio HTML con un selector de idioma, a partir del documento fuente y sus
  traducciones.
- [Estructura del documento](../document.md#document-lang) -- el parámetro de
  documento `lang`.
- [Estructura del documento](../document.md#base-dir) -- el directorio base.
- [Diagramas](../markdown/diagrams.md) -- bloques de código de diagramas y la
  clase `.as-code`.
