# Продолжение работы над Lay

1. Сверьте ветку и снимок командой `git status -sb` и `git log -1 --oneline`.
   [Cargo.toml](Cargo.toml) показывает версию исходников. Версию установленной
   программы проверяйте отдельно.
2. Найдите задачу в [очереди](tech_debt/README.md) или среди
   [закрытых задач](tech_debt/closed.md). Поиск `python3 -B scripts/lay-work.py task TD-171`
   читает обе части. Подставьте нужный номер. Сверьте карточку и
   [последнюю рабочую запись](docs/development/lay2-handoff.md).
3. До правки прочитайте [правила](AGENTS.md), [архитектурный контракт](ARCHITECTURE.md)
   и [порядок разработки](DEVELOPMENT.md). Для сбоя ввода начните
   с [памятки по симптомам](docs/development/native-field-recipes.md).

Из корня проекта можно получить краткую сводку без чтения всех журналов.

```sh
python3 -B scripts/lay-work.py resume
```

[Поиск прежних опытов](docs/history/README.md) · [Карта документации](docs/README.md) · [История версий](VERSIONING.md) ·
[Прежние рабочие записи и восстановление файлов](ARCHIVE.md)
