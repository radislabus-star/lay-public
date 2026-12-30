# Документация Lay

## С чего начать

| Задача | Куда перейти |
|---|---|
| Установить Lay или узнать о совместимости | [Руководство](../README.md) · [English](../README.en.md) |
| Понять, как устроена программа | [Принцип работы](../HOW_IT_WORKS.md) · [Архитектурный контракт](../ARCHITECTURE.md) |
| Продолжить работу | [Реестр TD](../tech_debt/README.md) · [Последняя рабочая запись](development/lay2-handoff.md) |
| Найти прежний опыт | [Поиск и воспроизведение](history/README.md) · [Закрытые задачи](../tech_debt/closed.md) |
| Найти причину сбоя в окне | [Памятка по симптомам](development/native-field-recipes.md) · [Сценарии проверки полей](../tests/manual/window_checklist.md) |
| Подготовить изменение | [Правила проекта](../AGENTS.md) · [Порядок разработки](../DEVELOPMENT.md) · [Назначение скриптов](../scripts/README.md) |
| Разобрать старую сборку | [Версии](../VERSIONING.md) · [Архив и восстановление](../ARCHIVE.md) |

## Ввод и предсказание

- [Владелец изменения текста](text-mutation-monopoly-plan.md) и
  [границы интеграции с полем](architecture/field-integration-isolation-2026-10-28.md).
- [Double Shift](double-shift-physical-layout-contract.md),
  [проверка цели IME](ime-canonical-target-authority-paper-2026-08-17.md) и
  [лексические кандидаты и словарь V13](ime-target-authority-slice8-lexical-readout-2026-08-23.md).
- [Путь от L1 до L4](l1-l4-intelligence-route.md),
  [архитектура L2 и L1.1](l2-l11-canonical-architecture.md) и
  [подсказки L1.1 V10 и L2.2](architecture/predictive-release.md).
- [Контекст L3](l3-online-phase-field.md) и [память переходов L4](l4-causal-transition-memory-plan.md).

## Проверки и история

[Группы тестов](test-lanes.md) · [Версии Rust](rust-toolchain-policy.md) ·
[Правила статической проверки](lint-policy.md) · [Оконные инструменты](development/native-diagnostics-workflow.md)

В [решениях по архитектуре](architecture/decisions/) зафиксированы причины
и границы конкретных изменений. Датированные отчёты описывают свои снимки.
Для повторения проверки возьмите соответствующие исходники и данные из
[архива](../ARCHIVE.md).

Предыдущие обзоры состава проекта — [сентябрь](project-cleanup-2026-09-08.md)
и [октябрь](repository-audit-2026-10-06.md).
