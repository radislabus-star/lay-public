# TD-123: Wave 1.0.67 — повысить качество восстановления в целом

Status: `ACTIVE_QUALITY`; poor-input mechanics installed after private full/native/fixed/diagnostic gates; physical acceptance pending; general restoration quality remains OPEN
Priority: `P1` — основная продуктовая цель следующего релиза
Target release: `1.0.67`
Admission: 2026-09-05, явное поручение пользователя:
«„Wave стала умнее вообще“ — вот это наша задача на .67 — запиши её себе!
после релиза66».

## Аудит L1–L4 и короткая выборка, 2026-12-10

[Девять групп отказов и измерения](evidence/2026-12-10-l1-l4-autocorrection-audit.md)
содержат живой срез Space, результаты L1.1 и контекстные контроли. Короткая
выборка охватывает все группы и показывает открытые отказы отдельно от
основной проверки сборки. Общее качество TD-123 остаётся открытой задачей.

## Poor-input mechanics repair installed, physical pending, 2026-09-11

Candidate `aec4f55310e7aded386d037176070e709523e3d4a66a231c7fdd951a24920c99` is installed with status `INSTALLED_VERIFIED_PHYSICAL_PENDING`. Installation receipt `/home/local-user/.cache/lay/development/poor-input-20260911-xoi17mif/final-mechanics-v1/installation-poor-input.json` has sha256 `706022c30e9f9bd3423db36340be6dcfe17ffdb41f1a4f87241ae88ae6af4551`; post-install runtime receipt `/home/local-user/.cache/lay/development/poor-input-20260911-xoi17mif/post-install-runtime.json` has sha256 `858931b908302163a85a92372ad3fb70b96df821870941383e2d412b87be55bb`. Physical keyboard acceptance is still `NOT_TESTED`; no general quality promotion is claimed.

The repair covers three mechanisms: L2 absolute phase competition preserves the actual margin for close repeated-letter repairs; generic L4 phase-bank availability is advisory unless exact transition evidence exists; Backspace raw retention and bounded pending-learning feedback now track the Lay target after within-word edits.

Evidence: composed source proof `2052/2052` PASS from GREEN4 lib1792 plus GREEN3 daemon260, with only a two-line cfgtest `PhaseInterferenceProbe.rank_after` field/initializer removal between proof parts and current production source identical; mandatory full attempt 2 on `run-JiMwYK` PASS with changed/full both `2756/2756`, zero known semantic failures, zero infrastructure failures; full identity elapsed `1069.518s`; `699` source hashes match; final IME SHA `aec4f55310e7aded386d037176070e709523e3d4a66a231c7fdd951a24920c99`. The first full attempt failed only on the unused test-only `rank_after` field and was not accepted; the second attempt is the valid proof, without lint-baseline expansion.

Diagnostic18 improved from `10/18` to `14/18`; dirty restored from `3/11` to `7/11`; clean controls stayed `7/7 = 100%`. Fixed89 is exact-output no-regression across all three profiles: `267/267` outputs/statuses unchanged, with zero new false applies. Native client matrix passed `17/17` as separate terminal/restoration/lifecycle/manual/first-word lanes. These first-word/manual results are native controls, not physical keyboard acceptance.

Known remaining scope: `nfr b` still resolves incorrectly, three endings cases remain not restored, and this does not prove universal grammar, `видешь`, `выровнить`, mixed-input, resource/RSS/performance, or general heldout quality. Full facts, per-class percentages, receipt paths, installed process identities, and source-contract notes are in [poor-input authority](../docs/poor-input-authority-2026-09-11.md).

## Historical: Shared L3 clean-source repair, 2026-09-11

