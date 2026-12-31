// Use the Python wrapper. The clipboard must belong to a private X server.
import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk?version=4.0';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {manageDictationWindow} from '../extension/lay@radislabus-star.github.io/dictation.js';

if (GLib.getenv('LAY_TEST_DICTATION_ISOLATED') !== '1' || GLib.getenv('GDK_BACKEND') !== 'x11')
    throw new Error('Run tests/test_voice_integration.py in its isolated test environment');
Gio._promisify(Gdk.Clipboard.prototype, 'read_text_async');

const LAY = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'lib', 'lay', 'bin', 'lay']);
const PROFILE = ARGV[0] ?? 'pipewire';
const STOP_CODE = PROFILE === 'signal' ? 130 : 1;
const RAW = PROFILE !== 'legacy';
const SAMPLE_LIMIT = PROFILE === 'pipewire';
const PCM = '110000800000ff7f';
const CHILD = `
import signal
import sys

mode, value = sys.argv[1:]
if mode == 'error':
    sys.stderr.write(value + '\\n')
    sys.exit(1)
if mode == 'output':
    print(value)
elif mode == 'no-device':
    sys.exit(1)
elif mode == 'overflow':
    sys.stdout.buffer.write(bytes(3840001))
elif mode in ('partial-error', 'limit'):
    sys.stdout.buffer.write(bytes(3840000) if mode == 'limit' else bytes.fromhex(value))
    sys.exit(1)
elif mode in ('pcm', 'hold-pcm'):
    if mode == 'hold-pcm':
        signal.signal(signal.SIGINT, lambda *_: sys.exit(${STOP_CODE}))
    sys.stdout.buffer.write(bytes.fromhex(value))
    sys.stdout.buffer.flush()
    if mode == 'hold-pcm':
        sys.stderr.buffer.write(b'R')
        sys.stderr.buffer.flush()
        while True:
            signal.pause()
elif mode in ('transcribe', 'hold-transcribe', 'silent'):
    expected, text = value.split(':', 1)
    recorded = sys.stdin.buffer.read()
    if recorded != (bytes(3840000) if expected == 'limit' else bytes.fromhex(expected)):
        sys.stderr.write('Unexpected PCM input')
        sys.exit(2)
    if mode == 'transcribe':
        print(text)
    if mode == 'hold-transcribe':
        while True:
            signal.pause()
`;

const children = [];

function assert(condition, message) {
    if (!condition)
        throw new Error(message);
}

function equal(actual, expected, message) {
    assert(actual === expected,
        `${message}. Expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`);
}

function childProcess(mode, value, flags) {
    const process = Gio.Subprocess.new(['/usr/bin/python3', '-c', CHILD, mode, value], flags);
    children.push(process);
    return process;
}

function control(widget, name) {
    if (widget.get_name() === `dictation-${name}`)
        return widget;
    for (let child = widget.get_first_child(); child; child = child.get_next_sibling()) {
        const found = control(child, name);
        if (found)
            return found;
    }
    return null;
}

async function captureReady(process) {
    const marker = await process.get_stderr_pipe().read_bytes_async(1, GLib.PRIORITY_DEFAULT, null);
    equal(marker.get_data()[0], 82, 'Recorder readiness marker');
}

async function until(condition, message) {
    const deadline = GLib.get_monotonic_time() + 3_000_000;
    while (!condition()) {
        assert(GLib.get_monotonic_time() < deadline, message);
        await new Promise(resolve => {
            GLib.timeout_add(GLib.PRIORITY_DEFAULT, 10, () => {
                resolve();
                return GLib.SOURCE_REMOVE;
            });
        });
    }
}

