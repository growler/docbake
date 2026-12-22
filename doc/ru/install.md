---
lang: ru-RU
source: ../en/install.md 9fd7199dbc9cfc05d2b83a1b6cda5d3fd90f6248
---
# Установка {#installation}

Docbake — это один исполняемый файл: `docbake` или `docbake.exe` в Windows. В
этой главе описано, как установить Docbake и какие внешние инструменты нужны для
вывода в PDF и для диаграмм.

Для главы [Быстрый старт](quick-start.md) нужны Docbake и, для шага с PDF,
Typst:

1. Установите Docbake одним из способов из раздела [Установка
   Docbake](#install-docbake).
2. Выполните проверку из раздела [Проверка работы Docbake](#install-verify).
3. Установите [Typst](#install-typst).

Остальные разделы прочитайте, когда будете добавлять диаграммы в документ.
Одного Docbake достаточно для форматов вывода `page`, `site`, `docx`, `markdown`
и `typst`.

## Установка Docbake {#install-docbake}

Используйте один из следующих способов:

- Homebrew в macOS и Linux
- Cargo в любой системе с установленным Rust
- Архив выпуска в Linux, macOS и Windows
- Nix
- Пакет Debian, который вы собираете из исходного кода

### Homebrew {#install-homebrew}

Формула [Homebrew] содержит бинарные файлы для macOS (Apple silicon и Intel) и
Linux (x86-64 и ARM64). Homebrew устанавливает пакеты только из доверенных
tap-репозиториев. Сначала добавьте tap-репозиторий в доверенные:

~~~
$ brew trust growler/tap
$ brew install growler/tap/docbake
~~~

Формула также устанавливает Typst, который Docbake использует для вывода в PDF.
Чтобы в том же шаге установить инструменты для диаграмм, добавьте один или
несколько из следующих параметров:

`--with-plantuml`
:  PlantUML

`--with-mermaid-cli`
:  Интерфейс командной строки Mermaid (Mermaid CLI)

`--with-d2`
:  D2

~~~
$ brew install growler/tap/docbake --with-plantuml --with-d2
~~~

### Cargo {#install-cargo}

Docbake доступен как крейт Rust на
[crates.io](https://crates.io/crates/docbake). Для сборки нужен Rust 1.91 или
новее.

~~~
$ cargo install docbake
~~~

Чтобы установить Docbake из локальной копии репозитория с исходным кодом,
перейдите в каталог репозитория и выполните следующую команду:

~~~
$ cargo install --path .
~~~

### Архив выпуска {#install-release}

Каждый [выпуск](https://github.com/growler/docbake/releases) содержит по одному
архиву для каждой платформы и файл `SHA256SUMS` с контрольными суммами:

`docbake-linux-amd64.tar.gz`
:  Linux, x86-64

`docbake-linux-arm64.tar.gz`
:  Linux, ARM64

`docbake-darwin-arm64.tar.gz`
:  macOS, Apple silicon

`docbake-darwin-amd64.tar.gz`
:  macOS, Intel

`docbake-windows-amd64.zip`
:  Windows, x86-64

1. Скачайте архив для вашей платформы и файл `SHA256SUMS` в один каталог.

2. Сравните контрольную сумму архива со значением в `SHA256SUMS`. В Linux
   выполните следующую команду:

   ~~~
   $ sha256sum --check --ignore-missing SHA256SUMS
   docbake-linux-amd64.tar.gz: OK
   ~~~

   В macOS используйте команду `shasum -a 256 --check --ignore-missing
   SHA256SUMS`.

3. Распакуйте архив. Он содержит только исполняемый файл.

   ~~~
   $ tar xzf docbake-linux-amd64.tar.gz
   ~~~

   В Windows распакуйте ZIP-файл средствами Windows.

4. Переместите исполняемый файл в каталог, который указан в переменной окружения
   `PATH`.

### Nix {#install-nix}

Репозиторий с исходным кодом — это флейк Nix. Он содержит пакет
`packages.<system>.default` и оверлей `overlays.default`. Пакет добавляет Typst,
D2, PlantUML и Mermaid CLI в `PATH` для Docbake. Если тот же инструмент есть в
вашем `PATH`, Docbake использует ваш экземпляр. Пакет не включает Draw.io.

Чтобы запустить Docbake без установки:

~~~
$ nix run github:growler/docbake -- --version
~~~

Чтобы установить Docbake в свой профиль:

~~~
$ nix profile add github:growler/docbake
~~~

В некоторых версиях Nix эта команда называется `nix profile install`.

Чтобы установить Docbake в системе NixOS, которую вы настраиваете с помощью
флейка, добавьте флейк Docbake как входную зависимость. Затем добавьте оверлей
`overlays.default` в `nixpkgs.overlays`, а пакет `pkgs.docbake` — в
`environment.systemPackages`:

~~~nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    docbake.url = "github:growler/docbake/v0.6.0";
    docbake.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    { nixpkgs, docbake, ... }:
    {
      nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          ./configuration.nix
          (
            { pkgs, ... }:
            {
              nixpkgs.overlays = [ docbake.overlays.default ];
              environment.systemPackages = [ pkgs.docbake ];
            }
          )
        ];
      };
    };
}
~~~

Оверлей собирает Docbake с помощью набора инструментов Rust из вашего nixpkgs.
Строка `docbake.inputs.nixpkgs.follows` задаёт для флейка Docbake тот же
nixpkgs, что и в вашей системе. Замените `myhost` именем хоста вашей системы, а
`v0.6.0` — тегом выпуска, который вы используете.

### Пакет Debian {#install-debian}

Репозиторий с исходным кодом содержит файлы для сборки пакета Debian для
архитектуры `amd64`. В выпуски этот пакет не входит. Для его сборки нужна
система Debian или Ubuntu с установленными `dpkg-dev`, `debhelper` и Rust.

В локальной копии репозитория с исходным кодом выполните следующую команду:

~~~
$ make debian-package
~~~

Команда записывает файл `docbake_0.6.0_amd64.deb` в каталог `target`. Пакет
устанавливает `/usr/bin/docbake`. Внешние инструменты он не устанавливает.

### Проверка работы Docbake {#install-verify}

Выполните следующую команду:

~~~
$ docbake --version
docbake 0.6.0
~~~

Если оболочка не находит команду, убедитесь, что каталог с исполняемым файлом
указан в `PATH`.

## Внешние инструменты {#external-tools}

Docbake вызывает внешний инструмент, чтобы создать PDF-файл и отрисовать
диаграмму. В таблице указано, когда нужен каждый инструмент.

Table: Внешние инструменты {#install-tools-table}

| Инструмент  | Команда    | Необходим для                                      |
| ----------- | ---------- | -------------------------------------------------- |
| Typst       | `typst`    | Формата вывода `pdf` и диаграмм Typst              |
| PlantUML    | `plantuml` | Диаграмм PlantUML. Для PlantUML нужна Java.        |
| Mermaid CLI | `mmdc`     | Диаграмм Mermaid при выводе в DOCX и в Google Docs |
| D2          | `d2`       | Диаграмм D2                                        |
| Draw.io     | `drawio`   | Диаграмм Draw.io                                   |

Docbake находит каждый инструмент по имени команды в каталогах, которые указаны
в переменной окружения `PATH`. В Docbake нет флага или параметра, который задаёт
другое расположение.

Если инструмента нет в `PATH`, Docbake показывает одно из следующих сообщений:

- Если это инструмент для диаграмм, выводится сообщение `cannot find binary
  path`. В сообщении нет имени инструмента.

- Если это Typst, команда `build -f pdf` останавливается. Сообщение об ошибке
  начинается со следующей строки:

  ~~~
  Error: failed to start `typst compile`
  ~~~

Команда `build` и команда проверки по-разному реагируют на отсутствие
инструмента для диаграмм. О команде `build` см. раздел [Сборка
документа](builder/cli.md#build), о команде проверки — раздел [Проверка
документа (`check`)](builder/cli.md#check).

### Typst {#install-typst}

Docbake вызывает [Typst](https://typst.app/) в следующих случаях:

- Чтобы скомпилировать PDF-файл в формате вывода `pdf`.
- Чтобы отрисовать диаграмму Typst при выводе в HTML, DOCX и на страницу
  Confluence. При выводе в PDF исходный код диаграммы на Typst попадает
  непосредственно в документ.

Формат вывода `typst` записывает только файл с исходным кодом Typst. Он не
вызывает Typst.

Установите Typst с помощью менеджера пакетов, например `brew install typst`.
Также можно скачать исполняемый файл со страницы [выпусков
Typst](https://github.com/typst/typst/releases/latest). Затем поместите его в
каталог, который указан в `PATH`.

### PlantUML и Java {#install-plantuml}

Docbake вызывает команду `plantuml`, чтобы отрисовать диаграммы
[PlantUML](https://plantuml.com/). Эту команду устанавливает менеджер пакетов,
например `brew install plantuml`.

На [странице загрузки PlantUML](https://plantuml.com/download) доступны файлы
архива Java (JAR). Docbake не запускает JAR-файлы. Если вы используете JAR-файл,
поместите в `PATH` исполняемый файл с именем `plantuml`. Этот файл должен
запускать JAR-файл с помощью Java.

Для PlantUML нужна среда выполнения Java. Чтобы узнать установленную версию,
выполните следующую команду:

~~~
$ java -version
~~~

Если Java не установлена, установите OpenJDK с помощью менеджера пакетов вашей
системы или скачайте установщик с сайта [Adoptium](https://adoptium.net/).

### Mermaid CLI {#install-mermaid}

Команда [Mermaid CLI](https://github.com/mermaid-js/mermaid-cli) — `mmdc`. Она
нужна для вывода в DOCX и для команды `publish gdoc`. При выводе в HTML она
используется только с `--theme-set mermaid=svg`, и нужна версия 10.9.0 или
новее. Для такого вывода в HTML, для вывода в PDF и на страницу Confluence
команда `mmdc` необязательна, потому что в Docbake есть встроенный модуль
отрисовки Mermaid. См. раздел [Mermaid](markdown/diagrams.md#mermaid-diagrams).

Установите Mermaid CLI с помощью менеджера пакетов, например `brew install
mermaid-cli` или `npm install -g @mermaid-js/mermaid-cli`.

:::warning
Команда `build -f docx` не останавливается, если команда `mmdc` не установлена.
Перед сборкой выполните `check -f docx`. Проверка завершается с ошибкой, если
`mmdc` нет в `PATH`. См. раздел [Проверка документа
(`check`)](builder/cli.md#check).
:::

### D2 {#install-d2}

Docbake вызывает команду `d2`, чтобы отрисовать диаграммы
[D2](https://d2lang.com/). Установите D2 с помощью менеджера пакетов, например
`brew install d2`. Также можно скачать его со страницы [выпусков
D2](https://github.com/terrastruct/d2/releases/latest).

### Draw.io {#install-drawio}

Docbake вызывает команду `drawio`, чтобы преобразовать файлы
[Draw.io](https://www.drawio.com/). Эта команда входит в настольное приложение
Draw.io. Скачайте приложение с сайта
[get.diagrams.net](https://get.diagrams.net/) или установите его с помощью
менеджера пакетов, например `brew install --cask drawio`.

Для вывода в HTML нужен Draw.io версии 30.3.13 или новее, потому что Docbake
использует параметр `--theme` команды `drawio`.

Приложению Draw.io нужен дисплей. В системе Linux без дисплея запускайте его
через виртуальный дисплей, например `xvfb-run`. GitHub Action делает это за вас.
См. раздел [Инструменты для
диаграмм](builder/github-action.md#github-action-tools).

## Шрифты для диаграмм {#diagram-fonts}

PlantUML и Mermaid рассчитывают размер каждого блока по шрифтам, которые
установлены на компьютере. Встроенная тема указывает им использовать шрифт без
засечек и моноширинный шрифт выбранного набора шрифтов. Если эти шрифты не
установлены, текст может оказаться шире своего блока.

Установите шрифт без засечек и моноширинный шрифт вашего набора шрифтов на
компьютер, на котором вы собираете документ. Для набора шрифтов `academic`,
который используется по умолчанию, это PT Sans и PT Mono. Например, в Debian и
Ubuntu пакет `fonts-ibm-plex` содержит шрифты набора `corporate`.

О шрифтах каждого набора см. раздел [Наборы
шрифтов](builder/themes.md#themes-font-sets). О темах диаграмм см. раздел [Темы
диаграмм](builder/theme-dev.md#diagram-themes).

## См. также {#installation-related}

- [Быстрый старт](quick-start.md) — первый документ.
- [Диаграммы](markdown/diagrams.md) — языки диаграмм и их синтаксис.
- [GitHub Action](builder/github-action.md) — Docbake и инструменты в конвейере
  непрерывной интеграции (CI).

[Homebrew]: https://brew.sh/ "Homebrew — менеджер пакетов для macOS и Linux"
