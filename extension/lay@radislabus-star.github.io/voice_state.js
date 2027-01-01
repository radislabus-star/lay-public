const PHASES = ['idle', 'preparing', 'recording', 'finishing', 'error'];
const BADGE_SIZE = 22;
const BADGE_DISTANCE = 64;

const REASONS = {
    disabled: 'Включите голосовой ввод в настройках Lay',
    unavailable: 'Голосовой ввод недоступен',
    'unsupported-session': 'В этом сеансе голосовой ввод недоступен',
    'purpose-or-route': 'Тип поля или способ ввода не поддерживает диктовку',
    'unsupported-desktop': 'Прямая диктовка доступна в GNOME Wayland',
    'unverified-route': 'Lay не подтвердил способ ввода в это поле',
    'unsupported-atomic-route': 'Текущий режим ввода не поддерживает диктовку',
    'private-field': 'Диктовка отключена в защищённых полях',
    'unsupported-terminal': 'Диктовка в терминале отключена',
    'unsupported-purpose': 'Тип активного поля не поддерживает диктовку',
    'unverified-content-type': 'Lay не подтвердил тип активного поля',
    'surrounding-text-unavailable': 'Приложение не предоставляет текст вокруг каретки',
    'unsupported-toolkit': 'Способ ввода этого приложения не поддерживает диктовку',
    'field-too-long': 'Лимит диктовки — 4096 символов',
    'unverified-editable-field': 'Lay не подтвердил доступность поля для редактирования',
    'private-or-terminal-field': 'Диктовка отключена в защищённых полях и терминалах',
    'bridge-fence': 'Lay не подтвердил состояние подключения к полю',
    'changed-during-control': 'Состояние поля изменилось во время команды диктовки',
    'changed-recipient': 'Поле ввода изменилось',
    'unsettled-recipient': 'Поле ввода ещё не подтверждено',
    'focused-window': 'Lay не подтвердил активное окно',
    'unsupported-target': 'Lay не подтвердил поле, доступное для диктовки',
    'no-caret': 'Положение каретки не подтверждено',
    'target-changed': 'Поле ввода изменилось',
    selection: 'Снимите выделение в поле ввода',
    composition: 'Завершите ввод слова',
    'model-missing': 'Загрузите модель в настройках диктовки',
    'model-damaged': 'Загрузите модель заново',
    'microphone-unavailable': 'Микрофон недоступен',
    'microphone-changed': 'Микрофон изменился',
    'microphone-muted': 'Микрофон выключен',
    'capture-failed': 'Не удалось записать звук',
    'recognition-failed': 'Не удалось распознать речь',
    'insert-unconfirmed': 'Приложение не подтвердило вставку',
    'gesture-conflict': 'Жест уже назначен исправлению текста',
    busy: 'Завершается голосовой ввод',
    cancelled: 'Диктовка отменена',
    'panel-unavailable': 'Индикатор диктовки недоступен',
    locked: 'Сеанс заблокирован',
    'no-speech': 'Речь не распознана',
};

function validCaret(rect) {
    return Array.isArray(rect) && rect.length === 4 && rect.every(Number.isInteger) &&
        Math.abs(rect[0]) <= 100000 && Math.abs(rect[1]) <= 100000 &&
        rect[2] >= 0 && rect[2] <= 64 && rect[3] > 0 && rect[3] <= 128;
}

export function readVoiceState(raw) {
    if (typeof raw !== 'string' || raw.length > 2048)
        return null;
    try {
        const state = JSON.parse(raw);
        if (!PHASES.includes(state?.phase) || typeof state.enabled !== 'boolean' ||
            typeof state.gesture_enabled !== 'boolean' ||
            !Number.isSafeInteger(state.elapsed_ms) || state.elapsed_ms < 0 ||
            (state.reason !== null && (typeof state.reason !== 'string' || state.reason.length > 100)))
            return null;
        if (state.revision !== undefined &&
            !(typeof state.revision === 'string' && /^\d{1,20}$/.test(state.revision)) &&
            !(Number.isSafeInteger(state.revision) && state.revision >= 0))
            return null;
        if (!voiceBusy(state)) {
            if (state.rect !== null && (!Array.isArray(state.rect) || state.rect.length !== 4 ||
                state.rect.some(coordinate => coordinate !== 0)))
                return null;
            state.rect = null;
        } else if (!validCaret(state.rect)) {
            return null;
        }
        return state;
    } catch {
        return null;
    }
}

export function voiceBusy(state) {
    return state?.phase === 'preparing' || state?.phase === 'recording' || state?.phase === 'finishing';
}

export function voicePanelText(state, elapsedMs) {
    switch (state?.phase) {
    case 'preparing':
        return 'Подготовка… · Стоп';
    case 'recording': {
        const seconds = Math.floor(elapsedMs / 1000);
        return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')} · Стоп`;
    }
    case 'finishing':
        return 'Завершение…';
    default:
        return state?.reason ? (Object.hasOwn(REASONS, state.reason) ? REASONS[state.reason] : REASONS.unavailable) : '';
    }
}

function includes(area, x, y, width, height) {
    return area && x >= area.x && x < area.x + area.width && y >= area.y &&
        x + width <= area.x + area.width && y + height <= area.y + area.height;
}

export function placeVoiceCaret(rect, monitors, windowRect, [badgeWidth, badgeHeight] = [BADGE_SIZE, BADGE_SIZE], clearance) {
    if (!validCaret(rect))
        return null;
    const [x, y, width, height] = rect;
    const monitor = monitors.find(area => includes(area, x, y, width, height));
    if (!monitor || !includes(windowRect, x, y, width, height))
        return null;

    // The short stroke occupies the caret's own stripe. The badge can use
    // known free space beyond the field's window without covering any text.
    const marker = [x, y, Math.min(3, monitor.x + monitor.width - x), Math.min(height, 9)];
    if (Array.isArray(clearance) && clearance.length === 3 &&
        clearance.every(n => Number.isInteger(n) && n >= 0 && n <= 100000)) {
        const [left, above, right] = clearance;
        const top = y - badgeHeight - 3;
        const start = x - left + 3;
        const end = x + right - badgeWidth - 3;
        const bx = Math.min(end, Math.max(start, x - Math.floor(badgeWidth / 2)));
        if (badgeWidth > 0 && badgeHeight > 0 && above >= badgeHeight + 6 && start <= end &&
            includes(windowRect, bx, top, badgeWidth, badgeHeight) &&
            includes(monitor, bx, top, badgeWidth, badgeHeight))
            return {marker, badge: [bx, top]};
    }
    const badgeY = Math.max(monitor.y, Math.min(y, monitor.y + monitor.height - badgeHeight));
    const distance = left => Math.abs(left + badgeWidth / 2 - x);
    const candidates = [windowRect.x + windowRect.width + 3, windowRect.x - badgeWidth - 3]
        .filter(left => badgeWidth > 0 && badgeHeight > 0 && distance(left) <= BADGE_DISTANCE &&
            includes(monitor, left, badgeY, badgeWidth, badgeHeight))
        .sort((a, b) => distance(a) - distance(b));
    return {marker, badge: candidates.length ? [candidates[0], badgeY] : null};
}