async function test(app) {
    const clipboard = Gdk.Display.get_default().get_clipboard();
    assert(clipboard.set_content(Gdk.ContentProvider.new_for_value('До диктовки')), 'Isolated clipboard');
    const calls = [];
    let recorder;
    let recognizer;
    let modelReply = 'damaged';
    let setupFails = true;
    let captureMode = 'no-device';
    let streamMode = 'transcribe';
    let expectedLanguage = 'ru';
    const makeChild = (argv, flags) => {
        calls.push(argv.slice());
        if (argv[0] === 'pw-record') {
            if (argv[1] === '--help') {
                const help = ['--rate', '--channels', '--format'];
                if (RAW)
                    help.push('  -a, --raw       RAW mode');
                if (SAMPLE_LIMIT)
                    help.push('  -n, --sample-count COUNT');
                return childProcess('output', help.join('\\n'), flags);
            }
            const expected = ['pw-record'];
            if (RAW)
                expected.push('--raw');
            expected.push('--rate=16000', '--channels=1', '--format=s16');
            if (SAMPLE_LIMIT)
                expected.push('--sample-count=1920000');
            expected.push('-');
            equal(argv.join(' '), expected.join(' '), 'Capture command');
            // Read the fixture's readiness marker separately from the PCM pipe.
            if (captureMode === 'hold-pcm')
                flags = (flags & ~Gio.SubprocessFlags.STDERR_SILENCE) | Gio.SubprocessFlags.STDERR_PIPE;
            recorder = childProcess(captureMode, PCM, flags);
            return recorder;
        }
        equal(argv[0], LAY, 'Installed Lay binary path');
        switch (argv[1]) {
        case '--voice-status':
            equal(argv.length, 2, 'Status argument count');
            if (modelReply === 'missing')
                assert(recorder.get_if_signaled(), 'Reopening waits for the former recorder to exit');
            return childProcess('output', modelReply, flags);
        case '--voice-setup':
            equal(argv.length, 2, 'Setup argument count');
            return setupFails
                ? childProcess('error', 'Сеть недоступна.', flags)
                : childProcess('output', '', flags);
        case '--voice-stream':
            equal(argv.length, 3, 'Recognition argument count');
            equal(argv[2], expectedLanguage, 'Selected recognition language');
            recognizer = childProcess(streamMode, `${captureMode === 'limit' ? 'limit' : PCM}:Синтетический текст.`, flags);
            return recognizer;
        default:
            throw new Error(`Unexpected subprocess: ${argv.join(' ')}`);
        }
    };
    const count = argument => calls.filter(argv => argv.includes(argument)).length;
    const dialog = manageDictationWindow(app, makeChild);
    const window = dialog.open();
    const start = control(window, 'start');
    const stop = control(window, 'stop');
    const cancel = control(window, 'cancel');
    const model = control(window, 'model');
    const language = control(window, 'language');
    const status = control(window, 'status');
    const editor = control(window, 'text');
    const copy = control(window, 'copy');
    const buffer = editor.get_buffer();
    assert(window.get_visible(), 'Window should open');
    assert(dialog.open() === window, 'Opening while visible should reuse the window');
    await until(() => model.sensitive, 'Model status did not finish');
    equal(count('--voice-status'), 1, 'Initial status checks');
    equal(count('--voice-setup'), 0, 'Initial automatic downloads');
    assert(status.label.includes('повреждена'), 'Damaged model should explain the repair');
    assert(!start.sensitive && !stop.sensitive && !copy.sensitive, 'Initial control sensitivity');
    equal(language.selected, 0, 'Default recognition language');
    equal(language.model.get_n_items(), 3, 'Supported language count');
    equal(language.model.get_string(2), 'Українська', 'Ukrainian language label');
    assert(model.label.includes('33,70 МиБ'), 'Download size should be visible before setup');

    model.emit('clicked');
    await until(() => model.sensitive, 'Failed setup did not finish');
    assert(status.label.includes('Сеть недоступна.'), 'Model download error should be visible');
    assert(!start.sensitive, 'A failed download cannot unlock recording');
    setupFails = false;
    model.emit('clicked');
    await until(() => start.sensitive, 'Successful setup did not unlock recording');
    equal(count('--voice-setup'), 2, 'Explicit download attempts');

    start.emit('clicked');
    await until(() => start.sensitive, 'Missing microphone did not release recording controls');
    assert(status.label.includes('микрофон'), 'Missing microphone should display an actionable error');
    equal(count('--voice-stream'), 0, 'Recognition after missing microphone');

    captureMode = 'partial-error';
    start.emit('clicked');
    await until(() => start.sensitive, 'Unexpected recorder failure was ignored');
    equal(count('--voice-stream'), 0, 'Partial audio on an unsolicited failure');

    captureMode = 'overflow';
    start.emit('clicked');
    await until(() => start.sensitive, 'Oversized recording did not finish');
    assert(status.label.includes('предел'), 'Oversized capture should be rejected');
    equal(count('--voice-stream'), 0, 'Recognition after oversized recording');

    captureMode = 'hold-pcm';
    language.selected = 2;
    expectedLanguage = 'uk';
    start.emit('clicked');
    await until(() => stop.sensitive, 'Recorder did not start');
    await captureReady(recorder);
    const attempts = count('pw-record');
    start.emit('clicked');
    equal(count('pw-record'), attempts, 'No concurrent recorder on repeated Start');
    assert(stop.sensitive && cancel.sensitive, 'Active recording controls');
    stop.emit('clicked');
    await until(() => start.sensitive, 'Stopped recording did not finish recognition');
    equal(recorder.get_exit_status(), STOP_CODE, 'Stop should deliver SIGINT');
    equal(count('--voice-stream'), 1, 'Recognized stopped recording once');
    equal(buffer.text, 'Синтетический текст.', 'Successful transcription');
    assert(editor.editable && copy.sensitive, 'Transcription should be editable and available to copy');
    equal(await clipboard.read_text_async(null), 'До диктовки', 'No implicit copy');
    buffer.set_text('Исправленный текст.', -1);
    copy.emit('clicked');
    equal(await clipboard.read_text_async(null), buffer.text, 'Copy uses the edited transcript');

    language.selected = 1;
    expectedLanguage = 'en';
    captureMode = 'pcm';
    streamMode = 'silent';
    start.emit('clicked');
    await until(() => start.sensitive, 'Empty recognition did not finish');
    equal(count('--voice-stream'), 2, 'Recognition attempts after repeat');
    equal(status.label, 'Речь не распознана.', 'Empty recognition status');
    equal(buffer.text, 'Исправленный текст.', 'Edited text after empty recognition');

    captureMode = 'hold-pcm';
    start.emit('clicked');
    await until(() => stop.sensitive, 'Recorder did not start');
    await captureReady(recorder);
    cancel.emit('clicked');
    await until(() => start.sensitive, 'Capture cancel did not finish');
    assert(recorder.get_if_signaled() && recorder.get_term_sig() === 9, 'Capture cancel should stop child');
    equal(count('--voice-stream'), 2, 'Recognition after capture cancel');
    equal(status.label, 'Отменено.', 'Capture cancel status');
    equal(buffer.text, 'Исправленный текст.', 'Edited text after capture cancel');

    captureMode = 'pcm';
    streamMode = 'hold-transcribe';
    language.selected = 0;
    expectedLanguage = 'ru';
    start.emit('clicked');
    await until(() => count('--voice-stream') === 3, 'Recognition on repeat did not start');
    assert(cancel.sensitive && !stop.sensitive, 'Recognition controls');
    cancel.emit('clicked');
    await until(() => start.sensitive, 'Recognition cancel did not finish');
    assert(recognizer.get_if_signaled() && recognizer.get_term_sig() === 9,
        'Recognition cancel should stop child');
    equal(status.label, 'Отменено.', 'Recognition cancel status');
    equal(buffer.text, 'Исправленный текст.', 'Edited text after recognition cancel');

    captureMode = 'limit';
    streamMode = 'transcribe';
    start.emit('clicked');
    await until(() => start.sensitive, 'Full recording did not finish');
    equal(count('--voice-stream'), 4, 'Recognition at the exact PipeWire sample limit');
    equal(buffer.text, 'Синтетический текст.', 'Full recording');

    captureMode = 'hold-pcm';
    start.emit('clicked');
    await until(() => stop.sensitive, 'Recorder did not start');
    await captureReady(recorder);
    modelReply = 'missing';
    window.close();
    dialog.open();
    assert(!window.get_visible(), 'Closing during recording should hide the window');
    equal(count('--voice-status'), 1, 'No status check before the old recorder exits');
    await recorder.wait_async(null);
    assert(recorder.get_if_signaled() && recorder.get_term_sig() === 9,
        'Closing during recording should stop child');
    equal(count('--voice-stream'), 4, 'Recognition after closing the window');

    let reopened;
    await until(() => {
        reopened = app.get_windows().find(item => item !== window);
        return reopened?.get_visible();
    }, 'Reopening during close did not present a new window');
    await until(() => control(reopened, 'model').sensitive, 'Reopened model status did not finish');
    assert(control(reopened, 'status').label.includes('нужна модель'), 'Missing model explanation');
    equal(count('--voice-setup'), 2, 'Opening a window does not download the missing model');
    assert(!control(reopened, 'start').sensitive, 'Missing model should keep recording disabled');
    reopened.close();

    modelReply = 'ready';
    const lastWindow = dialog.open();
    const lastStart = control(lastWindow, 'start');
    await until(() => lastStart.sensitive, 'Last recording did not become available');
    lastStart.emit('clicked');
    await until(() => control(lastWindow, 'stop').sensitive, 'Recorder did not start');
    await captureReady(recorder);
    dialog.close();
    dialog.open();
    await recorder.wait_async(null);
    assert(recorder.get_if_signaled() && recorder.get_term_sig() === 9,
        'Application shutdown should stop child');
    await until(() => app.get_windows().length === 0, 'Application shutdown left an open window');
    equal(count('--voice-stream'), 4, 'Recognition after application shutdown');
}

const app = new Adw.Application({flags: Gio.ApplicationFlags.NON_UNIQUE});
let failure;
app.connect('activate', () => {
    app.hold();
    const watchdog = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 20, () => {
        failure = new Error('Dictation UI test timed out');
        for (const child of children)
            child.force_exit();
        app.quit();
        return GLib.SOURCE_REMOVE;
    });
    test(app).catch(error => {
        failure = error;
        for (const child of children)
            child.force_exit();
    }).finally(() => {
        GLib.Source.remove(watchdog);
        for (const window of app.get_windows())
            window.close();
        app.release();
    });
});
app.run([]);
if (failure)
    throw failure;
print('Dictation UI checks passed');