Кандидат `e5720ec292620c0554696834d2fa4381775e1c5eed013c8c37cfbe24fff4ffbd`
исправляет ложную L3 recurrence authority для clean-word источника. Private
acceptance complete: full gates, source review, fixed89, paired diagnostic
`17/18 -> 18/18` and native accepted denominator `17` passed. Immediate
manual-toggle cold failures remain recorded separately for candidate and
installed baseline. Installation is `INSTALLED_VERIFIED_PHYSICAL_PENDING`;
physical keyboard acceptance is still PENDING. Final source-graph result is
recorded in
`/home/local-user/.cache/lay/development/clean-surface-20260911-2b8s_p8a/final-graph/fetch-receipt.json`;
inspect that receipt for the verdict. No general latency improvement or
general TD-123 quality PASS is claimed. Exact receipts, installed process
identities, per-class percentages, resources and scope limits are in
[clean-surface authority](../docs/clean-surface-authority-2026-09-11.md#fixed-diagnostic-and-native-acceptance).

## Historical: дополнение 1.0.70 по public issues 42–44

В этом предыдущем этапе был установлен daemon `133a1f79e57b` с исправленным
сохранением ведущих символов.
Модели и байты IME не изменены; это не продвижение общего качества Wave.
Свежие changed/full, исправления установщика и точные receipts:
[owning issue document](../docs/public-issues-42-44-release-1.0.70.md).
Установка `run-j4e7w_0n/installation-1.0.70.json` заменяет прежний receipt ниже.
Физическая приёмка и результаты Ubuntu на устройствах авторов не наблюдались.

## Предыдущее исправление границы слова 1.0.70, 2026-09-10

Установлена проверенная 1.0.70. После удаления наблюдённого пробела и
повторного набора сохраняется доказанное начало слова; старый token отзывается.
Причинный native контроль 3/4 → 4/4; 2723/2723 tests, три fixed89 профиля
без регрессий, final review 9/10 H0/M0/L0. Все десять бинарников и четыре
загруженных процесса проверены; общий IBus 4715 сохранён.
Установка: `~/.cache/lay/development/run-p4d_z81t/installation-1.0.70.json`. Физическая приёмка и публикация PENDING.
Составная ошибка «зуын» → «push» и общее качество остаются OPEN; это
исправление admission не улучшает измеренные показатели fixed89.
Все классы, ресурсы, границы доказательства и receipts:
[owning IME architecture](../docs/ime-daemon-route-map-2026-06-20.md#retained-boundary-final-validation-and-installation-2026-09-10).

## Узкое исправление первого слова 1.0.69, 2026-09-09

Установлена 1.0.69: показ наблюдённого суффикса и явное дополнение Tab
отделены от KnownStart. Полные тесты 2717/2717, fixed89 во всех трёх профилях
без регрессий и новых ложных исправлений; native13 и GUI first-word7/7 PASS.
Изменения прошли source review9/10 и installer/provenance review10/10, H0/M0.
Все десять бинарников и четыре загруженных процесса проверены; IBus4715,
модельные пакеты, config и input sources сохранены. Receipt:
`~/.cache/lay/development/run-btt4ilfz/installation-1.0.69.json`.
После intermittent-hint report пользователь сообщил «Push отлично» и разрешил
публикацию. Последнее приложение не уточнено; это не полный WeChat PASS.
Следующий отказ автопереворота «зуын» → «push» открыт. Эта правка не улучшает
измеренные общие показатели восстановления и не закрывает TD-123.
Все классы, ограниченные resource observations и точные квитанции — в конце
[owning IME architecture](../docs/ime-daemon-route-map-2026-06-20.md).

## Принятая поставка 1.0.68, 2026-09-09

1.0.68 установлена: устранено ожидание cursor metadata для уже принятого
контекста IME. 2711 tests/release, fixed89 три профиля без регрессий, native13,
legacy hints8/8 и correction40/40 PASS. Runtime review9/10; отдельные замечания
к rollback установщика исправлены и проверены на семи искусственных сбоях.
Глобальный IBus и конфигурация сохранены, SHA четырёх процессов и 10 файлов
проверены. Receipt: `~/.cache/lay/development/run-hvrxwcxk/installation-1.0.68.json`.
2026-09-09 07:19 UTC пользователь подтвердил «работает !» и разрешил push.
Релизный milestone DONE; ветка `origin/codex/cleanup-20260908`. Эта delivery-правка
не закрывает общую цель качества TD-123 и не меняет моделей. Счётчики остановлены.

## Исторический результат 1.0.67, 2026-09-09

1.0.67 установлена и проверена по десяти бинарникам, четырём загруженным
процессам и расширению; IME `13db8623`, глобальный IBus сохранён. Модельные
пакеты и live config не менялись. 2711 correctness/package и обязательные
lint/build gates PASS, fresh combined review 9/10, H0/M0/L0.
Native13 PASS; обе пользовательские ошибки при 80 ms исправлены по 8/8,
clean 24/24. Во всех трёх safety profiles fixed89 без регрессий;
Experimental: 19/47 → 20/47 dirty, 39/42 → 40/42 clean.
Полный L1 Gate C PASS с точным качеством всех 13 классов; L2 сохраняет
качество, но формально превышает p99: 5.276 ms > 5.000 ms. Отдельный
cold-prefix performance test также FAIL: 301.738 ms > 50 ms в debug.

Статус установки `INSTALLED_VERIFIED_PHYSICAL_PENDING`. Пользователь сообщил
старый сбой IME в нескольких приложениях и самопроизвольные точки. После
его уточнения ошибочный откат отменён: возвращены те же байты 1.0.67.
Причина исследуется в [IME architecture](../docs/ime-daemon-route-map-2026-06-20.md#cross-app-spontaneous-input-2026-09-09);
регрессия этого релиза не установлена, физическая приёмка открыта. Ни установка, ни этот
ограниченный прирост не закрывают общую цель «Wave стала умнее вообще».
DONE/commit/push не выполнены. Последние разделы owning architecture содержат
все denominators, per-class проценты, ошибки proof harness и exact receipts.

## История поручения 2026-09-08

Пользователь подтвердил Double Shift и сообщил отказ автокоррекции на
«проврка», «впрверка», уточнив: «Волна должна восстанавливать слова».
Это более позднее поручение открывает TD-123 сейчас; прежний порядок релизов
ниже сохранён как история. [Текущий журнал](evidence/td123-live-autocorrect-2026-09-08.md)
разделяет code/client transport fixes, модельные отказы и ещё не измеренный
общий прирост. Установлен candidate995b6093; baseline6dc95148 сохранён для отката.
Исправлены cold V90 publication и ложное повышение word prior в L4 transition
negative. Фиксированная native выборка:19/47 dirty correct без изменения,
clean38/42 ->39/42; supplied phrase0/2 ->1/2. Общий прирост качества модели
не доказан. Changed/full2684/2684 и13 private client cases PASS. Физическая проверка
обычного темпа PENDING; итоговое качество TD-123 остаётся OPEN.

## Подтверждённый маршрут после очистки

Работать в `codex/cleanup-20260908`; сохранение и очистка завершены commit
`ce064fa51a4d42c4b85e0e9e2c33710cebd5366c`. Пользователь2026-09-08 отдельно
подтвердил: приведённый ниже порядок работы не заменяет маршрут TD-123.
Не начинать общий аудит или закрытие всей исторической очереди вместо него.

1. До изменения поведения: воспроизведение, первый общий механизм отказа,
   минимум два жизнеспособных решения с оценками1–10 и рекомендацией,
   последствия и точная проверка. Не выбирать по одному удачному слову.
2. Минимальная достаточная правка; контроль предыдущего поведения и всего
   затронутого fixed proof. Сложные миграции выделять отдельно, не добавлять
   в ближайшую поставку как скрытую предпосылку.
3. После завершённого изменения — свежий саб-агент без контекста на review,
   оценка1–10, максимум1–2 прохода исправлений. Не подменять исправление
   найденного дефекта повышением оценки или ослаблением assertions.
4. DONE, commit/push — только после выполнения приёмки соответствующей
   задачи. Диагностический PASS не закрывает продуктовый TD-123.

Приоритет внутри TD-123:

| Порядок | Работа | Состояние и критерий завершения |
|---|---|---|
|1|Устранить опоздание к Space|Финальные native 80 ms: обе ошибки по 8/8, clean 24/24; срок не увеличен. Физический сценарий принят пользователем 2026-09-09.|
|2|Исправить отказ готового расчёта|Общие исправления capacity/authority/recurrence проверены; вся цепочка и остаточные механизмы записаны в owning architecture. Общая точность остаётся ограниченной.|
|3|Полный fixed proof|2711 code/package PASS, L1 все 13 классов без изменений, L2 все 26 групп без потери качества, fixed89 три профиля без регрессий. Два показателя производительности остаются FAIL.|
|4|Проверенная поставка|1.0.68: 10 проверенных бинарников установлены, пользователь подтвердил работу и разрешил push. Поставка DONE; общий quality остаётся OPEN.|

Шаг1 — факты: на exact private candidate995b с обычным объёмом диагностики
dirty0/2,0/2,1/2 при0/80/150ms, clean3/3 каждый. Новая диагностическая сборка
9f8e99e0 подтвердила причину: предыдущий prefix считается127.6ms; актуальное
задание ждёт46.8ms и считает73.6ms, всего120.4ms при межклавишном интервале
около81ms. При150ms очередь0.076ms, сам расчёт94.6ms. Composite при обоих
темпах успевает, но получает rank NoApply. Это две отдельные причины.

Замеры очереди завершены:449/449 focused IME tests, включая exact executed
identity нового trace test; fresh-context review9/10,H0/M0/L0. Исполнены все
15 native слов: dirty0/2,0/2,1/2 и clean3/3 каждый; cleanup завершён.
Diagnostic9f8e99e0 НЕ установлен; production995b сохранён.
Это не полная release приёмка. Exact receipts, timing boundaries, ограничения
и отклонённые попытки control — в owning architecture и текущем журнале.

Первоначальные варианты шага1: отменять расчёт устаревшего generation —8/10, полезно для
очереди, но не ускоряет сам актуальный расчёт94.6ms; убрать повторные точные
lexical/context вычисления —9/10, рекомендуемый первый путь, конкретная
операция затем измерена и реализована; дополнительные workers —4/10, сложнее и
дороже по CPU. Не усекать32 из готовых64: внутренние lane reserves зависят
от limit. Не считать перенос вычисления между stages его устранением.
Shared raw-lane batch и широкое распространение cancellation — отдельные
более сложные варианты до доказательства необходимости. Новый runtime-код
для cancellation/shared batch не выбран и не написан.

Текущий promotion verdict для37073948: REJECT. Fixed89 dirty19/47 без
изменений; clean39/42→36/42. Две новые короткие RU→US ошибки возникли при
получении полного Nanda поля вместо прежнего L1.1 query failure; третья —
каскад оставшейся US-раскладки. Общий механизм: deterministic уже требует
дополнительной опоры для английских целей длиной до3, а ProductiveLayout
сохраняет Eligible по одной проекции и широкому словарному known_en.
Следующая частнаяfa15601f согласовала эти пути, сохранив grounded Winners и
контекстное разрешение. RED подтверждён реальным DecisionCore; GREEN2211/2211,
review9/10,H0/M0/L0, fixed89 снова полностью совпал с995b по actual outputs и
каждому классу:19/47 dirty,39/42 clean. Native13/13 PASS. Это принимается как
устранение выявленного обхода authority, но не как полный TD-123/release/quality
PASS. Ни37073948, ниfa15601f не установлены; дальнейшая работа — срок к Space.
Фиксированные8 пар при80ms дали своевременное исправление0/8→7/8 и clean24/24
у обеих сборок. Predefined gate8/8 FAIL; один срыв103ms включает22.3ms очереди
и80.6ms расчёта. Это повтор одной фразы, не показатель точности на8 словах.
Composite во всех8 повторах отдельно ready-NoApply. Exact receipt:
private autocorrect-live-ojoasco5/cadence-stability-summary-v1.json.
Текущий следующий кандидат переиспользует чистый decoder reconstruction до
limit/reserve отбора; component parity224/224 и fresh code review9/10 PASS.
Его fixed89 совпал сbaseline,13native controls PASS; новая8-pair80ms серия
дала cache8/8 противparent5/8 приclean24/24 у обеих. Ограниченный срок кSpace
пройден; теперь ready-refusal, затем общие release/quality/physical gates.
Аудит ready-refusal:25 отказов,23 ожидаемых результата удержаны;21 без достаточной
L3/точной L4 authority, два отклонены скрытой неоднозначностью. У одного из двух
уже есть полный лексический Winner; выбран минимальный перенос проверенного
frame capability через общую неопределённость L4, с сохранением независимых
противоречий и всех safety/verifier checks. Варианты9/8/4 и последствия записаны
до кода в owning architecture. Отдельный L1.1 pilot:43 однословных повреждения,
23 цели в lattice,0 target Winner; это не новый полный heldout. Более широкая
лексическая/контекстная недостаточность остаётся открыта. Ограниченный adapter
теперь реализован: RED только на новом regression; итоговый GREEN2 221/2 221,
code review9/10,H0/M0/L0 после усиления независимого verifier-контроля.
Частная7a58535c прошла full fixed89:19/47→20/47 dirty приclean39/42,
без новых ошибочных замен и без регрессии класса.13 native controls PASS,
8/8 timely missing-letter/24/24 clean при80ms; composite0/8 остаётся готовым
отказом. Наблюдаемый VmHWM352.53MiB. Ограниченный результат принят; общая
медиана подготовки53.030→66.788ms, ускорение не заявлено.21 SuggestOnly,
одна другая ambiguity и два отсутствующих boundary targets остаются открыты.
Полный quality/release/physical PASS ещё не получен. Установки нет.
Все измеренные факты и ограничения — в конце owning architecture.
Точные результаты и per-class таблица — в owning architecture; private packet
`fixed89-v3-v4-layout-authority-evidence.json` отделяет query failure от authority.

Review описания:9/10,H0/M0/L2. Обе редакционные поправки применены: явно
разделены исполненные слова и правильные восстановления; достаточность
cancellation для80ms остаётся непроверенной, гарантии из timing не следуют.

## Исторический порядок работы

Сначала завершить текущий релиз1.0.66 и проверить push. Не смешивать эту
задачу с TD-120/TD-121 и не задерживать1.0.66 новой работой над качеством Wave.
Запись цели не означает выбранный алгоритм, разрешение на переобучение прямо
сейчас или обещание заранее определённого прироста.

## Продуктовый результат

Wave должна лучше восстанавливать повреждённые слова по общим механизмам
ошибок. Исправление передачи полного токена или снятие чужого suppression
само по себе не считается повышением качества восстановления модели.
Отдельно проверять сохранение правильного текста и отсутствие ложных замен.

## Первый шаг после1.0.66

1. Зафиксировать фактически выпущенную1.0.66 как baseline: commit, бинарники,
   packages/deltas/config, окружение, команды и hashes proof artifacts.
2. Собрать фиксированную heldout-выборку с классами повреждений. Пользовательские
   примеры помогают выбрать классы, но не превращаются в runtime-исключения.
   Личные текстовые журналы не публиковать целиком в Git.
3. Для кластеров отказов найти первый общий разрыв по полной цепочке:
   L1.1 Winner/Tied/ABSTAIN → L2 → L3 → L4 → DecisionCore → verifier.
   Разделить отсутствие кандидата, потерю в bounded lattice, неверный ранг,
   отказ authority и ошибку реального применения.
4. До production-кода предложить несколько минимально достаточных системных
   решений, оценить каждое1–10, рекомендовать вариант по измеренному выигрышу,
   риску, стоимости поддержки и ресурсам. Более сложные решения — отдельно.

## Как доказать «стала лучше»

- Сравнение одной и той же fixed proof выборки до/после: aggregate и каждый
  error class отдельно. Не скрывать регрессию класса улучшенным средним.
- Для L1 действует контракт проекта: strict unique top-1 >95% для каждого
  damage class; отдельно clean preservation, lattice coverage, false certainty,
  package/RSS budgets и latency. Один хороший показатель не заменяет остальные.
- Отдельные denominators: найденные/удержанные/выбранные кандидаты, допустимые
  применения, фактические правильные замены, ложные замены и сохранённый clean
  текст. Routing/avoided work не являются proof качества.
- Все три профиля «Осторожность», wrong-layout/mixed-input и обычные опечатки
  измеряются раздельно. Не обещать одинаковую Apply-долю у разных safety profiles.
- Измерять cold/warm latency и хвост задержек, CPU/RSS; не покупать качество
  зависаниями интерфейса, неограниченным поиском или увеличением Space deadline.

## Границы реализации и приёмка

Никаких literal word/suffix/source-id exceptions в runtime, ручных весов для
демонстрационных примеров, ослабления SafetyGate/verifier и потери grounded
кандидатов из-за общей неопределённости верхнего слоя. Не менять package и
алгоритм одновременно без раздельной атрибуции эффекта.

Работа по shared-mechanism clusters, TDD, последственный анализ перед правками,
удалённые guarded проверки на20CPU, актуальный architecture graph. Независимое
fresh-context review1–10, целевое ≥8, без неустранённых High/Medium, максимум1–2
repair passes. Точное содержание1.0.67 выбирается после baseline, не здесь.

DONE только после доказанного улучшения в заявленной области без регрессий
обязательных контрактов, честного списка непроверенного и проверенного
release/commit/push. Диагностика начата2026-09-08; общий прирост качества ещё не измерен.

Предыдущий implementation milestone: bounded L3 recurrence для двух правок
в частной1dc3a283. Scoped2233/2233, fresh code review9/10, fixed89 без регрессий,
native13 и quiet80ms PASS. Новая независимая контекстная семья:0/8→6/8 dirty,
clean8/8; пользовательские две ошибки при80ms обе8/8. Общий fixed89 остаётся
20/47 dirty,40/42 clean, поэтому это не общий quality PASS. Два остаточных
контекстных случая имеют пустое поле до L3/DecisionCore. Все классы, ресурсы,
латентность и точные receipts записаны в конце owning architecture.
На момент этого предыдущего milestone установка ещё не выполнялась.
Текущая установка и физическая приёмка описаны в начале задачи; остаточные
механизмы рождения/удержания и достаточности evidence остаются общим долгом.
На переходах между этапами показывать актуальную карту разработки деревом.


## Release102 reconciliation —2026-10-26

2026-10-26 release102 reconciliation: Target1.0.67 below is historical,
not a current release requirement or a completed quality gate. The authoritative
quality checkout is /home/ubu/projects/lay-syntax-agreement-20260929, observed
HEAD0e8ca41644c13901961b2726953ffa53f15395be; current roadmap entry is
USER_REQUESTED_RANKER_RELEASE_PREPARATION with quality NOT_PASS. Preserve that
roadmap's R1/R2 admission and every per-class conjunctive quality gate. This
runtime/build release performs no fit, research-checkout mutation, model
promotion or general restoration claim. ACTIVE_QUALITY remains open.
