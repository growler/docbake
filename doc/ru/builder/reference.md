---
lang: ru-RU
source: ../../en/builder/reference.md 00fd17eed509b34b9cdb06d3a0362dec87a9aa2e
---
# Справочник команд {#command-reference}

Эта глава предназначена для справки. Для каждой команды `docbake` в ней
приведены строка использования, аргументы и флаги. Также описаны команды
отладки, коды завершения, потоки вывода и переменные окружения.

Задачи, которые выполняются с помощью команд, описаны в главе [Командная
строка](cli.md).

Каждая строка использования в этой главе совпадает со строкой, которую выводит
флаг `-h` соответствующей команды. Флаг `-h` выводит краткую справку, а флаг
`--help` — более подробную. Docbake переносит текст справки по ширине терминала,
но не шире 100 столбцов. Строки использования Docbake не переносит.

## docbake {#ref-docbake}

В первой части вывода `docbake -h` перечислены команды:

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

Команда `help` выводит полную справку по команде: `docbake help build` и
`docbake build --help` выводят один и тот же текст.

Каждая команда принимает глобальные флаги до или после имени команды:

`-t <THEME>`, `--theme <THEME>`
:  Имя встроенной темы или путь к каталогу темы. Docbake сначала ищет встроенную
   тему с этим именем. Значение с `./` или завершающим `/` всегда считается
   путём. По умолчанию используется встроенная тема, которая в Docbake 0.3.0 и
   более поздних версиях называется `default`. См. [Выбор
   темы](themes.md#themes-select) в главе «Темы».

`--theme-set <KEY=VALUE>`
:  Задаёт один параметр темы. Этот флаг можно указать несколько раз. См.
   [Настройка параметров темы](themes.md#theme-parameters) в главе «Темы». Флаг
   доступен в Docbake 0.3.0 и более поздних версиях.

`--cache <CACHE>`
:  Каталог кэша артефактов. См. [Кэш артефактов](cli.md#cache) в главе
   «Командная строка».

`--no-cache`
:  Отключает кэш артефактов.

`--debug-dump`
:  Выводит сообщения о ходе выполнения в `stderr`. См. раздел [Сообщения о ходе
   выполнения](#ref-debugging-flag).

`-h`, `--help`
:  Выводит справку.

`-V`, `--version`
:  Выводит версию. Этот флаг принимает только `docbake` без команды.

Каждая команда сначала загружает тему. Ошибка в `-t` или `--theme-set`
останавливает и команды, которые не используют тему, например `fmt` и `meta`.

## docbake build {#ref-build}

Собирает документ в одном из форматов вывода. См. [Сборка
документа](cli.md#build) в главе «Командная строка» и главу [Форматы
вывода](formats.md).

~~~text
Usage: docbake build [OPTIONS] --format <FORMAT> --input <INPUT>... --output <OUTPUT>
~~~

`-f <FORMAT>`, `--format <FORMAT>`
:  Обязательный флаг. Формат вывода: `page`, `site`, `pdf`, `typst`, `markdown`
   или `docx`. Флаг также принимает имена `html` для `page`, `html-multi` для
   `site` и `docx-gdoc` для `docx`.

`-i <INPUT>...`, `--input <INPUT>...`
:  Обязательный флаг. Корневой файл. Для `page` и `site` можно указать несколько
   корневых файлов — по одному для каждого языка. См. раздел [Набор
   языков](formats.md#formats-language-set) в главе «Форматы вывода».

`-o <OUTPUT>`, `--output <OUTPUT>`
:  Обязательный флаг. Выходной файл или выходной каталог. См. [Выбор выходного
   пути](cli.md#cli-output-path) в главе «Командная строка».

`-b <BASE>`, `--base <BASE>`
:  Базовый каталог. По умолчанию используется каталог корневого файла. См.
   [Базовый каталог](../document.md#base-dir) в главе «Структура документа».

`--broken-links <BROKEN_LINKS>`
:  Действие при обнаружении неработающей ссылки: `warn` или `error`. По
   умолчанию используется `error`. См. [Обработка неработающих
   ссылок](cli.md#cli-broken-links) в главе «Командная строка».

`--meta <KEY> <VALUE>`
:  Задаёт параметр документа. Для ключа можно использовать запись через точку.
   Этот флаг можно указать несколько раз.

`--meta-drop <KEY>`
:  Удаляет параметр документа до того, как Docbake применит `--meta`. Для ключа
   можно использовать запись через точку. Этот флаг можно указать несколько раз.

`--meta-file <PATH>`
:  Объединяет ключи верхнего уровня YAML-файла с блоком метаданных (front
   matter). Этот флаг можно указать только один раз.

Описание трёх флагов `--meta` см. в разделе [Переопределение параметров
документа](cli.md#metadata-overrides) главы «Командная строка». Если указано
несколько корневых файлов, все три флага применяются к каждому из них.

## docbake serve {#ref-serve}

Показывает документ в браузере и повторно собирает его после каждого изменения.
См. [Предварительный просмотр документа (`serve`)](cli.md#serve) в главе
«Командная строка».

~~~text
Usage: docbake serve [OPTIONS] --format <FORMAT> --input <INPUT>
~~~

Команда принимает флаги `build`, кроме `-o`, со следующими отличиями:

`-f <FORMAT>`, `--format <FORMAT>`
:  Только `page` и `site`.

`-p <PORT>`, `--port <PORT>`
:  Порт сервера. По умолчанию Docbake выбирает свободный порт.

`--broken-links <BROKEN_LINKS>`
:  По умолчанию используется `warn`.

## docbake watch {#ref-watch}

Повторно собирает документ после каждого изменения исходного файла. См.
[Повторная сборка после каждого изменения (`watch`)](cli.md#watch) в главе
«Командная строка».

~~~text
Usage: docbake watch [OPTIONS] --format <FORMAT> --input <INPUT> --output <OUTPUT>
~~~

Команда принимает флаги `build`. Значение `--broken-links` по умолчанию —
`warn`.

## docbake check {#ref-check}

Проверяет ссылки и диаграммы документа для одного профиля. См. [Проверка
документа (`check`)](cli.md#check) в главе «Командная строка».

~~~text
Usage: docbake check [OPTIONS] --format <FORMAT> --input <INPUT>
~~~

`-f <FORMAT>`, `--format <FORMAT>`
:  Обязательный флаг. Профиль: `html`, `pdf`, `docx`, `confluence` или
   `markdown`.

Как и `build`, команда принимает `-i` (обязательный), `-b`, `--meta`,
`--meta-drop` и `--meta-file`. Флагов `-o` и `--broken-links` у неё нет.

## docbake fmt {#ref-fmt}

Форматирует файлы Markdown. См. [Форматирование исходных файлов
(`fmt`)](cli.md#fmt) в главе «Командная строка».

~~~text
Usage: docbake fmt [OPTIONS] <PATH>
~~~

`<PATH>`
:  Файл Markdown или каталог, содержащий файлы Markdown.

`--check`
:  Выводит различия и не записывает файлы.

## docbake translate {#ref-translate}

Переводит документ на другой язык. См. главу [Перевод](translate.md).

~~~text
Usage: docbake translate [OPTIONS] --lang <TAG> <SOURCE-INDEX> <TARGET-DIR>
~~~

`<SOURCE-INDEX>`
:  Корневой файл исходного документа.

`<TARGET-DIR>`
:  Каталог для переведённых файлов.

`--lang <TAG>`
:  Обязательный флаг. Тег языка перевода, например `ru-RU`.

`-b <DIR>`, `--base <DIR>`
:  Базовый каталог. По умолчанию используется каталог файла `<SOURCE-INDEX>`.

`--translator <NAME>`
:  Имя переводчика из файла конфигурации. По умолчанию используется значение
   ключа `default`.

`--translator-config <FILE>`
:  Файл конфигурации переводчика. См. [Конфигурация
   переводчика](translate.md#translate-config) в главе «Перевод».

`--file <PATH>`
:  Обрабатывает только этот исходный файл. Этот флаг можно указать несколько
   раз. Путь задаётся относительно текущего каталога.

`--force`
:  Переводит также актуальные и неуправляемые файлы.

`--full`
:  Переводит полный исходный текст без вычисления различий.

`--check`
:  Выводит состояние каждого файла и ничего не переводит. См. [Режим
   проверки](translate.md#translate-check-mode) в главе «Перевод».

`--touch`
:  Записывает текущий хеш исходного файла в каждый устаревший целевой файл и
   ничего не переводит. См. раздел [Принятие перевода без повторного
   перевода](translate.md#translate-touch) в главе «Перевод».

## docbake meta {#ref-meta}

Выводит одно значение из блока метаданных корневого файла. См. [Чтение параметра
документа (`meta`)](cli.md#meta) в главе «Командная строка».

~~~text
Usage: docbake meta [OPTIONS] --input <INPUT> <KEY>
~~~

`-i <INPUT>`, `--input <INPUT>`
:  Обязательный флаг. Корневой файл.

`<KEY>`
:  Ключ параметра документа. Точка выбирает ключ во вложенном отображении,
   например `confluence.server`.

## docbake init-theme {#ref-init-theme}

Копирует выбранную тему в новый каталог, где её можно изменить. См. [Создание
темы на основе встроенной](theme-dev.md#custom-themes-start) в главе
«Пользовательские темы».

~~~text
Usage: docbake init-theme [OPTIONS] <TARGET>
~~~

`<TARGET>`
:  Создаваемый каталог. Каталог не должен существовать.

Без `-t` команда копирует встроенную тему. При указании `--theme-set KEY=VALUE`
файл `theme.yaml` копии содержит это значение как значение параметра темы по
умолчанию.

## docbake publish {#ref-publish}

Публикует документ в Confluence или Google Docs. См. главу
[Публикация](publish.md).

~~~text
Usage: docbake publish [OPTIONS] <COMMAND>
~~~

### docbake publish confluence {#ref-publish-confluence}

Публикует документ как страницу Confluence. См.
[Confluence](publish.md#confluence) в главе «Публикация».

~~~text
Usage: docbake publish confluence [OPTIONS] --input <INPUT>
~~~

Как и `build`, команда принимает `-i` (обязательный), `-b`, `--broken-links`,
`--meta`, `--meta-drop` и `--meta-file`. Значение `--broken-links` по умолчанию
— `error`.

### docbake publish gdoc {#ref-publish-gdoc}

Публикует документ как документ Google Docs. См. [Google
Docs](publish.md#google-docs) в главе «Публикация».

~~~text
Usage: docbake publish gdoc [OPTIONS] --input <INPUT>
~~~

Команда принимает флаги `publish confluence` и ещё один флаг:

`--write-id`
:  После создания документа команда записывает его идентификатор (ID) в блок
   метаданных корневого файла.

## docbake auth {#ref-auth}

Сохраняет учётные данные для команд `publish`. См. [Учётные
данные](publish.md#credentials) в главе «Публикация».

~~~text
Usage: docbake auth [OPTIONS] <COMMAND>
~~~

### docbake auth confluence {#ref-auth-confluence}

Сохраняет токен Confluence для одного сервера: персональный токен доступа (PAT)
для Confluence Server и Data Center или токен API для Confluence Cloud.

~~~text
Usage: docbake auth confluence [OPTIONS] <SERVER> [TOKEN]
~~~

`--email <EMAIL>`
:  Адрес электронной почты учётной записи Atlassian для Confluence Cloud. С этим
   флагом Docbake использует Basic-аутентификацию с адресом и токеном. Без этого
   флага Docbake отправляет токен как Bearer-токен и удаляет сохранённый адрес
   электронной почты для сервера.

`<SERVER>`
:  URL сервера Confluence, например `https://confluence.example.com`. Для
   Confluence Cloud используйте URL сайта с `/wiki`, например
   `https://example.atlassian.net/wiki`. URL должен начинаться с `https://`.
   Если это не так, команда завершается с ошибкой и не сохраняет токен.

`[TOKEN]`
:  Токен. Без этого аргумента команда считывает токен из `stdin`. Если `stdin` —
   терминал, команда выводит приглашение к вводу.

### docbake auth gdoc {#ref-auth-gdoc}

Сохраняет учётные данные Google для `publish gdoc`.

~~~text
Usage: docbake auth gdoc [OPTIONS]
~~~

`--service-account <SERVICE_ACCOUNT>`
:  Путь к JSON-файлу ключа сервисного аккаунта Google. Команда сохраняет ключ и
   не открывает браузер. Без этого флага команда открывает в браузере страницу
   согласия Google.

## docbake dump {#ref-dump}

Выводит граф включений документа. См. раздел [Отладка](#debugging).

~~~text
Usage: docbake dump [OPTIONS] <PATH>
~~~

`<PATH>`
:  Корневой файл.

`-b <BASE>`, `--base <BASE>`
:  Базовый каталог, как в `build`.

## docbake parse {#ref-parse}

Выводит синтаксическое дерево каждого файла документа. См. раздел
[Отладка](#debugging). Команда принимает аргумент и флаг команды `dump`.

~~~text
Usage: docbake parse [OPTIONS] <PATH>
~~~

## Отладка {#debugging}

Две команды и один глобальный флаг показывают, как Docbake читает документ.
Используйте их, если ссылка, идентификатор заголовка или блок дают неверный
результат.

В примерах используется проект `handbook` из главы [Быстрый
старт](../quick-start.md). В выводе `/home/jane/handbook` — путь к каталогу
проекта.

### Граф включений: dump {#ref-debugging-dump}

Команда `dump` выводит в `stdout` по одному блоку для каждого файла документа.
Корневой файл обозначен как `Document[0]`. Блок содержит три списка:

`includes`
:  Каждый включённый файл со сдвигом уровней его заголовков и путём к нему.

`headings`
:  Каждый заголовок файла со сдвигом его уровня, идентификатором и текстом.

`rewrites`
:  Каждая ссылка и каждое изображение файла с целью, которую Docbake записывает
   в выходной документ.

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

Используйте эту команду, чтобы узнать идентификатор, который Docbake назначает
заголовку. Вывод также показывает файл, на который ссылается блок включения или
ссылка.

### Синтаксическое дерево: parse {#ref-debugging-parse}

Команда `parse` выводит в `stdout` абстрактное синтаксическое дерево (AST)
корневого файла и каждого включённого файла. Для каждого узла указаны его тип,
позиция в исходном тексте (`Pos`), атрибуты и дочерние узлы. В примере показаны
первые строки вывода.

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

Если таблица или ограждённый блок div отображается как обычный текст,
используйте эту команду, чтобы узнать, как Docbake читает блок.

Обе команды завершаются с кодом 1 при любой неработающей ссылке. Это относится и
к ссылке в скрытом условном блоке, и к ссылке на идентификатор в том же файле.

### Сообщения о ходе выполнения {#ref-debugging-flag}

Глобальный флаг `--debug-dump` выводит сообщения о ходе выполнения в `stderr`. В
сообщениях указываются корневой файл, формат вывода, каждый разобранный файл,
каждое скопированное изображение и каждый записанный файл.

~~~
$ docbake --debug-dump build -f page -i index.md -o out/handbook.html
building index from /home/jane/handbook/index.md as Html
parsing /home/jane/handbook/index.md
parsing /home/jane/handbook/first-day.md
prepared document `index`
wrote out/handbook.html
~~~

Для форматов вывода `pdf`, `typst` и `docx` этот флаг также выводит
предупреждения, которые при сборке без него не показываются. Например, сообщение
об ошибке инструмента для диаграмм:

~~~
warning: failed to render PlantUml diagram for Typst: ERROR
4
Syntax Error? (Assumed diagram type: sequence)
~~~

## Код завершения {#ref-exit-status}

`0`
:  Команда выполнена успешно.

`1`
:  Команда обнаружила ошибку. Docbake выводит в `stderr` строку, которая
   начинается с `Error:`. Например, это может быть неработающая ссылка, ошибка
   диаграммы в `check` или `build`, файл, который `fmt --check` должен изменить,
   или корневой файл без блока метаданных в `meta`. Другие примеры — файл,
   который `translate` не удалось перевести, и файл, который `translate --check`
   показывает как отсутствующий или устаревший.

`2`
:  Командная строка некорректна. Например, указан несуществующий флаг, пропущен
   обязательный флаг или указано значение, которое флаг не принимает. Docbake
   выводит в `stderr` строку, которая начинается с `error:`.

В следующих случаях код завершения равен 0:

- `publish gdoc`, когда инструмент для диаграмм завершается с ошибкой. См.
  [Сборка документа](cli.md#build) в главе «Командная строка».
- `check` и `build`, когда ссылка указывает на идентификатор, которого нет в том
  же файле. См. [Обработка неработающих ссылок](cli.md#cli-broken-links) в главе
  «Командная строка».
- `meta`, когда ключ не существует.
- `translate`, когда проверка ссылок целевого документа обнаруживает ошибки или
  не выполняется. См. [Проверка ссылок целевого
  документа](translate.md#translate-link-check) в главе «Перевод».

Команды `serve` и `watch` работают, пока вы не остановите их клавишами `Ctrl+C`.

## Потоки вывода {#ref-streams}

Docbake записывает данные в `stdout`, а сообщения — в `stderr`.

`stdout`
:  Значение, которое выводит `meta`, вывод `dump` и `parse`, различия из `fmt
   --check` и список из `translate --check`.

`stderr`
:  Весь остальной текст: строка `check passed`, строки `broken link`, строки
   `warning:`, строки `Error:` и сообщения `--debug-dump`. В этот поток также
   выводятся сообщения `fmt`, `init-theme`, `auth`, `serve`, `watch`, `publish`
   и `translate`, а также URL, который выводит `publish gdoc`.

Таким образом, скрипт может читать значение `meta` из `stdout`, но URL `publish
gdoc` он должен читать из `stderr`.

## Переменные окружения {#ref-environment}

Docbake считывает следующие переменные окружения:

`PATH`
:  Docbake ищет в `PATH` внешние инструменты: `typst`, `plantuml`, `mmdc`, `d2`
   и `drawio`. См. [Внешние инструменты](../install.md#external-tools) в главе
   «Установка». Команда `translate` также ищет в `PATH` программу `git`,
   программу `sh` для формы `$(COMMAND)` и программу переводчика-агента. См.
   [Переводчик-агент](translate.md#translate-agent) в главе «Перевод».

`COLUMNS`
:  Ширина текста справки, когда вывод направлен не в терминал. Максимальная
   ширина — 100 столбцов. Если переменная не задана, ширина составляет 100
   столбцов.

`CONFLUENCE_TOKEN`
:  Токен Confluence для `publish confluence`. Эта переменная имеет приоритет над
   токеном, сохранённым с помощью `auth confluence`.

`CONFLUENCE_EMAIL`
:  Адрес электронной почты учётной записи Atlassian для `publish confluence` в
   Confluence Cloud. Если Docbake располагает адресом электронной почты, он
   использует Basic-аутентификацию. Эта переменная имеет приоритет над адресом,
   сохранённым с помощью `auth confluence --email`.

`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET`
:  Идентификатор и секрет клиента Google OAuth для `auth gdoc` и `publish gdoc`.
   Эти переменные имеют приоритет над файлом учётных данных.

`GOOGLE_APPLICATION_CREDENTIALS`
:  Путь к файлу ключа сервисного аккаунта Google для `publish gdoc`. Эта
   переменная имеет приоритет над сохранёнными учётными данными Google.

`JAVA_TOOL_OPTIONS`
:  Docbake передаёт эту переменную в PlantUML и добавляет к её значению параметр
   `-Djava.awt.headless=true`. Используйте эту переменную для своих параметров
   Java.

`JAVA_OPTS`
:  Docbake передаёт эту переменную в PlantUML без изменений.

`XDG_CACHE_HOME`, `XDG_CONFIG_HOME`
:  В Linux эти переменные задают родительский каталог для кэша артефактов, файла
   учётных данных и файла конфигурации переводчика. Docbake игнорирует
   переменную, которая не является абсолютным путём.

`ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`
:  Команда `translate` отправляет запросы переводчика API через прокси-сервер,
   указанный в первой переменной с допустимым URL, в следующем порядке:
   `ALL_PROXY`, `all_proxy`, `HTTPS_PROXY`, `https_proxy`, `HTTP_PROXY`,
   `http_proxy`. Docbake поддерживает только HTTP-прокси. Если выбранная
   переменная содержит URL SOCKS-прокси, Docbake подключается к конечной точке
   напрямую. `NO_PROXY` содержит список хостов, для которых прокси не
   используется. См. [Переводчик API](translate.md#translate-api) в главе
   «Перевод».

Переменные конфигурации переводчика
:  Файл конфигурации переводчика может указывать переменные окружения в форме
   `$NAME`. Docbake считывает эти переменные для выбранного переводчика. См.
   [Подстановка значений](translate.md#translate-substitution) в главе
   «Перевод».

Docbake игнорирует пустые переменные `CONFLUENCE_TOKEN`, `CONFLUENCE_EMAIL`,
`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET` и
`GOOGLE_APPLICATION_CREDENTIALS`. Использование этих переменных описано в
разделе [Переменные окружения](publish.md#publishing-credentials-env) главы
«Публикация».

## См. также {#command-reference-related}

- [Командная строка](cli.md) — задачи, которые выполняются с помощью команд.
- [Публикация](publish.md) — команды `publish` и `auth`.
- [Воспроизводимый результат](formats.md#formats-reproducible) в главе «Форматы
  вывода» — воспроизводимый результат сборки, переменная `SOURCE_DATE_EPOCH` и
  сетевой доступ команд.
