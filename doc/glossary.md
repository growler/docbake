Use formal address. Keep product names and format names in English. The built-in
theme shows its labels (for example "On this page", "Note", "Warning") in the
language of the document. When a sentence names such a label as the output shows
it, write the label of the target language from the list below. When a sentence
names the English label, for example "In English, the default titles are", keep
the English text. The text of a link to a heading must be the same as the
translated text of that heading. A sentence that names a file of this guide in
the en directory must name the same file in the target directory.

:ru-RU
:   Use the quotation marks « » and the dash « — ». Always write the letter ё.
    Translate the text of `markdown` code blocks and the result boxes of the
    examples in the same way. Write each heading as a noun phrase, for example
    «Публикация документа», not «Опубликуйте документ». A link to a chapter is
    «глава», a link to a section is «раздел»: write «См. главу «X»» or «См.
    раздел «X»». The Markdown attribute title of a link or an image is
    «заголовок ссылки» or «атрибут title», never bare «заголовок», because
    «заголовок» is a heading. Use «название» for the title of a document, a
    page, or a caption. A list item is «элемент списка». Use «хост», not «узел»,
    for a computer. The labels of the built-in theme: Note «Примечание», Warning
    «Предупреждение», Important «Важно», Caution «Внимание», Tip «Совет»,
    Related «См. также», Table «Таблица», Figure «Рисунок», Listing «Листинг»,
    Contents «Содержание», Version «Версия», On this page «На этой странице»,
    Previous «Назад», Next «Далее», Search… «Поиск…», No results «Ничего не
    найдено».

:es-ES
:   Use the Spanish of Spain. Address the reader with tú, not usted, and with
    vosotros for more than one reader: write «Consulta», «Ejecuta», «puedes».
    This rule replaces the rule of formal address. Use the quotation marks « »,
    and “ ” for a quotation in a quotation. Use the dash « — » for an inserted
    phrase. Write the opening marks ¿ and ¡. Write each heading as an infinitive
    or a noun phrase, for example «Previsualizar un documento» or «Formatos de
    salida», not «Previsualiza un documento». A link to a chapter is «capítulo»,
    a link to a section is «sección»: write «Consulta el capítulo «X»» or
    «Consulta la sección «X»». «Encabezado» is a heading. Use «título» for the
    title of a document, a page, an admonition, or a caption. The Markdown
    attribute title of a link or an image is «atributo title», never bare
    «título». A list item is «elemento de lista». Use «host», not «nodo», for a
    computer. The labels of the built-in theme: Note «Nota», Warning
    «Advertencia», Important «Importante», Caution «Precaución», Tip «Consejo»,
    Related «Temas relacionados», Table «Tabla», Figure «Figura», Listing
    «Listado», Contents «Índice», Version «Versión», On this page «En esta
    página», Previous «Anterior», Next «Siguiente», Search… «Buscar…», No
    results «Sin resultados».

# handbook

The example project of this guide, a handbook for a team. «Справочник» means a
reference.

:ru-RU

    руководство для команды
    руководства для команды
    руководству для команды
    руководством для команды
    руководстве для команды

:es-ES

    manual
    manuales

# Docbake

The product name.

:*

    Docbake

# Mermaid CLI

The product name of the Mermaid command-line tool (mmdc).

:*

    Mermaid CLI

# Google Docs

The product name.

:*

    Google Docs
    !Google Документы

# Google Drive

The product name.

:*

    Google Drive
    !Google Диск

# On this page

A label that the built-in theme shows in English for each language.

:*

    On this page
    !На этой странице

# front matter

The YAML block between the --- lines at the start of a Markdown file.

:ru-RU

    блок метаданных
    блока метаданных
    блоку метаданных
    блоком метаданных
    блоке метаданных
    блоки метаданных
    блоков метаданных
    front matter
    !вводный блок
    !вводного блока
    !вводном блоке
    !вводным блоком
    !вводные метаданные
    !вводных метаданных
    !вводными метаданными
    !метаданные в начале файла
    !метаданные в начале документа
    !метаданных в начале файла
    !метаданных в начале документа

:es-ES

    metadatos iniciales
    front matter
    !materia frontal
    !materia preliminar

# output format | output formats

The format that the build makes: page, site, pdf, typst, docx, markdown. The
chapter title is «Форматы вывода».

:ru-RU

    формат вывода
    формата вывода
    формату вывода
    форматом вывода
    формате вывода
    форматы вывода
    форматов вывода
    форматам вывода
    форматами вывода
    форматах вывода
    !выходной формат
    !выходного формата
    !выходном формате
    !выходным форматом
    !выходные форматы
    !выходных форматов
    !выходных форматах
    !выходным форматам

