---
lang: es-ES
source: ../../en/builder/publish.md 2f4b2588be5daf9b7d5b2b24a6b782389dc0a3fd
---
# Publicación {#publishing}

El comando `publish` compila el documento y lo envía a un servicio externo en un
solo paso: a Confluence o a Google Docs. Este capítulo muestra cómo establecer
el destino, cómo autenticarse y dónde guarda Docbake las credenciales.

Los comandos `publish confluence` y `publish gdoc` aceptan estas opciones del
comando `build`: el archivo raíz (`-i`), el directorio base (`-b`) y los enlaces
rotos (`--broken-links`). También aceptan las opciones que [cambian los
parámetros del documento](cli.md#metadata-overrides). No tienen la opción `-o`.
Para consultar todas las opciones, consulta [docbake
publish](reference.md#ref-publish) en el capítulo «Referencia de comandos».

Los ejemplos de este capítulo utilizan el proyecto `handbook` del capítulo
[Inicio rápido](../quick-start.md). Ejecuta los comandos en el directorio
`handbook`.

## Confluence {#confluence}

El comando `publish confluence` crea una página de Confluence a partir del
documento. Crea la página o la actualiza si ya existe. Las imágenes y los
diagramas se convierten en archivos adjuntos de la página.

Docbake utiliza la interfaz HTTP (API REST) de Confluence en
`<server>/rest/api`. Es compatible con estos dos tipos de Confluence:

Confluence Server y Data Center 7.x
:  Docbake envía un token de acceso personal (PAT) como token Bearer. La URL del
   servidor es la URL raíz de Confluence, por ejemplo
   `https://confluence.example.com`.

Confluence Cloud
:  Docbake utiliza la autenticación Basic con el correo electrónico de tu cuenta
   de Atlassian y un token de API. La URL del servidor es la URL de tu sitio con
   `/wiki` al final, por ejemplo `https://example.atlassian.net/wiki`.

La URL del servidor debe empezar por `https://`.

### Establecer la página de destino {#publishing-confluence-target}

Añade el parámetro de documento `confluence` a los metadatos iniciales del
archivo raíz `index.md`:

~~~yaml
confluence:
  server: https://confluence.example.com
  space: TEAM
  path:
    - "Onboarding"
    - "Team Handbook"
~~~

`server`
:  La URL del servidor de Confluence. Esta clave es obligatoria. Para Confluence
   Cloud, añade `/wiki` a la URL del sitio.

`space`
:  La clave del espacio de Confluence. Esta clave es obligatoria. La clave de un
   espacio personal empieza por `~`. Escribe el valor entre comillas, por
   ejemplo `"~jdoe"`.

`path`
:  La ubicación y el título de la página. El valor es una cadena o una lista de
   cadenas.

La clave `path` sigue estas reglas:

- Si `path` es una lista, el último elemento es el título de la página. Los
  elementos anteriores son las páginas principales, desde la parte superior del
  espacio hacia abajo.
- Si `path` es una cadena, es el título de la página y la página está en la raíz
  del espacio.
- Si no hay `path`, el título de la página es el parámetro de documento `title`
  y la página está en la raíz del espacio.
- Un elemento principal es el título de una página o un ID de página con el
  formato `id:12345678`. El último elemento siempre es un título.
- Docbake busca la primera página principal por su título en todo el espacio.
  Busca cada página siguiente de la ruta entre las páginas secundarias de la
  página anterior.
- Docbake compara los títulos de las páginas sin distinguir entre mayúsculas y
  minúsculas, como hace Confluence. Por ejemplo, el título `User Guide`
  encuentra la página `user guide`.
- Todas las páginas principales deben existir. Docbake no las crea.

Si falta el parámetro `confluence`, `server`, `space`, el título de la página,
una página principal o el token, el comando se detiene. El mensaje indica el
elemento que falta. Por ejemplo:

~~~
$ docbake publish confluence -i index.md
Error: Confluence settings not found.
Set the `confluence` object in front matter or use --meta.
~~~

### Autenticarse {#publishing-confluence-auth}

1. Obtén un token:

   - Para Confluence Server o Data Center, obtén un token de acceso personal
     para tu cuenta de Confluence.
   - Para Confluence Cloud, crea un token de API para tu cuenta de Atlassian en
     <https://id.atlassian.com/manage-profile/security/api-tokens>.

2. Proporciona el token a Docbake de una de estas dos formas:

   - Establece la variable de entorno `CONFLUENCE_TOKEN`.
   - Guarda el token en el archivo de credenciales con el comando `auth
     confluence`.

3. Para Confluence Cloud, proporciona también el correo electrónico de tu cuenta
   de Atlassian de una de estas dos formas:

   - Establece la variable de entorno `CONFLUENCE_EMAIL`.
   - Pasa la opción `--email` al comando `auth confluence`.

Cuando Docbake dispone de un correo electrónico para el servidor, utiliza la
autenticación Basic. Cuando no dispone de uno, envía el token como token Bearer.

El comando `auth confluence` tiene dos argumentos: la URL del servidor y el
token.

~~~
$ docbake auth confluence https://Confluence.Example.com/ my-secret-token
Token stored for https://confluence.example.com
~~~

Para Confluence Cloud, añade la opción `--email`:

~~~
$ docbake auth confluence --email jdoe@example.com https://example.atlassian.net/wiki
Enter Confluence token for https://example.atlassian.net/wiki:
Token stored for https://example.atlassian.net/wiki
~~~

Docbake guarda un token y un correo electrónico para cada URL de servidor. Antes
de guardar o leer una credencial, elimina el `/` final de la URL. También
convierte el esquema y el nombre del host a minúsculas. El comando `auth
confluence` sin `--email` elimina el correo electrónico guardado para el
servidor.

:::tip
Para evitar que el token quede en el historial del intérprete de comandos, no
pases el argumento del token. El comando lo lee entonces de la entrada estándar.
En un terminal, muestra un mensaje para solicitarlo.
:::

Cada variable de entorno tiene prioridad sobre su valor guardado. Consulta la
sección [Credenciales](#credentials).

### Publicar el documento {#publishing-confluence-run}

~~~
$ export CONFLUENCE_TOKEN=...
$ docbake check -f confluence -i index.md
$ docbake publish confluence -i index.md
~~~

El comando `check` detecta enlaces rotos y errores en los diagramas antes de
publicar. A continuación, el comando `publish confluence` realiza estos pasos:

1. Compila el documento con el
   [perfil](../markdown/conditional.md#format-profiles) `confluence` y renderiza
   todos los diagramas. Si un enlace está roto o falla una herramienta de
   diagramas, el comando se detiene.
2. Busca las páginas principales.
3. Busca una página con el título de `path`. Si hay páginas principales, busca
   entre las páginas secundarias de la última página principal. Si no hay
   páginas principales, busca en todo el espacio.
4. Si la página no existe, la crea y sube todos los archivos adjuntos.
5. Si la página existe, la actualiza. La página recibe el título de `path`, con
   las mismas mayúsculas y minúsculas que en `path`.

Puedes cambiar cualquier clave del parámetro `confluence` en la línea de
comandos. Por ejemplo, para publicar en otro espacio, elimina la lista `path` y
establece un nuevo servidor y espacio:

~~~
$ docbake publish confluence -i index.md \
    --meta-drop confluence.path \
    --meta confluence.server "https://other.example.com" \
    --meta confluence.space "NEWSPACE"
~~~

Sin `--meta-drop`, la lista `path` se conserva. En ese caso, apunta a páginas
principales que no existen en el nuevo espacio.

### Actualizar una página existente {#publishing-confluence-update}

Docbake solo envía las partes que han cambiado desde la última publicación:

- Docbake guarda un hash del texto de la página en la propiedad de página
  `docbake-body-hash`. Si el hash es el mismo, Docbake no escribe una nueva
  versión de la página.
- Docbake guarda un hash de cada archivo adjunto en el comentario de este. Solo
  sube los archivos adjuntos que son nuevos o han cambiado.
- Si no hay cambios, el comando muestra `No changes detected` y se detiene.

Docbake no puede actualizar un documento dinámico de Confluence Cloud mediante
la API REST. Confluence muestra el borrador de un documento dinámico y la API
REST no modifica ese borrador. Si la página es un documento dinámico, el comando
se detiene antes de escribir. El mensaje indica la página. En Confluence,
convierte el documento dinámico en una página o elimínalo. Después, vuelve a
publicar.

Docbake no elimina los archivos adjuntos. Los archivos adjuntos que el documento
no utiliza permanecen en la página.

:::warning
Cuando el texto del documento ha cambiado desde la última publicación, Docbake
sustituye todo el texto de la página. Esto elimina los cambios que una persona
haya hecho en la página de Confluence. Haz todos los cambios en el código fuente
de Markdown.
:::

### Contenido de la página en Confluence {#publishing-confluence-render}

Docbake escribe la página en el formato de almacenamiento de Confluence. Utiliza
las macros de Confluence cuando existen, por ejemplo, para bloques de código y
avisos. Cada capítulo sobre sintaxis indica la forma de su elemento en
Confluence. Estas reglas se aplican a toda la página:

Índice
:  Docbake añade la macro de índice de Confluence al principio de la página.

Imágenes
:  Docbake sube cada imagen local como archivo adjunto con su nombre de archivo.
   Si dos imágenes de distintos directorios tienen el mismo nombre, se añade un
   número al segundo nombre, por ejemplo `logo-1.png`. Una imagen con una URL
   sigue siendo un enlace a esa URL.

Diagramas
:  Docbake renderiza cada diagrama como SVG y lo sube como archivo adjunto. Los
   nombres son `diagram-0.svg`, `diagram-1.svg`, etc., en el orden del
   documento.

Anchura de imagen
:  Sin un atributo `width`, una imagen SVG o un diagrama tiene su propia
   anchura, pero no más de 800 píxeles. Un `width` en porcentaje es una parte de
   este valor. Una imagen SVG en una línea de texto tiene una anchura de 16
   píxeles.

### Advertencia antes del índice {#publishing-confluence-warning}

Docbake examina el primer bloque visible del documento, después de expandir los
bloques de inclusión y aplicar las condiciones `if-format` e `if-variant`. Si
este bloque es un aviso de tipo `warning`, `caution` o `important`, Docbake lo
sitúa antes del índice.

Utiliza esta regla para colocar un mensaje importante en la parte superior de la
página:

~~~markdown
:::{.warning if-format="confluence"}
No edites esta página. Docbake genera esta página a partir de archivos fuente de Markdown.
:::
~~~

## Google Docs {#google-docs}

El comando `publish gdoc` renderiza el documento como DOCX y lo sube a Google
Drive. Google Drive convierte el archivo en un documento de Google Docs. El
comando utiliza el [perfil](../markdown/conditional.md#format-profiles) `docx`.
Para consultar el contenido del archivo DOCX, consulta la sección
[DOCX](formats.md#docx) del capítulo «Formatos de salida».

El índice del documento de Google Docs muestra el número de página 1 para cada
entrada. Para actualizarlo, haz clic en el índice en Google Docs. A
continuación, haz clic en el botón «Actualizar índice».

:::warning
El comando `publish gdoc` no se detiene cuando falla una herramienta de
diagramas. En ese caso, el documento muestra el texto `[Diagram rendering error:
...]` en lugar del diagrama. Los diagramas Mermaid en esta salida necesitan
Mermaid CLI (`mmdc`). Ejecuta `check -f docx` antes de publicar. El comando
falla si `mmdc` no está en `PATH`. Consulta el capítulo [Línea de
comandos](cli.md#check).
:::

### Establecer el documento de destino {#publishing-gdoc-target}

El parámetro de documento `google-docs` en los metadatos iniciales del archivo
raíz establece el destino. Las dos claves son opcionales.

~~~yaml
google-docs:
  id: https://docs.google.com/document/d/<document-id>/edit
  folder: https://drive.google.com/drive/folders/<folder-id>
~~~

`id`
:  El documento que se va a actualizar. El comando sustituye todo el contenido
   de este documento. Sin `id`, el comando crea un documento nuevo.

`folder`
:  La carpeta de Google Drive para un documento nuevo. El comando solo utiliza
   esta clave cuando crea un documento.

Cada valor es una URL del navegador o solo el ID.

El nombre de un documento nuevo es el parámetro de documento `title`. Si el
documento no tiene `title`, el nombre es el nombre del archivo raíz sin la
extensión.

### Autenticarse con una cuenta de Google {#publishing-gdoc-oauth}

Este procedimiento utiliza OAuth2, el protocolo que permite a una aplicación
acceder a una cuenta de Google. Necesita un navegador. Hazlo una vez en tu
equipo.

1. En la consola de Google Cloud, crea un cliente OAuth de tipo «Aplicación de
   escritorio».

2. Proporciona el ID de cliente y el secreto de cliente a Docbake de una de
   estas dos formas:

   - Establece las variables de entorno `DOCBAKE_GDOC_CLIENT_ID` y
     `DOCBAKE_GDOC_CLIENT_SECRET`.
   - Establece las claves `client_id` y `client_secret` en la sección `gdoc` del
     [archivo de credenciales](#credentials).

3. Ejecuta `docbake auth gdoc`.

4. En la ventana del navegador que se abre, permite el acceso.

Si Docbake no encuentra el ID de cliente y el secreto de cliente, el comando
`auth gdoc` se detiene antes de abrir el navegador.

El comando `auth gdoc` también muestra la URL de la página de consentimiento. Si
el navegador no se abre, abre esta URL manualmente. El navegador debe ejecutarse
en el mismo equipo que Docbake, porque Google envía el resultado a una dirección
en `127.0.0.1`.

Docbake guarda un token de actualización en el archivo de credenciales. El
comando `publish gdoc` utiliza este token para obtener un token de acceso y
vuelve a leer el ID de cliente y el secreto de cliente para esta operación. Por
tanto, mantenlos disponibles después de la autenticación.

Docbake solicita estos dos ámbitos de acceso: `drive.file` y `documents`.

### Autenticarse con una cuenta de servicio {#publishing-gdoc-service-account}

Una cuenta de servicio de Google no necesita un navegador. Utilízala para la
integración continua (CI). Necesitas el archivo de claves JSON de la cuenta.
Puedes proporcionárselo a Docbake de una de estas dos formas:

- Establece la variable de entorno `GOOGLE_APPLICATION_CREDENTIALS` con la ruta
  del archivo de claves.
- Guarda la clave en el archivo de credenciales con la opción
  `--service-account`:

~~~
$ docbake auth gdoc --service-account key.json
Service account key stored from key.json
~~~

El comando copia el contenido del archivo de claves en el archivo de
credenciales. El archivo de claves debe contener los campos `client_email`,
`private_key` y `private_key_id`.

### Publicar el documento {#publishing-gdoc-run}

Para crear un documento y guardar su dirección, utiliza la opción `--write-id`:

~~~
$ docbake publish gdoc -i index.md --write-id
~~~

El comando muestra la URL del documento en `stderr`. Con `--write-id`, también
escribe esta URL en la clave `google-docs.id` del archivo raíz. Si los metadatos
iniciales no tienen el parámetro `google-docs`, el comando lo añade. El
siguiente comando `publish gdoc` actualiza entonces el mismo documento.

:::warning
Si los metadatos iniciales no tienen `id`, cada comando `publish gdoc` crea un
documento nuevo. Utiliza `--write-id` para la primera publicación o establece
`id` manualmente.
:::

La opción `--write-id` solo tiene efecto cuando el comando crea un documento.

## Credenciales {#credentials}

Docbake lee las credenciales de variables de entorno y de un archivo de
credenciales. Una variable de entorno siempre tiene prioridad sobre el archivo.
Una variable de entorno con un valor vacío no tiene efecto.

### Archivo de credenciales {#publishing-credentials-file}

El comando `auth` escribe el archivo de credenciales. La ruta del archivo
depende del sistema operativo:

Linux
:  `$XDG_CONFIG_HOME/docbake/credentials.json`. Si la variable no está
   establecida, la ruta es `~/.config/docbake/credentials.json`.

macOS
:  `~/Library/Application Support/docbake/credentials.json`

Windows
:  `%APPDATA%\docbake\credentials.json`

Cuando una publicación no encuentra credenciales, el mensaje de error muestra la
ruta en tu equipo.

El archivo está en formato JSON. Tiene una sección para cada servicio y cada
valor es una cadena:

~~~json
{
  "confluence": {
    "https://confluence.example.com": "<token>",
    "https://example.atlassian.net/wiki": "<api-token>"
  },
  "confluence_email": {
    "https://example.atlassian.net/wiki": "<email>"
  },
  "gdoc": {
    "client_id": "<id>.apps.googleusercontent.com",
    "client_secret": "<secret>",
    "service_account": "<content of the key file>",
    "oauth": "<tokens from the auth gdoc command>"
  }
}
~~~

`confluence`
:  Un token para cada URL de servidor. El comando `auth confluence` escribe
   estas claves.

`confluence_email`
:  Un correo electrónico de cuenta para cada URL de servidor de Confluence
   Cloud. El comando `auth confluence --email` escribe estas claves.

`gdoc.client_id`, `gdoc.client_secret`
:  El cliente OAuth. Estas claves se escriben manualmente.

`gdoc.service_account`
:  La clave de la cuenta de servicio. El comando `auth gdoc --service-account`
   escribe esta clave.

`gdoc.oauth`
:  El token de actualización y el último token de acceso. El comando `auth gdoc`
   escribe esta clave y el comando `publish gdoc` la actualiza.

En Linux y macOS, Docbake establece los permisos del archivo en `0600`. Solo el
propietario del archivo puede leerlo.

Docbake no tiene ningún comando que elimine una credencial. Para eliminar una
credencial, elimina su clave del archivo.

### Variables de entorno {#publishing-credentials-env}

`CONFLUENCE_TOKEN`
:  El token de Confluence. Docbake lo utiliza para cualquier servidor e ignora
   los tokens guardados.

`CONFLUENCE_EMAIL`
:  El correo electrónico de la cuenta de Atlassian para Confluence Cloud.
   Docbake lo utiliza para cualquier servidor e ignora los correos electrónicos
   guardados. Cuando se establece esta variable, Docbake utiliza la
   autenticación Basic.

`GOOGLE_APPLICATION_CREDENTIALS`
:  La ruta del archivo de claves de una cuenta de servicio para Google Docs.

`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET`
:  El cliente OAuth para Google Docs. Cada variable tiene prioridad sobre su
   clave en el archivo de credenciales.

Para Google Docs, Docbake utiliza la primera credencial que encuentra en este
orden:

1. El archivo de claves de `GOOGLE_APPLICATION_CREDENTIALS`.
2. La clave de la cuenta de servicio en el archivo de credenciales.
3. Los tokens OAuth en el archivo de credenciales.

## Temas relacionados {#publishing-related}

- [Formatos de salida](formats.md#docx) -- el documento DOCX que sube `publish
  gdoc`.
- [Contenido condicional](../markdown/conditional.md#if-format) -- texto solo
  para el perfil `confluence` o el perfil `docx`.
- [Línea de comandos](cli.md#metadata-overrides) -- las opciones `--meta`,
  `--meta-drop` y `--meta-file`.
- [Referencia de comandos](reference.md#ref-streams) -- los flujos de salida y
  el estado de salida de cada comando.
- [GitHub Action](github-action.md) -- el comando `publish` en un flujo de
  trabajo de CI.
