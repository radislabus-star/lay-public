/* Expected test plans only. Never convert, insert or inject input into a field. */
(function (root) {
    "use strict";
    const manual = [
        { id: "greeting", label: "Базовый Double Shift", ru: "привет", en: "ghbdtn" },
        { id: "short", label: "Одна буква", ru: "а", en: "f" },
        { id: "long", label: "Длинное слово", ru: "параллелепипед", en: "gfhfkktktgbgtl" },
        { id: "mixed-case", label: "Смешанный регистр", ru: "ПрИвЕт", en: "GhBdTn" },
        { id: "previous-word", label: "Предыдущее слово и запятая", ru: "тест, привет", en: "тест, ghbdtn", stablePrefix: "тест, " },
        { id: "english-first", label: "Начало с английской раскладки", ru: "проверка", en: "ghjdthrf", mode: "en" },
        { id: "hyphen", label: "Double Shift внутри слова с дефисом", ru: "кто-то", en: "rnj-nj" },
    ].map(x => ({ ...x, family: "manual" }));
    const functional = [
        { id: "space-en-ru", label: "Space: EN → RU", mode: "en" },
        { id: "space-ru-en", label: "Space: RU → EN" },
        { id: "clean-en", label: "Чистое EN сохраняется", mode: "en" },
        { id: "typo-undo", label: "Опечатка → Space → отмена" },
        { id: "moved-boundary", label: "Перенос буквы между словами" },
        { id: "completion-tab", label: "Tab → Double Shift → возврат" },
        { id: "caret-edit", label: "Курсор → Backspace → ввод" },
        { id: "selection-replace", label: "Выделение → замена" },
        { id: "focus-return", label: "Уход и возврат фокуса" },
        { id: "typo-cycle", label: "Опечатка → отмена → повтор исправления" },
        { id: "layout-cycle", label: "Автопереворот → отмена → повтор", mode: "en" },
        { id: "completion-tab-second", label: "Tab во втором слове → два Double Shift", stablePrefix: "привет " },
        { id: "completion-tab-next", label: "Tab → сразу следующая буква" },
        { id: "short-first", label: "Короткое yt в начале строки", mode: "en" },
        { id: "short-context", label: "Короткое yt после wechat", mode: "en", stablePrefix: "wechat " },
        { id: "hyphen-clean", label: "Сохранить из-за после Space" },
        { id: "hyphen-flip", label: "Целиком цш-аш → wi-fi и обратно" },
        { id: "hint-shift", label: "Подсказка видна → ДШ без Tab, первое слово" },
        { id: "hint-shift-second", label: "Подсказка видна → ДШ без Tab, второе слово", stablePrefix: "привет " },
    ].map(x => ({ ...x, family: "functional" }));
    const CASES = Object.freeze([...manual, ...functional].map(Object.freeze));
    const type = (text, mode = "ru", hint) => ({ id: "type_" + mode, text,
        hint: hint || `Выбери ${mode.toUpperCase()}. Набери «${text}» физическими клавишами.` });
    const action = (id, text, hint, code, extra = {}) => ({ id, text, hint, requiredKey: { code }, ...extra });
    const decoder = (text, mode) => ({ id: "decoder_" + mode, requiredKey: { code: "KeyZ" }, text: text + (mode === "ru" ? "я" : "z"),
        wrongText: text + (mode === "ru" ? "z" : "я"), hint: `Нажми Я/Z: должна добавиться ${mode === "ru" ? "русская я" : "латинская z"}.` });
    const erase = (text, mode) => action("erase_" + mode, text, "Backspace один раз: удали только контрольную букву.", "Backspace");
    const toggle = (text, mode, id = "toggle_" + mode) => ({ id, text, toggleCount: 1,
        hint: `Дважды нажми и отпусти один Shift: должно стать «${text}».` });
    const roundtrip = (ru, en, mode = "ru") => {
        const first = mode === "ru" ? [en, "en"] : [ru, "ru"], second = mode === "ru" ? [ru, "ru"] : [en, "en"];
        return [toggle(...first), decoder(...first), erase(...first), toggle(...second), decoder(...second), erase(...second)];
    };
    const space = (text) => action("apply_space", text, `Нажми Space один раз: должно стать «${text}».`, "Space", { operation: "space", composing: false });
    const probe = (text, mode) => [decoder(text, mode), erase(text, mode)];
    // Keep the text untouched between undo and reapplication. A decoder probe
    // here would start a new word and could revoke the edit being checked.
    const correctionCycle = (original, from, corrected, to) => [
        type(original, from), space(corrected),
        toggle(original + " ", from, "toggle_undo"), toggle(corrected, to, "toggle_reapply"),
        ...probe(corrected, to)
    ];
    const completion = (prefix = "") => [
        type(prefix + "пров", "ru", `Выбери RU. Набери «${prefix}пров». Жди подсказку «проверка». Если её нет, нажми Esc.`),
        action("accept_tab", prefix + "проверка ", `Если видна подсказка «проверка», нажми Tab один раз. Ожидается «${prefix}проверка » с одним пробелом. Иначе Esc.`,
            "Tab", { operation: "tab", composing: false, preconditionReason: "EXPECTED_COMPLETION_UNAVAILABLE" })
    ];
    function buildCase(caseId = "greeting", scenario = "active", sequence = "roundtrip") {
        const spec = CASES.find(x => x.id === caseId);
        if (!spec || !["active", "space"].includes(scenario) || !["roundtrip", "burst5"].includes(sequence)) throw new Error("Invalid case");
        const mode = spec.mode || "ru";
        let stages, hintWitness;
        if (spec.family === "manual") {
            const suffix = scenario === "space" ? " " : "", ru = spec.ru + suffix, en = spec.en + suffix;
            const from = mode === "ru" ? ru : en, to = mode === "ru" ? en : ru, targetMode = mode === "ru" ? "en" : "ru";
            stages = [type(from, mode), ...(sequence === "burst5" ? [
                { id: "toggle_burst5", text: to, alternateText: from, toggleCount: 5,
                    hint: "Пять Double Shift подряд: десять нажатий и отпусканий одного Shift, без других клавиш и смены фокуса." },
                { ...decoder(to, targetMode), id: "decoder_burst5" }, { ...erase(to, targetMode), id: "erase_burst5" },
            ] : roundtrip(ru, en, mode))];
        } else {
            switch (caseId) {
            case "space-en-ru": stages = [type("ghbdtn", "en"), space("привет "), decoder("привет ", "ru"), erase("привет ", "ru")]; break;
            case "space-ru-en": stages = [type("дфн"), space("lay "), decoder("lay ", "en"), erase("lay ", "en")]; break;
            case "clean-en": stages = [type("max", "en"), space("max "), decoder("max ", "en"), erase("max ", "en")]; break;
            case "moved-boundary": stages = [type("должн ыбыть"), space("должны быть "), decoder("должны быть ", "ru"), erase("должны быть ", "ru")]; break;
            case "typo-undo": stages = [type("превет"), space("привет "), toggle("превет ", "ru", "toggle_undo"), decoder("превет ", "ru"), erase("превет ", "ru")]; break;
            case "completion-tab": stages = [...completion(), ...roundtrip("проверка ", "ghjdthrf ")]; break;
            case "completion-tab-second": stages = [...completion(spec.stablePrefix), ...roundtrip("привет проверка ", "привет ghjdthrf ")]; break;
            case "completion-tab-next": stages = [...completion(), ...probe("проверка ", "ru")]; break;
            case "typo-cycle": stages = correctionCycle("превет", mode, "привет ", "ru"); break;
            case "layout-cycle": stages = correctionCycle("ghbdtn", mode, "привет ", "ru"); break;
            case "hyphen-flip": stages = correctionCycle("цш-аш", mode, "wi-fi ", "en"); break;
            case "hint-shift":
            case "hint-shift-second": {
                const prefix = spec.stablePrefix || "", typed = prefix + "пров";
                hintWitness = { typed: "пров", candidate: "проверка", evidence: "NATIVE_REQUIRED" };
                const flips = roundtrip(typed, prefix + "ghjd");
                Object.assign(flips[0], {
                    hint: "Видно окончание «ерка»? Дважды нажми левый Shift без Tab и пробела. Если подсказки нет, нажми Esc.",
                    preconditionReason: "EXPECTED_COMPLETION_UNAVAILABLE",
                    forbiddenTargets: [prefix + "проверка", prefix + "ghjdthrf"],
                });
                stages = [type(typed), ...flips];
                break;
            }
            case "hyphen-clean": stages = [type("из-за"), space("из-за "), ...probe("из-за ", "ru")]; break;
            case "short-first":
            case "short-context": {
                const prefix = spec.stablePrefix || "", target = prefix + "не ";
                stages = [type(prefix + "yt", mode), space(target), ...probe(target, "ru")]; break;
            }
            case "caret-edit": stages = [type("привет"),
                action("caret_left", "привет", "Нажми ArrowLeft три раза: курсор после «при».", "ArrowLeft", { requiredKey: { code: "ArrowLeft", count: 3 }, caret: 3 }),
                action("erase_middle", "првет", "Backspace: удали только «и» в середине слова.", "Backspace", { caret: 2 }),
                action("insert_middle", "привет", "Нажми И/B: восстанови «привет» в середине слова.", "KeyB", { caret: 3 }),
                action("caret_end", "привет", "Нажми End: курсор в конце слова.", "End", { caret: 6 }), ...roundtrip("привет", "ghbdtn")]; break;
            case "selection-replace": stages = [type("тест привет"),
                action("select_all", "тест привет", "Ctrl+A внутри поля: выдели весь его текст.", "KeyA", { requiredKey: { code: "KeyA", ctrlKey: true }, selection: [0, 11] }),
                action("replace_selection", "а", "Нажми А/F: выделение заменяется ровно одной «а».", "KeyF", { caret: 1, operation: "selected-replacement" }),
                ...roundtrip("а", "f")]; break;
            case "focus-return": stages = [type("привет"),
                { id: "leave_focus", text: "привет", focusEvent: "focusout", focused: false, hint: "Щёлкни другое тестовое поле. Ничего в нём не вводи." },
                { id: "return_focus", text: "привет", focusEvent: "focusin", focused: true, hint: "Верни фокус в исходное поле, поставив курсор в конец слова." },
                action("after_focus_letter", "приветы", "Нажми Ы/S: должна добавиться «ы» без потери старого текста.", "KeyS"),
                action("after_focus_erase", "привет", "Backspace один раз: верни «привет».", "Backspace"), ...roundtrip("привет", "ghbdtn")]; break;
            }
            sequence = "functional"; scenario = "fixed";
        }
        return { caseId, label: spec.label, family: spec.family, initialMode: mode, stablePrefix: spec.stablePrefix || null, scenario, sequence, stages,
            ...(hintWitness ? { hintWitness } : {}),
            expectedToggles: stages.reduce((n, x) => n + (x.toggleCount || 0), 0),
            expectedOperations: stages.filter(x => x.operation).map(x => x.operation) };
    }
    const api = { CASES, buildCase };
    if (typeof module !== "undefined" && module.exports) module.exports = api;
    root.LayBrowserCases = api;
})(typeof globalThis !== "undefined" ? globalThis : this);