:es-ES

    formato de salida
    formatos de salida

# Quick start

The title of the chapter quick-start.md.

:ru-RU

    Быстрый старт
    Быстрого старта
    Быстром старте
    !краткое руководство
    !краткого руководства
    !кратком руководстве

:es-ES

    Inicio rápido
    inicio rápido
    !guía rápida

# Related topics

The heading of the list of related chapters at the end of a chapter.

:ru-RU

    См. также
    !Связанные темы
    !Смежные темы
    !Связанные разделы

:es-ES

    Temas relacionados
    !tópicos relacionados

# admonition | admonitions

A marked box for a note, a tip, a warning, or a caution. The word «примечание»
alone is the type note.

:ru-RU

    блок примечания
    блока примечания
    блоку примечания
    блоком примечания
    блоке примечания
    блоки примечаний
    блоков примечаний
    блокам примечаний
    блоками примечаний
    блоках примечаний
    !выделенный блок
    !выделенных блоков
    !блок уведомления
    !блоки уведомлений
    !блоков уведомлений

:es-ES

    aviso
    avisos
    !admonición
    !admoniciones
    !amonestación
    !amonestaciones

# variant | variants

A named version of the document, set by the if-variant attribute and the
variants parameter. Do not use «версия»: «версия» is the version parameter.

:ru-RU

    вариант
    варианта
    варианту
    вариантом
    варианте
    варианты
    вариантов
    вариантам
    вариантами
    вариантах

:es-ES

    variante
    variantes

# render | renders | rendered | rendering

Diagrams: a diagram tool makes an image from the diagram source.

:ru-RU

    отрисовывает
    отрисовывать
    отрисовать
    отрисовка
    отрисовки
    отрисовку
    отрисовкой
    отрисованный
    отрисованная
    отрисованное
    отрисованные
    отрисованную
    отрисованных
    !визуализирует
    !визуализировать
    !визуализация
    !визуализации
    !визуализированную

:es-ES

    renderiza
    renderizan
    renderizar
    renderizado
    renderizados
    renderizada
    renderizadas

# render | renders | rendered | rendering

Templates and theme files: Docbake processes a Tera template with the context.

:ru-RU

    обрабатывает
    обрабатывать
    обработать
    обработка
    обработки
    обработанный
    обработанные

:es-ES

    renderiza
    renderizan
    renderizar
    renderizado
    renderizados
    renderizada
    renderizadas

# diagram tool | diagram tools

A program that renders a diagram: PlantUML, Mermaid CLI, D2, Draw.io, Typst.

:ru-RU

    инструмент для диаграмм
    инструмента для диаграмм
    инструментом для диаграмм
    инструменты для диаграмм
    инструментов для диаграмм
    инструментам для диаграмм
    инструментами для диаграмм
    !средство создания диаграмм
    !средства создания диаграмм
    !инструмент для работы с диаграммами
    !инструменты для работы с диаграммами
    !инструментов для работы с диаграммами
    !инструмент для обработки диаграмм
    !инструменты для обработки диаграмм

:es-ES

    herramienta de diagramas
    herramientas de diagramas

# fenced div | fenced divs

The ::: block of Markdown.

:ru-RU

    ограждённый блок div
    ограждённого блока div
    ограждённому блоку div
    ограждённым блоком div
    ограждённом блоке div
    ограждённые блоки div
    ограждённых блоков div
    ограждёнными блоками div
    !огороженный блок
    !огороженные блоки
    !огороженных блоков
    !ограждённый div
    !ограждённого div
    !ограждённым div
    !ограждённом div

:es-ES

    div delimitado
    divs delimitados
    !div cercado
    !divs cercados

# inline markup

Emphasis, code spans, links, and other markup inside a paragraph. «Встроенный»
is built-in, for example the built-in theme.

:ru-RU

    строчная разметка
    строчной разметки
    строчную разметку
    строчной разметкой
    !встроенная разметка
    !встроенной разметки
    !встроенную разметку
    !встроенной разметкой

:es-ES

    marcado en línea
    !marcado integrado

# inline HTML

:ru-RU

    строчный HTML
    строчного HTML
    строчном HTML
    !встроенный HTML
    !встроенного HTML

:es-ES

    HTML en línea
    !HTML integrado

# inline image | inline images

An image inside a line of text.

:ru-RU

    строчное изображение
    строчного изображения
    строчному изображению
    строчные изображения
    !встроенное изображение
    !встроенного изображения
    !встроенному изображению
    !встроенные изображения

