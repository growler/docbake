---
lang: ru-RU
source: ../../en/builder/github-action.md ab53d250f7ffef17f9860c67678a6cc184ca41d7
---
# GitHub Action {#github-action}

Репозиторий Docbake также является GitHub Action. Рабочий процесс в вашем
репозитории использует это действие для проверки и сборки документа в системе
непрерывной интеграции (CI), например при каждом push. В этой главе приведены
полные примеры рабочих процессов и описан каждый входной параметр действия.

Действие выполняет следующие шаги:

1. Проверяет, что исполнитель работает под Linux x64.
2. Скачивает исполняемый файл Docbake из релиза и сравнивает его контрольную
   сумму SHA-256 с файлом `SHA256SUMS` этого релиза.
3. Устанавливает выбранные вами инструменты для диаграмм.
4. Выполняет `docbake check`. Этот шаг завершается с ошибкой при обнаружении
   неработающих ссылок или диаграмм, которые инструменты не могут отрисовать.
5. Выполняет `docbake build`.

Действие работает только на исполнителях под Linux x64, например
`ubuntu-latest`. На любом другом исполнителе действие останавливается с ошибкой.

Примеры собирают проект `handbook` из главы [Быстрый старт](../quick-start.md).
Проект находится в каталоге `handbook` репозитория. В примерах используется тег
релиза `v0.5.0`. Замените его на тег используемого вами релиза.

## Сборка PDF-файла {#github-action-pdf}

Этот рабочий процесс собирает PDF-файл при каждом push в `main` и при каждом
pull request. Затем он сохраняет файл как артефакт рабочего процесса.

~~~yaml
name: Docs

on:
  push:
    branches: [main]
  pull_request:

jobs:
  pdf:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - id: docbake
        uses: growler/docbake@v0.5.0
        with:
          format: pdf
          input: handbook/index.md
          output: out/handbook.pdf
          plantuml: true
          d2: true
      - uses: actions/upload-artifact@v7
        with:
          name: handbook-pdf
          path: ${{ steps.docbake.outputs.output }}
~~~

Выходной параметр `output` действия содержит значение входного параметра
`output`. Укажите в `output` имя файла, чтобы следующий шаг получил путь к
PDF-файлу.

## Публикация сайта на GitHub Pages {#github-action-pages}

Этот рабочий процесс собирает документ в формате вывода `site` и развёртывает
его на GitHub Pages. Репозиторий Docbake публикует это руководство таким же
способом.

~~~yaml
name: Pages

on:
  push:
    branches: [main]
  workflow_dispatch:

concurrency:
  group: pages
  cancel-in-progress: false

permissions:
  contents: read

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: growler/docbake@v0.5.0
        with:
          format: site
          input: handbook/index.md
          output: site
          plantuml: true
          d2: true
      - uses: actions/configure-pages@v6
      - uses: actions/upload-pages-artifact@v5
        with:
          path: site

  deploy:
    needs: build
    runs-on: ubuntu-latest
    permissions:
      pages: write
      id-token: write
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@v5
~~~

Перед первым запуском выполните следующие шаги в настройках репозитория:

1. Откройте настройки «Pages».
2. Выберите «GitHub Actions» в качестве источника.

