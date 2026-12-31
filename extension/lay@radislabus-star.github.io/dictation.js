import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk?version=4.0';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';
import System from 'system';
import {loadConfig, notifyVoiceSettingsChanged, saveSettingsChanges, VOICE_TRIGGER_OPTIONS} from './tray_support.js';

const LANGUAGES = [
    {code: 'ru', label: 'Русский'},
    {code: 'en', label: 'English'},
    {code: 'uk', label: 'Українська'},
];
const LAY = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'lib', 'lay', 'bin', 'lay']);
const SAMPLE_RATE = 16000;
const MAX_SECONDS = 120;
const MIC_TEST_SECONDS = 3;
const SIGINT = 2;
const SIGTERM = 15;
const MODEL_ACTIONS = {
    missing: 'Загрузить модель (33,70 МиБ)',
    damaged: 'Загрузить модель заново (33,70 МиБ)',
    unknown: 'Проверить модель',
};
const MODEL_MESSAGES = {
    ready: 'Модель готова. Запись длится до 120 секунд.',
    missing: 'Для диктовки нужна модель распознавания речи.',
    damaged: 'Модель повреждена. Загрузите её заново.',
};

Gio._promisify(Gio.Subprocess.prototype, 'wait_async');
Gio._promisify(Gio.Subprocess.prototype, 'communicate_async');
Gio._promisify(Gio.InputStream.prototype, 'read_bytes_async');

function decode(bytes) {
    return bytes ? new TextDecoder().decode(bytes.get_data()).trim() : '';
}

function clearTimer(job, name) {
    if (job[name]) {
        GLib.Source.remove(job[name]);
        job[name] = 0;
    }
}

