# Реестр задач Lay

Здесь хранится текущий статус каждой жалобы. В карточках, протоколах и отчётах
хранятся подробности. При смене чата, сборки или исполнителя продолжать по
номеру TD. [Рабочая запись](../docs/development/lay2-handoff.md) указывает,
с какого шага продолжить. [Старый журнал](#архив) сохраняет историю.

[Ввод](#ближайшие-проверки-ввода) · [Окна и терминалы](#поля-терминалы-и-отображение) ·
[Автокоррекция](#автокоррекция-и-раскладка) · [Обращения](#обращения-с-прежними-исправлениями) ·
[Отложенные](#отложенные-сценарии-и-пожелания) · [Разработка](#инструменты-разработки)

## Как вести реестр

1. **При обращении или находке во время работы** найти строку по наблюдаемому
   сбою, полю и [классу проверки](../tests/manual/window_checklist.md#как-расширять-класс-проверок).
   Сразу сохранить пример, ожидание и первое расхождение. Новое приложение
   или слово дописать в тот же класс. Для иного требования взять следующий
   свободный номер TD. Номера не переиспользовать. Если у дефекта уже есть
   карточка или issue, сослаться на неё.
2. **При разборе** указать, поймала бы дефект текущая проверка и чего ей
   не хватает. Сохранить исходный пример, второй пример того же класса и
   соседний случай, который должен остаться рабочим. Расширить саму проверку
   при согласованном ожидании. Имя сценария в таблице само по себе
   подтверждает только связь с проверкой.
3. **По ходу работы** обновлять строку при каждом изменении статуса. В
   связанной записи оставить дату, сборку, среду, поле, первый неверный шаг,
   установленную причину или «неизвестна», ссылку на правку и результат до
   и после неё. Для сбоя в окне нужна проверка именно этого поля и затронутых
   соседних маршрутов. Пропущенный или заблокированный опыт остаётся открытым.
4. **Перед передачей работы и выпуском** сверить новые находки, отложенные
   строки и открытые Issues. В [список выпуска](../DEVELOPMENT.md#release-checklist)
   включать проверенные причины по одному разу. Если несколько строк имеют
   общую причину, связать их с основным TD и сохранить все сценарии.
   После публикации добавить версию, ссылку на релиз и результаты проверки.
   При повторении открыть прежний TD, сохранив предыдущую версию и доказательства.

**Путь дефекта** — Заявлен → Воспроизведён → Причина найдена → Исправлен →
Проверен → Закрыт. «Исправлен» означает наличие правки. «Проверен» требует
успешной проверки в заявленном объёме. Для «Закрыт» у продуктового исправления
нужны также опубликованный релиз и проверка обновления. Если сбой уже устранён
раньше, указать тот выпуск и свежую проверку без повторного зачёта.
«Перепроверить» означает, что есть прежние данные, но не хватает актуального
подтверждения. «Отложен» сохраняет причину паузы и условие возврата.
Для внутренних задач достаточно ссылки на принятый результат и его проверку.

### Шаблон строки

```text
| TD-… | Заявлен | Класс или пробел в покрытии · где, действие → ожидание | Факт, версия или источник, следующая проверка |
```

## Ближайшие проверки ввода

Сверка 18 декабря 2026 года. [Выпуск 1.0.173](https://github.com/radislabus-star/lay-public/releases/tag/v1.0.173)
дал 207 успешных попыток из 216. Девять отказов этой серии относятся к
TD-171 и TD-172. Результаты [отдельных опытов P58](../docs/architecture/runtime-stabilization-2026-09-26.md#итог-p58-на-mini)
и [прежних серий](../docs/development/lay2-handoff.md#2026-12-16--k1-backlog-by-failed-transition)
учтены отдельно. Порядок внутри разделов задаёт приоритет разбора.

| Номер | Статус | Класс и ожидание | Наблюдение и следующий шаг |
|---|---|---|---|
| TD-171 | Проверен | DS01 · GNOME Wayland, Double Shift в пустом поле → «я», обратно → «z» | Mini, тестовая сборка `7a6345fb`. При прежней проверке 0/24, после правки 24/24. Всего 96/96 с расширением на десять полей, возврат фокуса, GTK4 и Qt6. Смежные проверки 30/30. [Журнал](../docs/development/td121-core-experiments.md#2026-12-18--td-171--gnome-preflight). Остались выпуск и проверка обновления. |
| TD-172 | Закрыт | DS08, DS15/16 · Plasma, восемь ДШ во время набора и после пробела | Ошибка стенда. Во всех трёх отказах 1.0.173 проверка требовала заменить движок при открытой композиции. Сохранены исходные результаты. Исправлена [проверка режима](../tests/manual/browser_ime_standard.md#проверка-режима-plasma). На Mini 16/16 сценариев и 108/108 переходов. [Журнал](../docs/development/td121-core-experiments.md#2026-12-18--td-172--plasma-ds08). В число исправлений продукта не входит. |
| TD-173 | Проверен | DS04 · Firefox, «првиет» → «привет» → отмена → повтор | Mini, Plasma X11 XRDP. Firefox 6/8 в P58, оба отказа воспроизведены на 7a6345fb. На ca15e019 Firefox 8/8 и Chrome 8/8. После отмены с неизменной длиной IBus пропускал уведомление. [Адаптер Firefox](../src/bin/lay_ibus_engine/kde/firefox/spelling_return.rs) сверяет объект и полный текст. [Подтверждения и границы](../docs/development/lay2-handoff.md#2026-12-19--td-173--firefox-ds04). До публикации и проверки обновления остаётся в статусе «Проверен». |
| TD-174 | Проверен | DS05 · Firefox, фрагменты выключены, `ghbdtn` + Space → два жеста | Mini, Plasma X11 XRDP. Отключены 5/6 → 6/6, включены 6/6. Дополнительно 12/12 с разным темпом, включая пять подтверждённых чтений после Reset. Два прежних отказа DS04 прошли. [Доказательства](../docs/architecture/runtime-stabilization-2026-09-26.md#2026-12-19--td-174--firefox-ds05-on-plasma-x11). Третий жест через демон относится к TD-215. |
| TD-175 | Частично | VIS01, TAB01, DS05 · WezTerm с Bash из обычного меню → IME работает с первой буквы | 31e66ae3, Plasma XRDP. Штатный клиент 3/3 по тексту, подсказка видна на 15/15 кадрах и исчезает при уходе фокуса. VIS01 не пройден из-за цвета префикса (TD-160). Из трёх запусков F один не получил XIM. У новой версии собственные отказы TD-217. [Карточка](wezterm-native-preedit-followup-2026-10-26.md). |
| TD-176 | Воспроизведён | [№83](https://github.com/radislabus-star/lay-public/issues/83) · GNOME Remote Desktop, ручная команда выполняется один раз | 19 декабря, один IME. GTK3 через ibus и Wayland получил оба Shift, оба пробела дошли при выключенной автоматике. Действия нет в 3/3. Отдельная команда вернула 3/3 делегирования точного хвоста без доступного захвата и uinput. Не заменять их вторым детектором. [Доказательства](../docs/development/td121-core-experiments.md#td-176-gnome-remote-desktop). |

## Поля, терминалы и отображение

| Номер | Статус | Класс и ожидание | Наблюдение и следующий шаг |
|---|---|---|---|
| TD-177 | Перепроверить | TAB02 · поиск на странице Chrome №2, `привет пров` → Tab → два жеста | P30, 39/40. Страница показывала 16 символов, Lay видел 11. Сверить первое и второе слово с обычным полем. [Сценарий](../tests/manual/window_checklist.md#tab02--принятое-продолжение-и-состояние-поля). |
| TD-178 | Перепроверить | DS03, EDIT01 · поиск Chrome, переворот → буква → Backspace → повтор | SEARCH-01, оставался лишний символ или выделение. Проверить курсор до повтора. Отдельно различать адресную строку, поиск на странице и поле URL. |
| TD-179 | Заявлен | DS15, DS16 · WhatsApp Web, при видимой подсказке переворачивается только набранное | По жалобе жест не меняет слово. Нет подтверждения в настоящих черновиках CHWA-01 и FFWA-01. Проверить первое и второе слово, затем TAB01/02 без отправки. |
| TD-180 | Перепроверить | TAB01/02 · GTK 4 и Qt 6 в Plasma XRDP, переворот сразу после Tab | В bw9g и bw9q по пять отказов первого жеста. Зафиксировать принятие слова и проверить оба жеста в исходных полях. |
| TD-181 | Перепроверить | TAB03 · GTK 4, `пров` → Tab → Я → Backspace | Буква оставалась в 5/5 обычных попыток. Сравнить с синхронным тестовым вводом, проверить курсор. |
| TD-182 | Перепроверить | DS01, TAB01/02 · GNOME Text Editor в Plasma, новый файл | В прежней серии были отказы при смене языка и после Tab. Отделить невозможность подготовки поля от ошибки ввода. Проверить штатный запуск. |
| TD-214 | Воспроизведён | DS05 · Chrome без фрагментов, первый жест после Space | Mini XRDP, ca15e019. Четыре из четырёх полей оставили «привет ». Пустое поле и Tab прошли. Сопоставить с отдельным вторым жестом Firefox в TD-174. |
| TD-215 | Воспроизведён | DS05 · Firefox, третий жест с паузой после возврата через демон | В 4/4 полей Plasma XRDP при известном начале первый RPC завершился с кодом 1, второй с кодом 3, третий отклонён context_authority. Отдельный путь от Reset в TD-174. Mini, refresh-td174-ao-pause-f-off-tray.log, строки 1–4. |
| TD-216 | Воспроизведён | Plasma Wayland, XWayland WezTerm · TAB01/02 → Double Shift | Вложенный KWin на Mini, частный профиль без Wayland у WezTerm. xw5 на 4a637152. После Tab 2/2 отказа жеста, DS05 заблокирован до ввода. Проверить доставку от клавиатуры композитора к демону и совпадение раскладки с IBus. Не переносить результат на Plasma X11. [Подробности](wezterm-native-preedit-followup-2026-10-26.md). |
| TD-217 | Воспроизведён | Plasma XRDP, WezTerm 20261218 · жесты после Tab и пробела | На Mini в частном запуске f1-nightly первый жест после TAB01 оставил «проверка я», второй в DS05 оставил «ghbdtn z». TAB02 прошёл. Разделить обработку жеста и отсутствие XIM при запуске. [Данные](wezterm-native-preedit-followup-2026-10-26.md). На прежнем IME 4a637152 и на 31e66ae3 по 0/3 жестов в полном сценарии. Первый отказ в цепочке меняется. |
| TD-218 | Воспроизведён | Параллельная активация IME и владельцы IBus и D-Bus · проверить штатный запуск | В частном стенде GNOME ручной старт движка вместе с автоматическим от IBus создаёт два процесса. Получатель ManualToggleV3 без фокуса. 3/3 с расхождением, 3/3 без него при одной активации. Проявление на рабочих установках пока не доказано. [Разбор](../docs/development/td121-core-experiments.md#td-176-gnome-remote-desktop). |
| TD-183 | Перепроверить | DS04 · исходная замена «превет» до отмены | В пяти терминалах и части браузерных прогонов опечатка сохранилась. Оценить отдельно первичную замену, предыдущий ручной отказ и повтор в чистом профиле. До замены отмена не проверена. |
| TD-184 | Заявлен | DS02/03/07 · редакторы типа WeChat, сохранить первую букву после каждого переворота | [Жалоба](wechat-family-double-toggle-letter-loss-2026-10-27.md) пока без точного воспроизведения. Сравнить один, два и пять жестов до и после Space. |
| [TD-161](161-retain-observed-manual-suffix-across-layout-handoff.md) | Перепроверить | DS07 · Kitty в Plasma, «привет» без Space, пять быстрых жестов | В исходном режиме терминала сработал только первый жест. Подтвердить каждую замену в том же режиме, Bash использовать как отдельный контроль. |
| TD-185 | Перепроверить | DS01, TAB01 · Ptyxis из меню | Подтверждён специальный запуск Lay. Сопоставить со штатным открытием, проверить фокус первой вкладки и первую букву. |
| [TD-160](160-universal-ime-prefix-presentation.md) | Воспроизведён | VIS01, FOCUS01 · обычный префикс, контрастное окончание в строке | [Кадры TD-172](../docs/development/td121-core-experiments.md#2026-12-18--td-172--plasma-ds08) подтвердили подчёркнутый префикс Chrome и мелкое окончание в обоих браузерах на Plasma X11. Проверить также выделение в WezTerm, контраст GTK 4 и Qt 6. Сохранить кадры обоих слов и после ухода фокуса. |

## Автокоррекция и раскладка

| Номер | Статус | Класс и ожидание | Наблюдение и следующий шаг |
|---|---|---|---|
| TD-186 | Перепроверить | SPC03 · `должн ыбыть → должны быть`, `н еработает → не работает` | 13 декабря первый пример остался исходным 8 раз в Chrome и 1 в Firefox. Второй пример из жалобы. Проверить точную пару в начале и середине строки, соседний текст и отмену. |
| TD-187 | Перепроверить | [Один пропуск](../docs/development/td123-internal-omission-2026-11-20.md) · «в меню открой настроки» → «настройки» | В [1.0.144](../docs/release-1.0.144.md) не исправлялось. Различить отсутствие решения к Space и отказ после расчёта. |
| TD-188 | Перепроверить | Несколько пропусков · «сигнал надо услть» → «усилить» | Вместе с TD-187 оставалось 16/18 в 1.0.144. Одиночное «услть» неоднозначно. Сверить ложные изменения на той же выборке, отдельно от 18 примеров. |
| TD-189 | Заявлен | SPC01, смешанный контекст · `в mcp drk.xb этот режим → в mcp включи этот режим` | По жалобе слово не перевернулось. Сохранить `mcp`, проверить точку как клавишу «ю» и как конец предложения. Точного подтверждения нет. |
| TD-190 | Перепроверить | [L3, конкурирующие варианты](evidence/2026-12-10-l1-l4-autocorrection-audit.md) · «улучшть» | Сопоставить «улучшить» и «улучшать» по предшествующим словам. В неоднозначном примере не назначать единственный верный ответ без основания. |
| TD-191 | Перепроверить | Правильные словоформы и ручной возврат · «криптой», «привезу», «Хунлу» | Исторически «криптой» менялось на «криптон», позднее «плачу криптой» в выборке сохранено. Проверить первое и второе слово, единичный возврат и три отказа в отдельном профиле. |
| [TD-162](162-glued-pronoun-space.md) | Отложен | Склейка · `тыего → ты его` | Предыдущий вариант портил соседние случаи. Возвращаться с проверкой сохранения цельных слов и отрицательных примеров из карточки. |

## Обращения с прежними исправлениями

| Номер | Статус | Класс и ожидание | Наблюдение и следующий шаг |
|---|---|---|---|
| TD-192 | Перепроверить | [№84](https://github.com/radislabus-star/lay-public/issues/84) · Space, `'nj → это`, `;ty → жен` | Изменение в `9ae12773`, проверки декодера проходили. Сверить оба примера в поле и обычную пунктуацию. |
| TD-193 | Перепроверить | [№85](https://github.com/radislabus-star/lay-public/issues/85) · Plasma 6 Wayland, определение активного окна KWin | Изменение в `f222cfd4`, проверка D-Bus проходила. Сверить жест и целевое окно в заявленной среде. |

## Отложенные сценарии и пожелания

Порядок сохраняется при смене релиза. Сначала разбираем дефекты. Запись в
этом разделе не включает новую функцию и не расширяет разрешённые маршруты.

| Номер | Статус | Класс и ожидание | Наблюдение и условие возврата |
|---|---|---|---|
| TD-194 | Отложен | [Окончание после дефиса](../tests/manual/window_checklist.md#отложено) · `wechat-e → wechat-у`, `telegram-jv → telegram-ом` по Double Shift | По договорённости рассмотреть отдельно. Сохранить основу и дефис. Кириллическое `wechat-е` при Space оставить как есть. Сверить HYP01–03, `Wi-Fi`, `--help` и URL. |
| TD-195 | Отложен | TKNAME-01, DS02, FOCUS01 · Kitty, переименование вкладки | По жалобе исходное слово остаётся рядом с заменой. При возврате к этой задаче сверить реальную команду открытия и единственное слово в редакторе заголовка. |
| TD-196 | Отложен | VIS01 · в ответ на `[y/N]`, `[Y/n]`, `[да/нет]` не дополнять ответ | В терминале на `y` возникало `youtube`. Вернуться при наличии надёжного наблюдения самого вопроса. В обычной строке подсказки сохранить. |
| TD-197 | Отложен | [№73](https://github.com/radislabus-star/lay-public/issues/73) · COSMIC | После багов уточнить состав поддержки и проверить в самой среде. |
| TD-198 | Отложен | [№74](https://github.com/radislabus-star/lay-public/issues/74) · Flatpak | После багов оценить упаковку и доступ к сеансу. |
| TD-199 | Отложен | [№86](https://github.com/radislabus-star/lay-public/issues/86) · DS14, несколько слов по серии Shift | Перед №81 обсудить конфликт четырёх нажатий с двумя обычными жестами. Только отдельный режим. |
| TD-200 | Отложен | [№81](https://github.com/radislabus-star/lay-public/issues/81) · DS11, SAFE01, выделение двойным щелчком | В последнюю очередь. В `ghbdtn MID ghbdtn END` менять только второе `ghbdtn` на `привет` в редактируемой строке. Защитить выделение обычного вывода терминала. |

## Инструменты разработки

| Номер | Статус | Что требуется | Наблюдение и следующий шаг |
|---|---|---|---|
| TD-201 | Закрыт | Выбирать затронутые проверки по зависимостям при разработке и выпуске | [Mini, 18 декабря](../docs/development/lay2-handoff.md#2026-12-18--td-201-and-td-202) · Cargo подтвердил обе зависимости KDE. Выполнено 156 тестов для журнала, 168 для одной программы и 1 726 для общего наблюдателя KDE. При правке библиотеки план потребовал все 3 717. |
| TD-202 | Закрыт | Повторно использовать подтверждённые результаты между запусками | [Проверка](../docs/development/lay2-handoff.md#2026-12-18--td-201-and-td-202) · из 3 717 при повторе выполнено 156, использовано 3 561 прежних результатов. Проверены отказы, прерывание, смена окружения и принудительный запуск. Только внутренний инструмент. |
| TD-203 | Воспроизведён | Запуск отладочной сборки IME в GNOME Wayland и Plasma X11 на Mini | 19 декабря также оба запуска a331a9aa в Plasma XRDP. Лимит подготовки L2 сработал до ввода.  18 декабря до жеста на 4eb0937b и с TD-171 не завершился прогрев L2 за 5 с, IBus оставил xkb:us::eng. Проверить время и готовность L2 в профилях dev и release. [Наблюдения](../docs/development/td121-core-experiments.md#2026-12-18--td-171--gnome-preflight) |
| TD-204 | Воспроизведён | Mini · dev-check.py check, запуск семи проверок KWin IPC в приватной D-Bus | Диагностика 18 декабря. После 4eb0937b 14 отказов в двух целях, AppArmor вернул Read-only file system при создании тестовой службы. Такой же симптом был до TD-171. Сопоставить тестовую шину разработки и выпуска, не меняя защиту основной сессии. [Журнал](../docs/development/td121-core-experiments.md#2026-12-18--td-171--gnome-preflight) |

### Экономия токенов и повторной работы · 19 декабря 2026

[Команды](../DEVELOPMENT.md#compact-first-look) · [Измерения 19 декабря](../docs/development/td121-core-experiments.md#2026-12-19--td-205211--maintenance-measurements). Сначала использовать имеющиеся команды и записи.
Новый инструмент нужен только там, где выявлен пробел. Область работ ограничена
процессом разработки, тестовым стендом и ревью. Поведение Lay и обязательное
покрытие проверок сохраняются.

| Номер | Статус | Потеря и действие | Как проверить результат |
|---|---|---|---|
| TD-205 | Закрыт | **Шум в ревью.** В первом просмотре показывать авторские изменения и отдельную сводку по известным генерируемым файлам. Сохранять полный список путей и доступ к полному diff. | На bc9233e9 видны все 15 путей, 507 строк подробно и 15 916 сводно. Проверены незнакомый путь, табуляция и новый файл. |
| TD-206 | Закрыт | **Разбор сырых логов.** Использовать `--compact` и `lay-diagnose.py report`. Для неподдержанных записей XRDP добавить разбор в существующий отчёт. Показывать первый неверный шаг, ожидание, факт, повторы и ссылку на исходные данные. | XRDP mv173f и mv173c показывают подозрительное ожидание движка с первого жеста. Исторический FAIL сохранён. Пропуски данных дают UNKNOWN. Сбой тестовой D-Bus распознан отдельно. |
| TD-207 | Закрыт | **Повторный разбор кода.** В записи TD фиксировать проверенную цепочку «файл → функция → зависимость → проверка», версию и отвергнутые гипотезы. Перед повторным разбором сверять изменения в цепочке. | Для TD-171 и TD-172 найдены цепочки и исходные проверки. Изменённый общий вход виден даже за пределами краткой выдержки. |
| TD-208 | Закрыт | **Восстановление после сжатия контекста.** В начале действующего handoff оставлять короткую запись с TD, веткой, базой, незавершёнными изменениями, последним результатом, ссылкой на доказательство и следующим действием. | Снимок выявляет смену ветки, коммит, изменение содержимого и прав уже изменённого файла. Подробный режим показывает все пути. |
| TD-209 | Закрыт | **Чтение длинных журналов.** Из реестра вести к точному разделу исследования по TD. Сначала читать вывод и границы проверки, подробности открывать по ссылке. Историю и обязательные чтения сохранить. | Поиск TD-171 и TD-172 вернул 2 451 и 2 529 байт с точными разделами и ссылками. История сохранена. |
| TD-210 | Закрыт | **Повторные полные проверки.** Дополнить TD-201/202. В TD-171 и TD-172 выполнено по 3 720 проверок, повторно использовано 0. Для `no_matching_evidence` различать отсутствие сохранённого результата, несовместимость входов и повреждение данных. | Два разных корня дали разные ключи. В одном каталоге Mini после полного прогона дважды 156 новых и 3 564 повторно использованных результата. Отдельно проверены причины полного сброса. |
| TD-211 | Закрыт | **Повторная подготовка окон.** Сделать сценарий TD-172 воспроизводимым из репозитория через штатный драйвер. Проверять готовность стенда, активное окно и поле перед вводом. Учесть TD-203 и TD-204. | Два чистых сеанса на браузер. Обычное поле Plasma X11, Firefox 4/4 и Chrome 4/4, 64 жеста и 36 буквенных проб. Остальные поля вне этого измерения. |
| TD-212 | В очереди · P2 | **Общий реестр инвалидирует сохранённые результаты всех модулей.** В TD-173 к IME добавлен один тест. Даже при совпадении остальных входов полный манифест входит в каждый ключ в `scripts/test_lanes/reuse.py` → `target_keys`. Изменялись также общие файлы. Отдельно измерить вклад каждого входа. | На одном стенде менять по одному фактору. Проверить добавление, перенос и удаление теста, смену изоляции и общей политики. Сохранить проверку полного реестра, отсутствие повторного использования интеграционных тестов и отказ при неизвестных зависимостях. Замер TD-173 в `~/.cache/lay/development/td173-20261219/changed.log`. |
| TD-213 | Воспроизведён | Поиск старых номеров через lay-work.py | Номера-ссылки TD-160, TD-161 и TD-162 дают unknown task. Сверить все строки действующего реестра, исключить архив. |

Для сравнения брать один и тот же сценарий до и после изменения. В его записи
указывать объём вывода, переданного в контекст, число повторных чтений и
запусков. Фактические токены указывать при наличии счётчика. Строки и байты
измеряют объём данных. Пропущенная ошибка или потеря доказательства исключает
зачёт экономии.

## Подтверждённые результаты для сравнения

* [Короткие слова](../docs/architecture/short-function-layout-2026-10-27.md)
  в 1.0.173, SPC02 — 96/96. Сохранять `yt → не`, `wechat yt → wechat не`,
  `chrome yt → chrome не`, а также неизменные `open yt`, `find yt` и `chrome fps`.
* В P57 пройдено 300/300 основных проверок Plasma X11 с клавиатурой XRDP,
  включая 115 прежних отказов. В 1.0.173 отдельно прошли 36/36 проверок
  пяти терминалов с Bash, 14/14 в KWrite и Kate и 20/20 возвратов после
  фрагментного переворота в браузерах. Состав выборок различается.
* [1.0.172](https://github.com/radislabus-star/lay-public/releases/tag/v1.0.172)
  исправил перенос недописанного слова в другое поле Firefox. Сохранять
  FOCUS01 с возвратом A → B → A при изменениях в этом пути.

## Архив

Ниже сохранён прежний журнал. Даты, номера версий, указания о текущей сборке
и путях относятся к моменту записи. При работе с прежней карточкой перенести
её актуальное состояние в реестр выше с исходным номером и ссылкой.

<details>
<summary>Показать журнал от 17 октября 2026 года и более ранние этапы</summary>

# Lay — очередь технического долга, 2026-10-17

**1.0.89 установлена**: CLI, daemon, IME и панель; загруженные SHA проверены.
[TD-154](154-acknowledge-consecutive-owned-space-boundaries.md) и
[TD-155](155-replay-exact-acknowledged-space-series.md): source/native/install/publication DONE, релиз
[1.0.89](https://github.com/radislabus-star/lay-public/releases/tag/v1.0.89). Исходники3211/3211 без исключений, plan/code9/10,
три контролируемых регрессии, первые main CI/Security SUCCESS.
Полная новая матрица:349PASS/50FAIL/33BLOCKED/432,0NOT_TESTED и0потерянных
прежних defaultPASS. Дополнительные normal80:64PASS/12FAIL/4BLOCKED_PRECONDITION,
раньше58/18/4;9новых PASS,3потерянных PASS в серии Firefox, причина последних
покаUNKNOWN. Optional private/fullscreen NOT_TESTED. Ограничения TD121 сохраняются.
[Изменения и точные границы](../docs/release-1.0.89.md).

Пропущенная константа версии панели исправлена отдельно:992файла точно совпадают,
один буквальный номер88→89, все3ядровых бинарника неизменны. Первая установка
откатилась на88 и сохранена; исправленная установка подтверждена, package review9/10.
Глобальный IBus/L1.1/L3, модели, настройки, источники, режим и23защищённых файла
сохранены. Исходный текущий источник/состояние — в верхнем CONTINUE.md.
#47 остаётся OPEN_NEEDS_REPORTER_RETEST на Orange Pi; уже закрытые тикеты
и исторические результаты сохраняются в [реестре](../docs/development/public-issues-2026-10-16.md).

Исторические этапы, их отрицательные результаты и точные границы:

Предыдущие release prerequisites:

1. [TD-151 — сохранение готовой Space-коррекции при matched Reset](151-preserve-prepared-space-frame-on-matched-reset.md): causal RED; минимальный приоритет pending frame, final focused13/13 + controlled1/1, code review9/10. Full3211/3211, final canon PASS, final code review9/10; новый native432:349/50/33, ноль потерянных PASS.
2. [TD-152 — readiness теста перекрывающихся отпусканий](152-control-overlapping-release-test-readiness.md): исходный CI cause UNKNOWN, повторный baseline PASS; доказана потеря raw assertion в отчёте, reporting RED16/17 → green17/17, без изменения runtime/fixture/deadline. Final code review9/10; новый CI показал assertion; исправление fixture принадлежит TD153.

[TD-150](150-retain-completed-native-replay-across-reset.md): source3210/3210,
review9/10, b411 build готов; прежний fullscreen/space8 repeat теперь5/5,
standard Firefox60/60. Новый TD151/e34 whole432:349/50/33 без потери PASS; установка88 ждёт TD153/CI.
Все отрицательные полные прогоны сохранены; runtime пользователя1.0.87.

Завершена и опубликована: [TD-148 — подтверждённые формы глаголов, GitHub #59](148-recognize-backed-ti-present-forms.md).
DONE_SOURCE3191/3191 после ремонта ревью,12/12 focused, review7→9/10.
Отдельные5/5 с Hunspell пользователя относятся к варианту до финального ремонта.
Исходный BLOCKED_CONTRACT сохранён; отдельная финализация сверяет368 logs и957 hashes,
исправляет только привязку нулевого реестра исключений. Новая версия ещё не установлена.

Завершена по исходникам: [TD-147 — Backspace undo и двойной пробел, GitHub #46](147-explicit-undo-and-double-space.md).
DONE_SOURCE3209/3209, focused34/34, controlled2/2, review7→9/10. Две opt-in функции в существующих owners;
обычный Double Shift и маршруты доставки сохраняются. Общий native gate/install1.0.88 впереди.

Завершён по исходникам release prerequisite: [TD-149 — rustls0.23.46](149-update-rustls-security-patch.md).
Текущий Security CI выявил четыре advisory для0.23.45; только точечный patch, без ignore.

Завершена: [TD-146 — uaccess вместо input-группы, GitHub #48](146-session-scoped-input-access.md).
DONE_SOURCE:11/11 access +8/8 public-build и public shell PASS; review7→9/10.
Два controlled RED обнаруживают нарушенные права/проигнорированный отказ.
Canonical refresh и отдельный syntax gate PASS; реальные seat ACL NOT_TESTED.
Runtime1.0.87 сохраняется. Старые подтверждённые install-тикеты #43/#44 закрыты.

Текущий разбор: [TD-145 — GitHub #47 на версии1.0.87](145-verify-issue47-current-version.md).
Исходные механизмы подтверждены текущим кодом и12/12 core-диагностик;
review9/10. Остаточный отказ после login: NEEDS_REPORTER_RETEST; тикет открыт.
Новая правка runtime, версия или установка не требуются; установлен1.0.87.

Последняя исправленная задача: [TD-144 — поздний доступ к устройствам, GitHub #49](144-recover-late-device-access.md),
P1, DONE_SOURCE341/341, review9/10; INSTALLED_1.0.87 по отдельной команде пользователя.
CLI/daemon/IME и панель87 загружены, SHA совпадают; uinput и устройства ввода
открыты. Native NOT TESTED, latency NOT MEASURED.
`/home/ubu/.cache/lay/development/td144-install87-20261016/INSTALL.json`.
Новый GitHub Release не создавался; предыдущий 1.0.86 и его доказательства сохраняются.

Предыдущая задача: [TD-143 — ручной возврат в нативном терминале](143-native-terminal-restoration-learning.md),
P1, DONE_SOURCE868/868; INSTALLED_1.0.86; native NOT TESTED; источник cfcbca14 + frozen TD-143 diff,
source version1.0.86. Native intent сохраняется через настоящий owner/reducer;
три отдельных UserCorrection эпизода записаны в изолированную память. Review8/10.
Установлены CLI/daemon/IME86 и панель86; точные SHA/статус:
`/home/ubu/.cache/lay/development/td143-release86-20261015/INSTALL.json`.
[TD-142](142-learn-explicit-autocorrection-restorations.md) сохраняет свой
DONE_SOURCE2966/2966 и установку85. Последняя полная READV матрица349/51/32/432
относится к предшествующему поведению, не к TD-143.
[Замеры и доказательства1.0.84](../docs/development/double-shift-latency-2026-10-15.md).
TD-141 завершён; TD-121 сохраняет свои открытые native отказы.
Следующий раздел принятой версии — исторический снимок на10октября.

Это единственный текущий индекс задач. Исторические статусы внутри карточек
относятся к названным в них версиям и не переопределяют эту очередь.
[Аудит и варианты решений](AUDIT_2026-10-09.md) ·
[План: независимое ревью, ACCEPT 9/10](evidence/2026-10-09-debt-plan-review-pass2.md) ·
[Правила](../AGENTS.md) · [Архитектура](../ARCHITECTURE.md) ·
[Remote development](../DEVELOPMENT.md).

## Текущий источник и принятая версия

Authoritative checkout: `/home/ubu/projects/lay-space-boundary-shift-20261007`.
Branch: `codex/space-boundary-shift-20261007`.
Принятый исходный checkpoint:
`e7a25705bb6196776c35c0e3cb7c3b5a17d55169`, 1.0.81; опубликован в
`origin/codex/space-boundary-shift-20261007` и `public/main`.
Новые task commits добавляются поверх него; старый dirty `/home/ubu/projects/lay`
не является источником принятого runtime.

Последний принятый пользователем IME 1.0.81 SHA-256:
`2bd88bfcbc53e9916d56b3560ca8d7cf7cde17c8fdeb4e391d8f2c42f7310559`.
Приёмка пользователем закрывает конкретное исправление
`должн ыбыть → должны быть`, включая первую пару после Enter. Installed hash
повторно прочитан при TD-129; receipt относится к этой точной версии.

Текущий экспериментальный IME: **1.0.82**, installed и loaded SHA-256
`5fe100db732bcc945d9c7d584a2c22bd06eb93c19bee09cc39788c85470dee7a`.
10 октября пользователь отдельно разрешил установку и один four-stream batch:
GTK3 Entry/Qt rich **4/4 PASS**, первый Space/committed text/preedit/caret.
[Точный результат](evidence/2026-10-10-td133-ime82-installed-four-stream-result.json).
Production source опубликован в `fc38abd4`; full source3048/3048 и11/11performance
PASS. Extension остаётся1.0.81; другие runtime роли/global IBus/RU/config
сохранены. Это экспериментальная установка, полная приёмка82 ещё не закрыта.

Текущая браузерная проверка: общий [стенд Firefox/Chrome](../tests/manual/browser_ime_standard.md)
с10полями, пятью быстрыми Double Shift и замерами скорости принят как стандарт.
Firefox82 native-диагностика:60ячеек,2PASS/54FAIL/4BLOCKED;39отказов серии и15
отказов начального ввода. TD-121 остаётся OPEN_CURRENT_SCOPE.
[Native evidence](evidence/td121-firefox-five-shift-native-2026-10-10.json) и
[source evidence](evidence/browser-ten-field-standard-2026-10-10.json) имеют
разные границы; Chrome native input и изменённый стенд ещё NOT_TESTED.

По требованию пользователя «одного привет недостаточно» текущая source-задача
[TD-140](140-browser-functional-regression-cases.md), P1, DONE_FOCUSED_SOURCE:
15 общих сценариев, включая Space/отмену/Tab/редактирование/фокус и отдельные
замеры действий. Controlled RED доказан; plan review 9/10; source 49 Node +
4 fixture + 2 compat + 15 canon PASS. Implementation review 7/10 → 9/10,
две проверки; exact source/graph receipts в карточке. Source-проверка стенда
не закрывает открытые native отказы TD-121.

| Доказательство принятой версии | Измеренный результат | Граница |
| --- | --- | --- |
| Source release gate | 3044/3044, 3008 correctness + 36 package | Исходники, не все окна |
| Целевой Kitty | 7/7 и отдельно 3/3 | Точные сохранённые сценарии |
| Native fixed matrix | 62 PASS / 2 FAIL / 0 BLOCKED из64 | GTK3 Entry и Qt rich rapid six-letter LEFT controls остаются FAIL; причина UNKNOWN |
| Browser input | 10/10 | Исходные input cases |
| Browser dependent cases | Отдельно20/20 после exact owned cleanup | Исходный24/30 FAIL сохранён, не заменён исправленной выборкой |
| Universal client acceptance | NOT_MET | Новая версия не получает старую приёмку автоматически |

Exact receipts и последствия:
[Space boundary owning document](../docs/architecture/space-boundary-shift-2026-10-07.md),
[аудит: пути и счётчики](AUDIT_2026-10-09.md#принятая-точка-и-границы-ревью).
Полные private receipts лежат в
`/home/ubu/.cache/lay/development/kitty-boundary-refusal-20261009/`.
`CURRENT_RESULT.json` — immutable pre-publication receipt: его старое
`release_pushed=false` описывает момент записи, не сегодняшний Git checkpoint.
Рабочие журналы, профили и credentials не коммитятся.

## Этап1 — минимальная разрешённая программа

| Порядок | Задача | Приоритет / статус | Приёмка |
| --- | --- | --- | --- |
| 1 | [TD-129 — current index](129-current-debt-and-acceptance-index.md) | P0 / DONE_METADATA_SCOPE, review9/10 | Один индекс, карта всех прежних scopes; metadata review, без новых functional tests |
| 2 | [TD-131 — один Unicode tail limit](131-one-unicode-tail-limit.md) | P1 / DONE_SOURCE_ONLY, review9/10 | Characterization обоих existing producers; fixed160 helper, remote affected contracts, graph/canon, independent review |

До protected production change TD-131 нужен новый explicit decision и owning
entry, перечисленные в карточке. Граф обновляется canonical remote wrapper.
После каждого завершённого task: scoped DONE → commit → push обоим названным
remotes → exact ref verification → чистый worktree → следующий task.
TD-129 завершён и опубликован: `2401a4e4dca5f99cc87c42415ab52c108c26bd74`.
Этап1 завершён: TD-129 и TD-131; разрешённое продолжение описано в этапе2.
TD-131 final source packet: [evidence](evidence/2026-10-09-td131-final-source.json);
publication receipt: `/home/ubu/.cache/lay/development/td129-publication-20261009.json`.

## Этап2 — разрешённая работа, 2026-10-09

Таблица отсортирована по продуктовой важности; prerequisites определяют порядок
исполнения. Пользователь разрешил продолжение («делай»). Работа начинается с
причинного TD-133; карточка/разрешение не означают доказанный runtime fix или DONE.
Первый разрешённый local diagnostic batch выполнен: два visible controls
PASS, исходный сбой не повторился; [измеренная сводка](evidence/2026-10-09-td133-local-diagnostic.json).
Второй отдельно разрешённый batch восстановил исходный same-RU activation
setup: два committed-text/preedit/caret controls PASS, но GTK assertion layout
содержит лишнее `ыбыть`; поздний сохранённый layout совпал. Qt render_text
недоступен. [Раздельные наблюдения](evidence/2026-10-09-td133-original-activation-result.json)
не дают rendered/pixel acceptance или причины original FAIL.
Третий отдельно разрешённый four-stream batch также выполнен на старых2bd:
4/4committed-text/preedit/caret PASS; original failure not reproduced. Все три
прежних local grants исчерпаны. Новый отдельный install+four-stream grant
выполнен один раз на82/5fe100db:4/4PASS,0FAIL,0BLOCKED; он также исчерпан.
Остальные builds/tests/graph refresh remote-only. Original native62/64 и два
FAIL сохраняются. Source review9/10 и full3048+11performance PASS завершены;
новые четыре positive controls не закрывают original64/native acceptance.

| Приоритет | Задача / статус | Первый результат и зависимости |
| --- | --- | --- |
| P0 | [TD-138 — IME latency proof authority](138-bind-ime-latency-proof-to-runtime-authority.md), DONE_SOURCE_SCOPE | Existing repeated-run geometry before lexical lookup; isolated RED then IME/reference6/6 GREEN; full3048+11performance PASS, final review9/10,2passes. All old FAILs retained; startup/native/RSS NOT_TESTED |
| P0 | [TD-133 — rapid Space ordering](133-causal-rapid-space-ordering.md), REPLAN_REQUIRED_NATIVE_ACCEPTANCE | Scoped CommitText Space + Reset release receipt; implementation review9/10,2passes; complete source3048+11performance/lint/release PASS. Experimental82/5fe100db installed, new-byte GTK3/Qt rich4/4PASS. Original62/64 retained; all local grants consumed. Changed-byte native64 requires safe actual four-path isolation and fresh authorization |
| P1 | [TD-130 — case-bound feedback](130-offline-inverse-feedback-case-binding.md), DONE_CONNECTED_PRIVATE_PROOF | 14 new semantic tests, controlled RED,2 real private IBus cases PASS; review9/10,2passes; shared cleanup/recovery остаётся137 |
| P1 | [TD-137 — isolation / unsafe cleanup retirement](137-owned-feedback-partial-cleanup-recovery.md), DONE_RETIRED_UNSAFE_SHARED_CLEANUP, review9/10 | Пользователь выбрал isolation/retirement; guarded private entrypoint,12 historical identities, unchanged TD-130 proof reused; live recovery/native inverse не заявляются |
| P1 | [TD-128 — Chrome после Tab](128-chrome-focus-transfer-autocorrect.md), OPEN | Точный исходный переход поля на нынешних bytes; ownership/Reset contracts сохранить |
| P1 | [TD-127 — Kitty Tab/Space](127-kitty-space-correction-diverges-from-tab.md), OPEN | Один frozen frame и first divergence, без literal-word exception |
| P1 | [TD-121 — whole-word handoff](121-preserve-word-across-ime-layout-handoff.md), OPEN_CURRENT_SCOPE | Original Firefox scope остаётся открытым. Новый отдельный [экран10полей](../tests/manual/firefox_double_shift.html): оба направления/следующая буква, отдельные режимы слова и окна; fixture source verification не заменяет native acceptance |
| P1 | [TD-140 — browser functional cases](140-browser-functional-regression-cases.md), DONE_FOCUSED_SOURCE | 15 общих планов, controlled RED и source 49/49 Node PASS; review 9/10 в двух проверках; mandatory graph receipt в карточке; native остаётся TD-121 |
| P1 | [TD-123 — Wave quality](123-improve-wave-restoration-quality-for-1.0.67.md), OPEN_EXTERNAL_OWNER | Единственный current roadmap в syntax-agreement checkout; stage/protocol оттуда, не второй fit здесь |
| P2 | [TD-122 — LegacyV1](122-bind-legacy-replay-suppression-request.md), DECISION_REQUIRED | Current reachability, synthetic stream completion, backward policy до протокола или retirement |
| P2 | [TD-136 — functional gaps](136-functional-test-gaps-and-test-file-boundaries.md), DONE_BOUNDED_MAP_AND_SOURCE_CHARACTERIZATION, review8/10 | 12-family map; one joined caps41 callback test;3045 successful bodies + separate metadata admission, original command FAIL preserved; native128/133 remain open |
| P2 | [TD-134 — component boundaries](134-god-component-boundaries-without-new-owners.md), DEFERRED | После136: concrete ownership/coupling benefit; новый leaf сохраняет guard protection |
| P2 | [TD-132 — retired-preedit predicates](132-isolate-inert-retired-preedit-predicates.md), DEFERRED | Уже есть pure block и semantic negatives; extraction только при измеримой maintenance пользе, не prerequisite134 |
| P3 | [TD-135 — research/runtime boundary](135-research-runtime-build-boundary.md), DEFERRED | Reachability/build baseline; public exports не доказательство RSS/bloat |

## Все прежние карточки: сохранённый scope и current map

| Task | Исторический verdict | Что известно для2bd / следующий шаг |
| --- | --- | --- |
| [113](113-restore-hybrid-nanda-autocorrect.md) | DONE, hybrid source contract | Сохранить single lattice/authority и proof gates; не новая heldout quality приёмка |
| [120](120-scope-autocorrect-suppression-to-word-lifetime.md) | DONE, bounded ordinary/atomic suppression | LegacyV1 debt отдельно122; общий transport/release PASS не приписывается |
| [124](124-reproducible-maintenance-loop.md) | DONE, remote tooling | Использовать existing dev-check; focused PASS не client acceptance |
| [125](125-preserve-autocorrection-left-boundary.md) | DONE в recorded installed/full/four-client scope | Сохранить stale KnownStart revocation; старый installed receipt не current2bd universal PASS |
| [126](126-common-window-interaction-module.md) | DONE_SOURCE_ONLY | Existing observation/authority/execution composition; это не отдельная current installation |
| [121](121-preserve-word-across-ime-layout-handoff.md) | Поздняя history до2026-09-26; не R5 latest | Original first-word/mixed-prefix/completion/closing-Space Firefox scope на2bd UNKNOWN. Last Kitty a8b receipt: `kitty-focus-proof-20260925/kitty-tab-cycle-aligned/receipt.json`, visible `просто `, two Double Shift; changed gate2904/2904 отдельно. Current2bd native fixed matrix имеет successful eight-Double-Shift cells, но не закрывает original Firefox denominator. Сначала map exact original cases/first loss, затем обсуждение нового proof |
| [127](127-kitty-space-correction-diverges-from-tab.md) | USER_REPORTED / NOT_REPRODUCED | `которую` visible/Tab против `котором` onSpace; frozen receipt отсутствует, first layer и current2bd UNKNOWN. Нужен один identity-bound frame обоих путей |
| [128](128-chrome-focus-transfer-autocorrect.md) | Physically reproduced наdaaa… | `пу` в первом textarea → Tab → `публекует ` во втором без reactivation; original receipt `browser-autocorrect-20260922/physical-chrome-final-accepted-combined/receipt.json`, SHA6f469b2a…60fa. Current2bd exact scenario UNKNOWN; fresh-field/pair proof не эквивалентен. Исследовать FocusOut/FocusIn/first-printable/Space, сохранить11 rejected-contract negatives |
| [139](139-account-for-owned-preedit-in-private-client.md) | DEFERRED_STAGE2_DISCUSSION / P1 | General V3 Client advertises preedit but ignores it; unchanged lifecycle0/3 FAIL on81 and82. Strict consumer/proof revision proposed, no runtime changes selected |
| [122](122-bind-legacy-replay-suppression-request.md) | DECISION_REQUIRED | Source no-arg LegacyV1 dispatch/handler присутствуют; live current reachability и stream-completion authority UNKNOWN. Last owning inventory: [admission analysis](evidence/td120-suppression-admission-analysis.md); protocol не изобретать до trace/backward policy |
| [123](123-improve-wave-restoration-quality-for-1.0.67.md) | ACTIVE_QUALITY / general quality OPEN | Historical poor-input aec4… installation и267/267 fixed89 outputs не general quality promotion. Current2bd heldout/per-class quality UNKNOWN. [Owning history](../docs/poor-input-authority-2026-09-11.md); current owner — `/home/ubu/projects/lay-syntax-agreement-20260929/docs/architecture/ru-agreement-roadmap-2026-09-30.md`. Читать его stage, baseline и R1/R2 gates перед любым fit |

Относительные private receipt имена выше разрешаются через исходную карточку,
где сохраняются original full path/hash. Это исторические наблюдения, не новые
проверки. Все10 прежних numbered cards113,120–128 учтены; прежние scopedDONE
не переоткрываются косметическим изменением индекса.

## Правила исполнения и откат

1. Зафиксировать actual source/task baseline, affected invariant, existing owner,
   первый провал и untested scope. Начать с RED либо честного GREEN characterization.
2. Использовать existing reducer/DecisionCore/verifier/AuthorizedEdit/output.
   Не вводить literal exceptions, второго owner, timer/queue/cache/fallback.
3. Все builds/tests/architecture refresh — remote-only под existing resource и
   Cargo guards; `python3 scripts/dev-check.py check --compact`, explicit target
   лишь inner loop. Full release нужен перед будущей installation/release.
4. После реализации — новый reviewer `fork_turns=none`, score1–10, максимум
   initial + один grouped repair/final pass. Открытый correctness finding
   сохраняет OPEN/REPLAN_REQUIRED; score не заменяет objective proof.
5. Для source-only задач runtime authority NOT_CHANGED и physical NOT_TESTED.
   Delivery routes, models, learning weights и принятый2bd runtime сохраняются.
6. Откат отдельной задачи — её Git revert; не установка старого C20, не откат
   пользовательского feedback. Raw receipts сохраняются неизменными.

[Обе точки продолжения](CONTINUE.md) · [Root checkpoint](../CONTINUE.md).
Старый индекс R5/C20 сохранён в
[immutable e7a history](https://github.com/radislabus-star/lay-public/blob/e7a25705bb6196776c35c0e3cb7c3b5a17d55169/tech_debt/README.md).

TD-149: финальные3209/3209, MSRV1.88 обе конфигурации и audit4→0 PASS, review9/10.
Общая новая сборка, native и установка1.0.88 выполняются отдельно.

</details>