GitHub Pages отображает файл `index.html` как начальную страницу. Формат `site`
записывает корневой файл в `index.html`. См. [Сайт](formats.md#formats-site) в
главе «Форматы вывода».

## Публикация в Confluence из рабочего процесса {#github-action-publish}

У действия нет входных параметров для команд `publish`. Используйте действие для
установки Docbake и инструментов для диаграмм. Затем выполните `publish` в шаге
`run` и передайте токен этому шагу как секрет.

~~~yaml
name: Publish

on:
  release:
    types: [published]

jobs:
  confluence:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: growler/docbake@v0.5.0
        with:
          format: page
          input: handbook/index.md
          output: out/handbook.html
          plantuml: true
          d2: true
      - run: docbake check -f confluence -i handbook/index.md
      - run: docbake publish confluence -i handbook/index.md
        env:
          CONFLUENCE_TOKEN: ${{ secrets.CONFLUENCE_TOKEN }}
~~~

Шаг проверки действия не использует профиль `confluence`, поэтому рабочий
процесс выполняет `check -f confluence` на отдельном шаге. Целевая страница
задаётся в блоке метаданных (front matter) корневого файла. См.
[Confluence](publish.md#confluence) в главе «Публикация».

Для Google Docs на одном из шагов запишите ключ сервисного аккаунта в файл.
Затем задайте в переменной `GOOGLE_APPLICATION_CREDENTIALS` шага `publish gdoc`
путь к этому файлу. См. [Аутентификация с сервисным
аккаунтом](publish.md#publishing-gdoc-service-account) в главе «Публикация».

## Входные параметры {#github-action-inputs}

Три входных параметра обязательны:

`input`
:  Корневой файл.

`output`
:  Выходной файл или выходной каталог. См. [Выбор выходного
   пути](cli.md#cli-output-path) в главе «Командная строка».

`format`
:  Формат вывода: `page`, `site`, `pdf`, `typst`, `markdown` или `docx`.

Остальные входные параметры имеют значения по умолчанию:

`base`
:  Базовый каталог. По умолчанию используется каталог корневого файла. См.
   [Базовый каталог](../document.md#base-dir) в главе «Структура документа».

`theme`
:  Имя темы или каталог темы. По умолчанию используется встроенная тема. См.
   [Выбор темы](themes.md#themes-select) в главе «Темы».

`check`
:  При значении `true` действие выполняет `docbake check` перед сборкой.
   Значение по умолчанию — `true`.

`version`
:  Тег релиза Docbake, который нужно скачать, например `v0.5.0`. По умолчанию
   используется тег в строке `uses:`.

`binary`
:  Путь к исполняемому файлу `docbake` на исполнителе. Если этот параметр задан,
   действие не скачивает Docbake.

`plantuml`, `d2`, `typst`, `drawio`, `mermaid`
:  При значении `true` действие устанавливает соответствующий инструмент.
   Значение по умолчанию — `false`. Если `format` имеет значение `pdf`, действие
   всегда устанавливает Typst. Если `format` имеет значение `docx`, действие
   всегда устанавливает Mermaid CLI.

### Шаг проверки {#github-action-check}

Действие выполняет `check` с профилем, соответствующим входному параметру
`format`: `html` для `page` и `site`, `pdf` для `pdf` и `typst`, `docx` или
`markdown`. См. [Профили](../markdown/conditional.md#format-profiles) в главе
«Условное содержимое».

Оставьте для входного параметра `check` значение `true`. Шаг проверки
обнаруживает неработающие ссылки и ошибки диаграмм до начала сборки. Команда
`build` также завершает рабочий процесс с ошибкой, если диаграмма не
отрисовывается. См. [Сборка документа](cli.md#build) в главе «Командная строка».

### Версия Docbake {#github-action-version}

Действие скачивает файл `docbake-linux-amd64.tar.gz` из релиза с тегом,
указанным во входном параметре `version`. Если параметр пуст, действие
использует тег из строки `uses:`.

Тег должен иметь вид `vX.Y.Z`. Если строка `uses:` ссылается на ветку или
коммит, задайте входной параметр `version`:

~~~yaml
- uses: growler/docbake@main
  with:
    version: v0.5.0
    format: page
    input: handbook/index.md
    output: out/handbook.html
~~~

Чтобы использовать исполняемый файл, собранный или скачанный на предыдущем шаге
задания, задайте входной параметр `binary`.

## Выходные параметры {#github-action-outputs}

`output`
:  Путь к результату сборки. Это значение входного параметра `output`.

## Инструменты для диаграмм {#github-action-tools}

Выберите инструменты для типов диаграмм, которые содержит документ:

- Для диаграмм PlantUML требуется `plantuml: true`. PlantUML требует наличия
  Java на исполнителе. На исполнителях Ubuntu, размещённых в GitHub, Java уже
  установлена.
- Для диаграмм D2 требуется `d2: true`.
- Для диаграмм Typst требуется `typst: true` или формат вывода `pdf`.
- Для диаграмм Draw.io требуется `drawio: true`. Действие устанавливает Draw.io
  и Xvfb с помощью `sudo apt-get`, а Draw.io работает на виртуальном дисплее.
- Для диаграмм Mermaid не требуется входной параметр при форматах вывода `page`,
  `site`, `pdf` и `typst`. Формат вывода `docx` отрисовывает диаграммы Mermaid
  только с помощью Mermaid CLI (`mmdc`). Если `format` имеет значение `docx`,
  действие устанавливает Mermaid CLI с помощью `npm`. На исполнителе должен быть
  установлен Node.js версии 22.13 или новее. На исполнителях Ubuntu, размещённых
  в GitHub, Node.js уже установлен. Чтобы установить Mermaid CLI для шага
  `publish gdoc` или для темы, в которой параметр темы `mermaid` имеет значение
  по умолчанию `svg`, задайте `mermaid: true`. См. [Mermaid
  CLI](../install.md#install-mermaid) в главе «Установка».

Действие устанавливает фиксированные версии инструментов: PlantUML 1.2026.10, D2
0.9.0, Typst 0.15.1, Draw.io 32.7.4 и Mermaid CLI 12.2.0.

Действие не устанавливает шрифты. PlantUML и Mermaid измеряют текст с помощью
шрифтов исполнителя. См. [Шрифты для диаграмм](../install.md#diagram-fonts) в
главе «Установка».

У действия нет входного параметра для кэша артефактов. При каждом запуске на
новом исполнителе отрисовываются все диаграммы.

## Другие команды Docbake в задании {#github-action-more-commands}

У действия есть входные параметры только для флагов `-f`, `-i`, `-o`, `-b` и
`-t`. Для `--theme-set`, `--meta` и `--broken-links` входных параметров нет.

Действие добавляет `docbake` и установленные инструменты в `PATH` для
последующих шагов задания. Поэтому шаг `run` может использовать все флаги и все
команды. В этом примере действие собирает сайт, а затем в сайт добавляется
PDF-файл:

~~~yaml
steps:
  - uses: actions/checkout@v7
  - uses: growler/docbake@v0.5.0
    with:
      format: site
      input: handbook/index.md
      output: site
      typst: true
  - run: docbake check -f pdf -i handbook/index.md
  - run: docbake build -f pdf -i handbook/index.md -o site/handbook.pdf
~~~

## Другие системы CI {#github-action-other-ci}

В другой системе CI выполните те же две команды, что и действие: сначала
`docbake check`, затем `docbake build`. В `PATH` задания должны быть `docbake` и
инструменты для диаграмм, которые использует документ. См. [Внешние
инструменты](../install.md#external-tools) в главе «Установка».

Это задание GitLab CI/CD скачивает исполняемый файл релиза для Linux x64,
сравнивает контрольную сумму и собирает документ в формате вывода `site`. Образ
задания должен содержать `curl`, `sha256sum` и `tar`.

~~~yaml
docs:site:
  stage: build
  variables:
    DOCBAKE_URL: https://github.com/growler/docbake/releases/download/v0.5.0
  before_script:
    - curl -fsSLO "$DOCBAKE_URL/docbake-linux-amd64.tar.gz"
    - curl -fsSLO "$DOCBAKE_URL/SHA256SUMS"
    - grep ' docbake-linux-amd64.tar.gz$' SHA256SUMS | sha256sum -c -
    - tar xzf docbake-linux-amd64.tar.gz
  script:
    - ./docbake check -f html -i handbook/index.md
    - ./docbake build -f site -i handbook/index.md -o public
  artifacts:
    paths:
      - public/
~~~

Для PDF-файла установите Typst в задании и используйте `check -f pdf` и `build
-f pdf`. Для публикации в Confluence задайте переменную `CONFLUENCE_TOKEN` в
настройках CI/CD и выполните `docbake publish confluence`. Для Confluence Cloud
также задайте переменную `CONFLUENCE_EMAIL`.

## См. также {#github-action-related}

- [Командная строка](cli.md) — команды `check` и `build`, которые выполняет
  действие.
- [Публикация](publish.md) — команды `publish` и учётные данные.
- [Внешние инструменты](../install.md#external-tools) в главе «Установка» —
  внешние инструменты для вывода в PDF и для диаграмм.