:es-ES

    imagen en línea
    imágenes en línea
    !imagen integrada
    !imágenes integradas

# line break | line breaks | hard line break | hard line breaks

A break inside a paragraph. «Перенос» is the wrap of long lines.

:ru-RU

    разрыв строки
    разрыва строки
    разрывом строки
    разрывы строк
    разрывов строк
    принудительный разрыв строки
    принудительные разрывы строк
    !перенос строки
    !переноса строки
    !переносы строк
    !принудительный перенос строки
    !принудительные переносы строк

:es-ES

    salto de línea
    saltos de línea
    salto de línea forzado
    saltos de línea forzados

# grid table | grid tables

:ru-RU

    таблица с сеткой
    таблицы с сеткой
    таблице с сеткой
    таблицу с сеткой
    таблицей с сеткой
    таблиц с сеткой
    таблицах с сеткой
    !таблица-сетка
    !таблицы-сетки
    !таблице-сетке
    !таблиц-сеток

:es-ES

    tabla de cuadrícula
    tablas de cuadrícula

# link target | link targets

The URL or the path of a link.

:ru-RU

    цель ссылки
    цели ссылки
    целью ссылки
    цель
    !объект назначения
    !объекта назначения
    !объектом назначения
    !объекты назначения
    !объектов назначения

:es-ES

    destino del enlace
    destino de enlace
    destino de un enlace
    destino de cada enlace
    destinos de enlace
    destinos de enlaces
    destinos de los enlaces
    !objetivo del enlace
    !objetivo de enlace
    !objetivo de un enlace
    !objetivos de enlace
    !objetivos de los enlaces

# reference link | reference links

A link of the form [text][label].

:ru-RU

    ссылка по метке
    ссылки по метке
    ссылку по метке
    ссылкой по метке
    ссылок по метке
    !ссылочная ссылка
    !ссылочные ссылки
    !ссылочной ссылки
    !ссылочных ссылок

:es-ES

    enlace de referencia
    enlaces de referencia

# language tag | language tags

A BCP 47 tag, for example ru-RU.

:ru-RU

    тег языка
    тега языка
    тегом языка
    теге языка
    теги языка
    !языковая метка
    !языковой метки
    !языковую метку
    !языковой меткой
    !метка языка
    !метки языка

:es-ES

    etiqueta de idioma
    etiqueta del idioma
    etiquetas de idioma

# Internet standard

:ru-RU

    интернет-стандарт
    интернет-стандартом
    !международный стандарт
    !международным стандартом

:es-ES

    estándar de Internet
    !estándar internacional

# word processor

Microsoft Word, LibreOffice Writer, Google Docs.

:ru-RU

    текстовый процессор
    текстового процессора
    текстовом процессоре
    !текстовый редактор
    !текстового редактора

:es-ES

    procesador de textos
    procesador de texto
    procesadores de textos
    !editor de textos
    !editor de texto

# content delivery network

:ru-RU

    сеть доставки контента
    сети доставки контента
    !сеть доставки содержимого
    !сети доставки содержимого

:es-ES

    red de distribución de contenidos
    red de distribución de contenido
    !red de entrega de contenidos
    !red de entrega de contenido

# dot notation

:ru-RU

    запись через точку
    записи через точку
    !точечная нотация
    !точечную нотацию
    !точечной нотации

:es-ES

    notación con puntos
    notación de puntos

# progress messages

:ru-RU

    сообщения о ходе выполнения
    сообщений о ходе выполнения
    !сообщения о ходе работы

:es-ES

    mensajes de progreso
    mensaje de progreso

# agent translator | agent translators

:ru-RU

    переводчик-агент
    переводчика-агента
    переводчиком-агентом
    !агентный переводчик
    !агентного переводчика
    !агентным переводчиком

:es-ES

    traductor agente
    traductores agente
    !traductor agéntico
    !traductores agénticos

# API translator | API translators

:ru-RU

    переводчик API
    переводчика API
    переводчиком API
    !API-переводчик
    !API-переводчика

:es-ES

    traductor API
    traductores API

# placeholder | placeholders

:ru-RU

    заполнитель
    заполнителя
    заполнители
    заполнителей
    !подстановочное обозначение
    !подстановочного обозначения
    !подстановочные обозначения

:es-ES

    marcador de posición
    marcadores de posición
    !comodín
    !comodines

# runner | runners

A machine that runs a GitHub Actions job.

:ru-RU

    исполнитель
    исполнителя
    исполнители
    исполнителей
    исполнителях

:es-ES

    ejecutor
    ejecutores