export function createDictationWindow(app, spawn = (argv, flags) => Gio.Subprocess.new(argv, flags),
    {settings = false} = {}) {
    const config = settings ? loadConfig() : null;
    const seconds = settings ? MIC_TEST_SECONDS : MAX_SECONDS;
    const maxSamples = SAMPLE_RATE * seconds;
    const maxBytes = maxSamples * 2;
    const window = new Adw.ApplicationWindow({
        application: app,
        title: settings ? 'Голосовой ввод Lay' : 'Диктовка Lay',
        default_width: 540,
        default_height: 410,
        icon_name: 'io.github.radislabus_star.LaySettings',
    });
    const root = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL});
    const content = new Gtk.Box({
        orientation: Gtk.Orientation.VERTICAL,
        spacing: 12,
        margin_top: 18,
        margin_bottom: 18,
        margin_start: 24,
        margin_end: 24,
    });
    root.append(new Adw.HeaderBar());
    root.append(content);
    window.set_content(root);

    let enabled;
    let triggers;
    let conflict;
    if (settings) {
        enabled = new Gtk.CheckButton({
            name: 'voice-enabled', label: 'Разрешить голосовой ввод', active: config.voice_enabled,
        });
        content.append(enabled);
        triggers = new Gtk.DropDown({
            name: 'voice-trigger',
            model: Gtk.StringList.new(VOICE_TRIGGER_OPTIONS.map(([, label]) => label)),
            selected: VOICE_TRIGGER_OPTIONS.findIndex(([id]) => id === config.voice_trigger),
        });
        const triggerRow = new Gtk.Box({spacing: 12});
        triggerRow.append(new Gtk.Label({label: '_Жест', use_underline: true, mnemonic_widget: triggers}));
        triggerRow.append(triggers);
        content.append(triggerRow);
        conflict = new Gtk.Label({name: 'voice-trigger-conflict', xalign: 0, wrap: true});
        conflict.add_css_class('warning');
        content.append(conflict);
    }

    const languages = new Gtk.DropDown({
        name: 'dictation-language',
        model: Gtk.StringList.new(LANGUAGES.map(language => language.label)),
        selected: settings ? LANGUAGES.findIndex(language => language.code === config.voice_language) : 0,
    });
    const languageRow = new Gtk.Box({spacing: 12});
    languageRow.append(new Gtk.Label({
        label: '_Язык',
        use_underline: true,
        mnemonic_widget: languages,
    }));
    languageRow.append(languages);
    content.append(languageRow);

    const start = new Gtk.Button({
        name: settings ? 'voice-microphone-test' : 'dictation-start',
        label: settings ? 'Проверить микрофон' : 'Начать',
    });
    const stop = new Gtk.Button({name: 'dictation-stop', label: 'Стоп'});
    const cancel = new Gtk.Button({name: 'dictation-cancel', label: 'Отменить'});
    const modelAction = new Gtk.Button({name: 'dictation-model', halign: Gtk.Align.START});
    start.add_css_class('suggested-action');
    const recordingActions = new Gtk.Box({spacing: 8});
    recordingActions.append(start);
    if (!settings)
        recordingActions.append(stop);
    recordingActions.append(cancel);
    const status = new Gtk.Label({name: 'dictation-status', xalign: 0, wrap: true});
    if (settings)
        content.append(new Gtk.Label({label: 'Модель TinyASR · распознавание на этом компьютере', xalign: 0}));
    content.append(recordingActions);
    content.append(status);
    content.append(modelAction);

    let editor;
    let copy;
    let buffer;
    if (settings) {
        content.append(new Gtk.Label({
            label: 'Для диктовки нажмите микрофон на панели Lay, когда каретка стоит в поддерживаемом поле. ' +
                '«Стоп» завершает последнюю фразу. «Отменить» отбрасывает её.',
            xalign: 0, wrap: true,
        }));
    } else {
        editor = new Gtk.TextView({
            name: 'dictation-text', wrap_mode: Gtk.WrapMode.WORD_CHAR,
            top_margin: 10, bottom_margin: 10, left_margin: 10, right_margin: 10,
        });
        content.append(new Gtk.Label({
            label: '_Текст диктовки', use_underline: true, mnemonic_widget: editor, xalign: 0,
        }));
        content.append(new Gtk.ScrolledWindow({
            child: editor, has_frame: true, vexpand: true, min_content_height: 120,
        }));
        copy = new Gtk.Button({name: 'dictation-copy', label: 'Скопировать', halign: Gtk.Align.END});
        content.append(copy);
        buffer = editor.get_buffer();
    }

    let active = null;
    let model = 'unknown';
    let closed = false;

    function show(message, error = false) {
        status.label = message;
        if (error)
            status.add_css_class('error');
        else
            status.remove_css_class('error');
    }

    function render() {
        const idle = active === null;
        languages.sensitive = idle;
        if (settings) {
            enabled.sensitive = idle;
            triggers.sensitive = idle;
            cancel.visible = !idle;
        } else {
            editor.editable = idle;
            copy.sensitive = idle && buffer.text.trim().length > 0;
        }
        start.sensitive = idle && (settings || model === 'ready');
        stop.sensitive = active?.phase === 'recording' && !active.stopping && !active.cancelled;
        cancel.sensitive = !idle && !active.cancelled;
        modelAction.visible = model !== 'ready';
        modelAction.sensitive = idle;
        if (modelAction.visible)
            modelAction.label = MODEL_ACTIONS[model];
    }

    async function run(phase, message, work) {
        if (closed || active)
            return;
        const job = {
            phase,
            cancellable: new Gio.Cancellable(),
            process: null,
            cancelled: false,
            stopping: false,
            unresponsive: false,
            recordingTimer: 0,
            stopTimer: 0,
        };
        active = job;
        show(message);
        render();
        try {
            await work(job);
        } catch (error) {
            if (!closed && !job.cancelled)
                show(error.message, true);
        } finally {
            active = null;
            if (closed)
                window.destroy();
            else
                render();
        }
    }

    async function withProcess(job, argv, flags, launchError, work) {
        let process;
        try {
            process = spawn(argv, flags);
        } catch {
            throw new Error(launchError);
        }
        job.process = process;
        try {
            const result = await work(process);
            await process.wait_async(null);
            return {process, result};
        } catch (error) {
            process.force_exit();
            await process.wait_async(null);
            throw error;
        } finally {
            job.process = null;
        }
    }

    async function callLay(job, args, failure, input = null) {
        const pipes = Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE;
        const flags = input ? pipes | Gio.SubprocessFlags.STDIN_PIPE : pipes;
        const {process, result: [stdout, stderr]} = await withProcess(job, [LAY, ...args], flags,
            'Не удалось запустить Lay. Проверьте установку приложения.',
            child => child.communicate_async(input, job.cancellable));
        if (!process.get_successful()) {
            const detail = decode(stderr).slice(0, 400);
            throw new Error(detail ? `${failure} ${detail}` : failure);
        }
        return decode(stdout);
    }

    function checkModel() {
        return run('check', 'Проверяем модель…', async job => {
            const result = await callLay(job, ['--voice-status'], 'Не удалось проверить модель.');
            if (job.cancelled)
                return;
            if (!Object.prototype.hasOwnProperty.call(MODEL_MESSAGES, result))
                throw new Error('Lay вернул неизвестное состояние модели.');
            model = result;
            show(settings && model === 'ready' ? 'Модель готова.' : MODEL_MESSAGES[model]);
        });
    }

    function setupModel() {
        return run('setup', 'Загружаем модель (33,70 МиБ)…', async job => {
            await callLay(job, ['--voice-setup'], 'Не удалось загрузить модель.');
            if (job.cancelled)
                return;
            model = 'ready';
            show(settings ? 'Модель готова.' : MODEL_MESSAGES.ready);
        });
    }

    function stopRecording(job, limitReached = false) {
        if (!job.process || job.stopping || job.cancelled)
            return;
        job.stopping = true;
        clearTimer(job, 'recordingTimer');
        show(limitReached && !settings ? 'Достигнут предел записи. Останавливаем…' : 'Останавливаем запись…');
        render();
        job.process.send_signal(SIGINT);
        job.stopTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1500, () => {
            job.stopTimer = 0;
            job.unresponsive = true;
            job.process?.force_exit();
            job.cancellable.cancel();
            return GLib.SOURCE_REMOVE;
        });
    }

    // Older pw-record selects raw PCM for stdout automatically. Later versions
    // require --raw, and only recent builds expose --sample-count.
    let recorder = null;
    async function prepareRecorder(job) {
        const {process, result: [stdout, stderr]} = await withProcess(job,
            ['pw-record', '--help'], Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE,
            'Не найден pw-record. Установите пакет pipewire-bin.',
            child => child.communicate_async(null, job.cancellable));
        const help = decode(stdout) + '\n' + decode(stderr);
        if (!process.get_successful() || !['--rate', '--channels', '--format'].every(flag => help.includes(flag)))
            throw new Error('Не удалось проверить параметры pw-record.');
        const args = ['pw-record'];
        if (/--raw\b/.test(help))
            args.push('--raw');
        args.push(`--rate=${SAMPLE_RATE}`, '--channels=1', '--format=s16');
        if (/--sample-count\b/.test(help))
            args.push(`--sample-count=${maxSamples}`);
        args.push('-');
        return args;
    }

    async function capture(job) {
        try {
            const {process, result: audio} = await withProcess(job, recorder,
                Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE,
                'Не удалось запустить pw-record. Проверьте, установлен ли PipeWire.',
                async child => {
                    job.recordingTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, seconds * 1000, () => {
                        job.recordingTimer = 0;
                        stopRecording(job, true);
                        return GLib.SOURCE_REMOVE;
                    });
                    const pipe = child.get_stdout_pipe();
                    const pcm = new Uint8Array(maxBytes);
                    let length = 0;
                    try {
                        while (true) {
                            const bytes = await pipe.read_bytes_async(
                                Math.min(16384, maxBytes - length + 1),
                                GLib.PRIORITY_DEFAULT, job.cancellable);
                            const count = bytes.get_size();
                            if (!count)
                                break;
                            if (length + count > maxBytes) {
                                if (!settings)
                                    throw new Error('Запись превысила предел в 120 секунд.');
                                pcm.set(bytes.get_data().subarray(0, maxBytes - length), length);
                                stopRecording(job, true);
                                return pcm;
                            }
                            pcm.set(bytes.get_data(), length);
                            length += count;
                        }
                    } finally {
                        pipe.close(null);
                    }
                    return pcm.subarray(0, length);
                });
            // pw-cat 1.6 exits with 1 on SIGINT and at the capture limit.
            // A spontaneous failure, even with partial audio, is still an error.
            const exit = process.get_if_exited() ? process.get_exit_status() : null;
            const interrupted = job.stopping &&
                ((process.get_if_signaled() && process.get_term_sig() === SIGINT) ||
                 exit === 128 + SIGINT || exit === 1);
            const complete = exit === 1 && audio.length === maxBytes;
            if (!process.get_successful() && !interrupted && !complete)
                throw new Error('Не удалось записать звук. Проверьте микрофон и службу PipeWire.');
            if (!audio.length)
                throw new Error('С микрофона не поступил звук. Проверьте выбранное устройство ввода.');
            if (audio.length % 2 !== 0)
                throw new Error('Запись содержит неполный звуковой отсчёт. Повторите запись.');
            return new GLib.Bytes(audio);
        } catch (error) {
            if (job.unresponsive)
                throw new Error('Микрофон не остановился вовремя. Повторите запись.');
            throw error;
        } finally {
            clearTimer(job, 'recordingTimer');
            clearTimer(job, 'stopTimer');
        }
    }

    function startRecording() {
        const language = LANGUAGES[languages.selected]?.code;
        if (model !== 'ready' || !language)
            return;
        return run('preparing', 'Подготовка записи…', async job => {
            recorder ??= await prepareRecorder(job);
            if (job.cancelled)
                return;
            job.phase = 'recording';
            show('Идёт запись…');
            render();
            const audio = await capture(job);
            if (job.cancelled)
                return;
            job.phase = 'recognition';
            show('Распознаём речь…');
            render();
            const text = await callLay(job, ['--voice-stream', language], 'Не удалось распознать речь.', audio);
            if (job.cancelled)
                return;
            if (text)
                buffer.set_text(text, -1);
            show(text ? 'Распознавание завершено.' : 'Речь не распознана.');
        });
    }

    function testMicrophone() {
        return run('preparing', 'Подготовка проверки…', async job => {
            recorder ??= await prepareRecorder(job);
            if (job.cancelled)
                return;
            job.phase = 'recording';
            show('Проверяем микрофон. Скажите несколько слов.');
            render();
            const audio = await capture(job);
            if (job.cancelled)
                return;
            const bytes = audio.get_data();
            const pcm = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
            let peak = 0;
            for (let offset = 0; offset < pcm.byteLength; offset += 2)
                peak = Math.max(peak, Math.abs(pcm.getInt16(offset, true)));
            if (peak >= 100)
                show('Микрофон передаёт звук.');
            else
                show('Сигнал слишком тихий. Проверьте выбранный микрофон и громкость.', true);
        });
    }

    function cancelTask() {
        if (!active || active.cancelled)
            return;
        active.cancelled = true;
        clearTimer(active, 'recordingTimer');
        clearTimer(active, 'stopTimer');
        active.process?.force_exit();
        active.cancellable.cancel();
        if (!closed) {
            show('Отменено.');
            render();
        }
    }

    start.connect('clicked', settings ? testMicrophone : startRecording);
    stop.connect('clicked', () => {
        if (active?.phase === 'recording')
            stopRecording(active);
    });
    cancel.connect('clicked', cancelTask);
    modelAction.connect('clicked', () => {
        if (model === 'missing' || model === 'damaged')
            setupModel();
        else if (model === 'unknown')
            checkModel();
    });
    if (settings) {
        function showConflict(current) {
            const chosen = VOICE_TRIGGER_OPTIONS.find(([id]) => id === current.voice_trigger);
            conflict.visible = current.voice_enabled && chosen[0] !== 'none' && current.trigger === chosen[0];
            conflict.label = conflict.visible
                ? `${chosen[1]} уже назначен исправлению текста. Выберите другой жест или кнопку на панели.` : '';
        }
        let syncing = false;
        function save(patch) {
            if (syncing)
                return;
            try {
                saveSettingsChanges(patch);
                notifyVoiceSettingsChanged();
            } catch (error) {
                show(error.message, true);
            }
            const current = loadConfig();
            syncing = true;
            enabled.active = current.voice_enabled;
            triggers.selected = VOICE_TRIGGER_OPTIONS.findIndex(([id]) => id === current.voice_trigger);
            languages.selected = LANGUAGES.findIndex(language => language.code === current.voice_language);
            syncing = false;
            showConflict(current);
        }
        showConflict(config);
        enabled.connect('toggled', () => save({voice_enabled: enabled.active}));
        triggers.connect('notify::selected', () => {
            const choice = VOICE_TRIGGER_OPTIONS[triggers.selected];
            if (choice)
                save({voice_trigger: choice[0]});
        });
        languages.connect('notify::selected', () => {
            const language = LANGUAGES[languages.selected];
            if (language)
                save({voice_language: language.code});
        });
    } else {
        copy.connect('clicked', () => {
            if (copy.sensitive && !closed) {
                const content = Gdk.ContentProvider.new_for_value(buffer.text);
                if (window.get_clipboard().set_content(content))
                    show('Текст скопирован.');
                else
                    show('Не удалось скопировать текст.', true);
            }
        });
        buffer.connect('changed', render);
    }
    window.connect('close-request', () => {
        closed = true;
        if (!active)
            return false;
        // Keep ownership of the hidden window until the child has exited.
        window.hide();
        cancelTask();
        return true;
    });
    checkModel();
    return window;
}

export function manageDictationWindow(app, spawn, options) {
    let window = null;
    let reopen = false;
    let quitting = false;

    function open() {
        if (quitting)
            return;
        if (window && !window.get_visible()) {
            reopen = true;
            return;
        }
        window ??= createDictationWindow(app, spawn, options);
        window.present();
        return window;
    }

    app.connect('window-removed', (_app, removed) => {
        if (window !== removed)
            return;
        window = null;
        if (reopen) {
            reopen = false;
            open();
        }
    });
    return {
        open,
        close() {
            quitting = true;
            reopen = false;
            window?.close();
        },
    };
}

if (Gio.File.new_for_uri(import.meta.url).equal(Gio.File.new_for_path(System.programInvocationName))) {
    // The session or display distinguishes desktop logins that share a user bus.
    const session = JSON.stringify([GLib.getenv('XDG_SESSION_ID'),
        GLib.getenv('WAYLAND_DISPLAY') || GLib.getenv('DISPLAY')]);
    const scope = GLib.compute_checksum_for_string(GLib.ChecksumType.SHA256, session, -1).slice(0, 20);
    const settings = ARGV.includes('--settings');
    const appId = settings ? 'LayVoiceSettings' : 'LayDictation';
    const app = new Adw.Application({application_id: `io.github.radislabus_star.${appId}.Session${scope}`});
    const dialog = manageDictationWindow(app, undefined, {settings});
    app.connect('activate', dialog.open);
    // Keep signal lookup synchronous before entering the GTK main loop.
    // Older releases expose Unix signals through GLib itself.
    let addSignal;
    try {
        addSignal = imports.gi.GLibUnix.signal_add;
    } catch {
        addSignal = GLib.unix_signal_add;
    }
    let exitSignal = 0;
    const signals = [SIGINT, SIGTERM].map(signal =>
        addSignal(GLib.PRIORITY_DEFAULT, signal, () => {
            exitSignal = signal;
            dialog.close();
            return GLib.SOURCE_CONTINUE;
        }));
    const status = app.run([]);
    signals.forEach(id => GLib.Source.remove(id));
    System.exit(exitSignal ? 128 + exitSignal : status);
}
