"""Private Plasma X11 fixture from TD-172. Run only via xrdp_focus.sh.

Keep the uninterrupted eight gestures separate from the eight letter probes.
The field observer, gesture timing and IME trace must agree for each series.
"""

if not __debug__:
    raise RuntimeError("The diagnostic actor requires assertions")
import ctypes, os, subprocess, time
import math
from pathlib import Path

assert os.environ["HOME"] == "/tmp/private" and os.environ["DISPLAY"].split(".")[0] not in (":0", ":10")
assert not Path("/run/user/1000/bus").exists()
assert not Path("/home/e").exists()
assert Path("/tmp/lay-private/startwm.candidate").exists()
ru_to_key = dict(
    zip("йцукенгшщзхъфывапролджэячсмитьбюё ", "qwertyuiop[]asdfghjkl;'zxcvbnm,.` ", strict=True)
)

xlib = ctypes.CDLL("libX11.so.6")
xtest = ctypes.CDLL("libXtst.so.6")
pointer = ctypes.c_void_p
xlib.XOpenDisplay.argtypes = [ctypes.c_char_p]
xlib.XOpenDisplay.restype = pointer
xlib.XCloseDisplay.argtypes = [pointer]
xlib.XSync.argtypes = [pointer, ctypes.c_int]
xlib.XkbLockGroup.argtypes = [pointer, ctypes.c_uint, ctypes.c_uint]
xlib.XKeysymToKeycode.argtypes = [pointer, ctypes.c_ulong]
xlib.XKeysymToKeycode.restype = ctypes.c_ubyte
xtest.XTestFakeKeyEvent.argtypes = [pointer, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
display = xlib.XOpenDisplay(None)
assert display

xi = ctypes.CDLL("libXi.so.6")
xi.XOpenDevice.argtypes = [pointer, ctypes.c_ulong]
xi.XOpenDevice.restype = pointer
xtest.XTestFakeDeviceKeyEvent.argtypes = [
    pointer,
    pointer,
    ctypes.c_uint,
    ctypes.c_int,
    pointer,
    ctypes.c_int,
    ctypes.c_ulong,
]
devId = int(subprocess.check_output(["xinput", "list", "--id-only", "xrdpKeyboard"]).strip())
assert devId > 1 and os.environ["DISPLAY"] == ":98"
dev = xi.XOpenDevice(display, devId)
assert dev


def fake(d, k, down, z):
    return xtest.XTestFakeDeviceKeyEvent(d, dev, k, down, None, 0, z)


print("RDPSRC", devId, flush=True)
rawlog = open("/tmp/tabrawlog", "w+")
xiobs = subprocess.Popen(["stdbuf", "-oL", "xinput", "test-xi2", "--root"], stdout=rawlog, text=True)


def cmd(*args):
    return subprocess.check_output(args, timeout=2, text=True, stderr=subprocess.DEVNULL).strip()


def wait(f, deadline=6):
    stop = time.monotonic() + deadline
    while time.monotonic() < stop:
        try:
            if f():
                return
        except subprocess.CalledProcessError:
            pass
        time.sleep(0.025)
    raise RuntimeError("Owned test window or line did not arrive")


import json, shutil, hashlib

client = os.environ["QA_TERM"]
assert client in ("firefox", "chrome")
base = Path("/tmp/lay-private/fields")
fixture = Path("/tmp/private/fields")
fixture.mkdir()
for name in ["browser_ime_cases.js", "firefox_double_shift.js", "firefox_double_shift.html"]:
    shutil.copyfile(base / name, fixture / name)
page = fixture / "firefox_double_shift.html"
print("LAY SCOPED", client, hashlib.sha256(page.read_bytes()).hexdigest(), flush=True)

import ast, types, queue, threading, functools, http.server, gi

gi.require_version("Gdk", "3.0")
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

mode = "normal"


def mode_read():
    return [cmd("qdbus6", "org.kde.keyboard", "/Layouts", "getLayout"), cmd("ibus", "engine")]


manifest = [("text", "probe-eight", "active"), ("text", "rapid-eight", "active")]
scenario = os.environ.get("QA_CASE")
if scenario == "firefox-email-space":
    assert client == "firefox"
    manifest = [("email", "rapid-eight", "space")]
elif scenario:
    case, field, typo, turns = scenario.split(":")
    assert case == "DS04" and field in ("textarea", "rich")
    assert typo in ("првиет", "привт") and turns in ("1", "2")
    manifest = [(field, case, typo)]
a = types.SimpleNamespace(only=None, observe_wire=False, output=Path("/tmp/private/out"), browser=client)
a.output.mkdir()
rows = []
held = set()
logs = []
result = dict(rows=rows)
_native_pid = _native_field = _native_app = _a11y = None


def identity():
    out = {}
    for name in ["lay-ibus-engine", "lay-daemon"]:
        ps = cmd("pgrep", "-x", name).splitlines()
        assert len(ps) == 1
        exe = Path("/proc/" + ps[0] + "/exe")
        assert exe.samefile(Path.home() / ".local/bin" / name)
        out[name] = (ps[0], exe.stat().st_ino, Path("/proc/" + ps[0] + "/stat").read_text().split()[21])
    return out


launchid = identity()
import hashlib


def pin_release():
    digests = {}
    for name, (pid, *_) in launchid.items():
        digest = hashlib.sha256(Path("/proc/" + pid + "/exe").read_bytes()).hexdigest()
        assert digest == hashlib.sha256((Path("/tmp/lay-private/compiled") / name).read_bytes()).hexdigest()
        digests[name] = digest
    print("PIN173", json.dumps(digests), flush=True)


pin_release()


def assert_runtime():
    if identity() != launchid:
        raise RuntimeChanged("runtime changed")


requests = queue.Queue()
responses = queue.Queue()
SNAP = """
const id=arguments[0];let e=document.getElementById(id),x=0,y=0;
if(id.startsWith('iframe-')){const r=e.getBoundingClientRect();x=r.x;y=r.y;e=e.contentDocument.getElementById('field');}
const r=e.getBoundingClientRect(),d=e.ownerDocument,s=d.getSelection();
const rawText=('value'in e?e.value:e.textContent);const rich=e.isContentEditable;let caret=('selectionStart'in e?e.selectionStart:null);if(rich&&s.focusNode&&e.contains(s.focusNode)){const range=d.createRange();range.selectNodeContents(e);range.setEnd(s.focusNode,s.focusOffset);caret=range.toString().length;}
return {text:rich?rawText.replace(/\u00a0/g,' '):rawText,raw_text:rawText,rich,selection:rich?!s.isCollapsed:(e.selectionStart!==e.selectionEnd),focused:d.activeElement===e&&document.hasFocus(),
 caret,
 rendered_text:arguments[2]&&rich?e.innerText:null,dom_html:arguments[2]&&rich?e.innerHTML:null,
 rect:{x:x+r.x+r.width/2,y:y+r.y+r.height/2},
 screen:%s,
 geometry:{screenX:window.screenX,screenY:window.screenY,outerWidth:window.outerWidth,outerHeight:window.outerHeight,innerWidth:window.innerWidth,innerHeight:window.innerHeight,dpr:window.devicePixelRatio,scrollY:window.scrollY,viewport:window.visualViewport?{x:visualViewport.offsetLeft,y:visualViewport.offsetTop,scale:visualViewport.scale}:null},
 events:(arguments[1]?(window.__layNativeEvents||[]):[]),now:performance.now()};
""" % (
    "{x:window.mozInnerScreenX,y:window.mozInnerScreenY}"
    if client == "firefox"
    else (
        "{x:window.pointerOrigin?window.pointerOrigin[0]:window.screenX+(window.outerWidth-window.innerWidth)/2,"
        "y:window.pointerOrigin?window.pointerOrigin[1]:window.screenY+window.outerHeight-window.innerHeight}"
    )
)

with page.open("a") as out:
    out.write("""<script>
window.addEventListener('load',async()=>{
 document.title="Lay field QA";
 window.addEventListener("pointermove",e=>{window.pointerOrigin=[e.screenX-e.clientX,e.screenY-e.clientY];},true)
 function snapshot(){
""" + SNAP + """}
 window.__layNativeEvents=[];
for(const card of document.querySelectorAll('[data-field]')){let id=card.dataset.field,e=document.getElementById(id);if(id.startsWith('iframe-'))e=e.contentDocument.getElementById('field');
for(const kind of ['input','compositionend','keyup'])e.addEventListener(kind,event=>{window.__layNativeEvents.push({id,kind,key:event.key||null,t:performance.now(),raw_text:'value'in e?e.value:e.textContent,text:e.isContentEditable?e.textContent.replace(/\u00a0/g,' '):e.value});if(window.__layNativeEvents.length>50000)window.__layNativeEvents.shift();});}

 while(true){
  let q=await (await fetch("/next",{cache:'no-store'})).json();
  let ret;
  try{
   if(q.scroll){document.getElementById(q.id).scrollIntoView({block:'center',behavior:'instant'});ret={scrolled:true}}
   else ret=snapshot(q.id,q.events,q.rich);
  }catch(e){ret={failed:String(e)}}
  await fetch("/obs",{method:'POST',body:JSON.stringify([q.num,ret])})
 }
});
</script>""")


class Probe(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path != "/next":
            return super().do_GET()
        request = requests.get()
        body = json.dumps(request).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        if self.path != "/obs" or int(self.headers["Content-Length"]) > 4194304:
            self.send_error(400)
            return
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.send_response(204)
        self.end_headers()
        responses.put(data)


httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Probe, directory=str(fixture)))
threading.Thread(target=httpd.serve_forever, daemon=True).start()


def js(f, field, events=False, rich=False):
    n = time.monotonic_ns() // 1000
    scroll = "scrollIntoView" in f
    requests.put(dict(id=field, events=events, rich=rich, num=n, scroll=scroll))
    seq, data = responses.get(timeout=8)
    assert seq == n and not data.get("failed"), str(data)[:200]
    if client == "firefox" and not scroll:
        origin = data.get("screen")
        if not isinstance(origin, dict) or any(
            type(value) not in (int, float) or not math.isfinite(value)
            for value in (origin.get("x"), origin.get("y"))
        ):
            raise ObservationBlocked("Firefox inner screen origin unavailable")
    return data


def screen_point(s):
    origin, rect = s["screen"], s["rect"]
    scale = s["geometry"]["dpr"]
    return (round((origin["x"] + rect["x"]) * scale), round((origin["y"] + rect["y"]) * scale))


url = "http://127.0.0.1:" + str(httpd.server_port) + "/" + page.name + "?browser=" + client
prof = Path.home() / (client + "-qa")
prof.mkdir()
if client == "firefox":
    (prof / "user.js").write_text(
        'user_pref("browser.shell.checkDefaultBrowser",false);\nuser_pref("browser.aboutwelcome.enabled",false);\nuser_pref("browser.startup.firstrunSkipsHomepage",true);\nuser_pref("browser.tabs.warnOnClose",false);\n'
    )
    with (prof / "user.js").open("a") as f:
        for key, v in [
            ("dom.ipc.processPrelaunch.enabled", False),
            ("dom.ipc.processCount", 1),
            ("dom.ipc.processCount.webIsolated", 1),
            ("browser.newtabpage.enabled", False),
        ]:
            f.write(f"user_pref({json.dumps(key)}, {json.dumps(v)});\n")
    launcher = ["/snap/firefox/current/usr/lib/firefox/firefox", "--no-remote", "--profile", str(prof), url]
else:
    launcher = [
        "/opt/google/chrome/google-chrome",
        "--user-data-dir=" + str(prof),
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-background-networking",
        "--disable-sync",
        "--password-store=basic",
        url,
    ]

print(
    "LAY IME SHA",
    hashlib.sha256((Path.home() / ".local/bin/lay-ibus-engine").read_bytes()).hexdigest(),
    flush=True,
)
ses = Gio.bus_get_sync(Gio.BusType.SESSION, None)
for prop in ["IsEnabled", "ScreenReaderEnabled"]:
    ses.call_sync(
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.freedesktop.DBus.Properties",
        "Set",
        GLib.Variant("(ssv)", ("org.a11y.Status", prop, GLib.Variant("b", True))),
        None,
        0,
        500,
        None,
    )
launch_start = time.monotonic()
process = subprocess.Popen(["taskset", "-c", "0-3", *launcher], env=dict(os.environ, LP_NUM_THREADS="2"))


class ObservationBlocked(RuntimeError):
    pass


class RuntimeChanged(RuntimeError):
    pass


class PendingObservation(ObservationBlocked):
    pass


class PendingEmailObservation(PendingObservation):
    pass


def native_call(owner, path, interface, method, signature=None, args=()):
    return _a11y.call_sync(
        owner,
        path,
        interface,
        method,
        GLib.Variant(signature, args) if signature else None,
        None,
        Gio.DBusCallFlags.NONE,
        200,
        None,
    ).unpack()


def native_property(name):
    v = native_call(
        *_native_field, "org.freedesktop.DBus.Properties", "Get", "(ss)", ("org.a11y.atspi.Text", name)
    )[0]
    return v.unpack() if hasattr(v, "unpack") else v


def native_states():
    bits = native_call(*_native_field, "org.a11y.atspi.Accessible", "GetState")[0]

    def has(n):
        return len(bits) > n // 32 and bool(bits[n // 32] & (1 << (n % 32)))

    return dict(
        focused=has(12),
        editable=has(7),
        showing=has(int(Atspi.StateType.SHOWING)),
        defunct=has(6),
        stale=has(27),
        readonly=has(43),
    )


def projected_mail_value(native, dom, *, field_name=None):
    observed_field = field if field_name is None else field_name
    return (observed_field == "email" and isinstance(dom, str) and dom != ""
            and not dom[-1].isspace() and native == dom + " ")


def snapshot(include_events=False):
    s = js(SNAP, field, include_events)
    if s["caret"] is None:
        native_field = _native_field
        email = field == "email"
        if native_field is None:
            raise ObservationBlocked("native caret observer unavailable")
        if email and not s["focused"]:
            raise ObservationBlocked("DOM email field lost focus")
        if not native_states()["focused"]:
            raise ObservationBlocked("native field lost focus")
        raw = native_call(*native_field, "org.a11y.atspi.Text", "GetText", "(ii)", (0, -1))[0]
        after = js(SNAP, field, include_events)
        straddled = s["raw_text"] != after["raw_text"] or (
            raw != after["raw_text"] and not projected_mail_value(raw, after["raw_text"])
        )
        if straddled and not email:
            raise PendingObservation("DOM/native observations straddle a client update")
        if email:
            if not after["focused"]:
                raise ObservationBlocked("DOM email field lost focus")
            if field != "email" or _native_field != native_field:
                raise ObservationBlocked("native email field changed")
            count = native_property("CharacterCount")
        caret = native_property("CaretOffset")
        selection = native_call(*native_field, "org.a11y.atspi.Text", "GetNSelections")[0] != 0
        if email:
            if field != "email" or _native_field != native_field:
                raise ObservationBlocked("native email field changed")
            if not native_states()["focused"]:
                raise ObservationBlocked("native email field lost focus")
            if straddled:
                raise PendingEmailObservation("DOM/native observations straddle a client update")
            if count != len(raw):
                raise PendingEmailObservation("email native count changed")
            after.update(natural=raw)
        after.update(caret=caret, selection=selection, caret_observer="owned native AT-SPI field")
        s = after
    return s


def native_prepare():
    global _a11y, _a11y_address, _native_app, _native_pid, _native_field
    if _a11y is None:
        address = ast.literal_eval(
            subprocess.check_output(
                [
                    "gdbus",
                    "call",
                    "--session",
                    "--dest",
                    "org.a11y.Bus",
                    "--object-path",
                    "/org/a11y/bus",
                    "--method",
                    "org.a11y.Bus.GetAddress",
                ],
                text=True,
                timeout=5,
            )
        )[0]
        _a11y_address = address
        _a11y = Gio.DBusConnection.new_for_address_sync(
            address,
            Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
            None,
            None,
        )
    if _native_pid != pid:
        apps = native_call(
            "org.a11y.atspi.Registry",
            "/org/a11y/atspi/accessible/root",
            "org.a11y.atspi.Accessible",
            "GetChildren",
        )[0]
        if len(apps) > 128:
            raise ObservationBlocked("native application budget exceeded")
        matches = []
        for owner, path in apps:
            if native_call(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "GetConnectionUnixProcessID",
                "(s)",
                (owner,),
            )[0] == int(pid):
                matches.append((owner, path))
        if len(matches) != 1:
            raise ObservationBlocked("owned native application unavailable or ambiguous")
        _native_app = matches[0]
        _native_pid = pid
        # Same real application request as the production observer activates Chromium AT-SPI.
        attributes = native_call(*_native_app, "org.a11y.atspi.Accessible", "GetAttributes")[0]
        result.setdefault("native_activation", []).append(dict(pid=pid, attribute_keys=sorted(attributes)))
    deadline = time.monotonic() + 0.75
    stable = None
    stable_identity = None
    last_reason = "not observed"
    while time.monotonic() < deadline:
        try:
            # Reuse the production observer's existing focused AND editable match.
            rule = ([(1 << 7) | (1 << 12)], 1, {}, 1, [], 1, [], 1, False)
            found = native_call(
                *_native_app,
                "org.a11y.atspi.Collection",
                "GetMatches",
                "((aiia{ss}iaiiasib)uib)",
                (rule, 1, 2, True),
            )[0]
            if len(found) != 1:
                raise ObservationBlocked("focused candidates=" + str(len(found)))
            if found[0][0] != _native_app[0]:
                raise ObservationBlocked("native field peer changed")
            _native_field = tuple(found[0])
            state = native_states()
            dom = js(SNAP, field)
            if (
                not (state["focused"] and state["editable"] and state["showing"])
                or state["defunct"]
                or state["stale"]
                or state["readonly"]
            ):
                raise ObservationBlocked("native focus/showing/state=" + str(state))
            if not dom["focused"]:
                raise ObservationBlocked("DOM field not focused")
            native_text = native_call(*_native_field, "org.a11y.atspi.Text", "GetText", "(ii)", (0, -1))[0]
            comparison = "raw"
            if projected_mail_value(native_text, dom["raw_text"]):
                if (
                    native_property("CharacterCount") != len(native_text)
                    or native_property("CaretOffset") != len(native_text)
                    or native_call(*_native_field, "org.a11y.atspi.Text", "GetNSelections")[0] != 0
                ):
                    raise ObservationBlocked("unconfirmed native email separator")
                result.setdefault("email_split", []).append(dict(native=native_text, dom=dom["raw_text"]))
            elif native_text != dom["raw_text"]:
                rendered = js(SNAP, field, False, True) if dom["rich"] else dom
                if not rendered.get("focused") or native_text != rendered.get("rendered_text"):
                    raise ObservationBlocked(
                        "native/DOM text disagreement: "
                        + json.dumps(
                            dict(
                                native=native_text,
                                dom=dom["raw_text"],
                                rendered=rendered.get("rendered_text"),
                                html=rendered.get("dom_html"),
                            ),
                            ensure_ascii=False,
                        )
                    )
                dom = rendered
                comparison = "rendered"
                result.setdefault("rendered_native_agreement", []).append(
                    dict(
                        field=field,
                        native=native_text,
                        raw=dom["raw_text"],
                        rendered=dom["rendered_text"],
                        html=dom["dom_html"],
                    )
                )
            rect = native_call(*_native_field, "org.a11y.atspi.Component", "GetExtents", "(u)", (0,))[0]
            cx, cy = screen_point(dom)
            if not (rect[0] <= cx < rect[0] + rect[2] and rect[1] <= cy < rect[1] + rect[3]):
                raise ObservationBlocked("native field geometry does not contain owned DOM target")
            if subprocess.check_output(["xdotool", "getactivewindow"], text=True).strip() != xid:
                raise ObservationBlocked("owned window not foreground")
            if stable is None or stable_identity != _native_field:
                stable = time.monotonic()
                stable_identity = _native_field
            if time.monotonic() - stable >= 0.1:
                return dict(
                    application_pid=int(pid),
                    owner=_native_field[0],
                    path=_native_field[1],
                    rect=rect,
                    showing=True,
                    focused=True,
                    stable_ms=(time.monotonic() - stable) * 1000,
                    setup_budget_ms=750,
                    observer="production private a11y bus; exact native field text and screen geometry",
                )
        except Exception as error:
            stable = None
            stable_identity = None
            last_reason = str(error)
        time.sleep(0.02)
    raise ObservationBlocked("native setup750ms: " + last_reason)


def compact_snapshot():
    s = snapshot()
    s.pop("events", None)
    return s


def focus():
    active = subprocess.check_output(["xdotool", "getactivewindow"], text=True).strip()
    assert active == xid, dict(wrong_window=active, owned=xid)
    state = js(SNAP, field)
    assert state["focused"], state
    if state["caret"] is None and _native_field is not None and not native_states()["focused"]:
        raise ObservationBlocked("native field lost focus")
    return state


def send(key, down):
    code = xlib.XKeysymToKeycode(display, key)
    assert code and dev
    assert fake(display, code, int(down), 0)
    xlib.XSync(display, 0)
    if down:
        held.add(key)
    else:
        held.discard(key)


def keyval(ch):
    return ord(ru_to_key.get(ch, ch))


def physical_keycode(code):
    focus()
    assert code == 52 and xlib.XKeysymToKeycode(display, ord("z")) == 52
    tap(ord("z"))


def tap(key, hold=0.028, gap=0.036):
    send(key, True)
    time.sleep(hold)
    send(key, False)
    released = time.monotonic()
    time.sleep(gap)
    return released


def type_text(text):
    focus()
    released = None
    gpin("typing")
    gr = []
    for ch in text:
        gr.append(groups())
        released = tap(keyval(ch))
    print("GROUP KEYS", len(rows), gr, flush=True)
    return released


def target(text, timeout=2, settle=0.10):
    end = time.monotonic() + timeout
    matched = None
    s = None
    pending = None
    while time.monotonic() < end:
        try:
            s = snapshot()
            pending = None
        except PendingObservation as error:
            if matched is not None:
                raise PendingObservation(
                    "native observation unavailable after first target match"
                ) from error
            pending = error
            time.sleep(0.006)
            continue
        if (
            s.get("natural", s["text"]) == text
            and not s["selection"]
            and (s["caret"] is None or s["caret"] == len(s.get("natural", s["raw_text"])))
        ):
            if time.monotonic() >= end:
                raise PendingObservation("native snapshot exceeded original target deadline")
            if matched is None:
                matched = time.monotonic()
            if time.monotonic() - matched >= settle:
                focus()
                if "natural" in s:
                    rows[-1].setdefault("native_email_targets", []).append(
                        dict(
                            expected=text,
                            native=s["natural"],
                            dom=s["raw_text"],
                            caret=s["caret"],
                            selection=s["selection"],
                            focused=s["focused"],
                        )
                    )
                return matched
        elif matched is not None:
            state = dict(s)
            state.pop("events", None)
            raise AssertionError(dict(late_mutation=text, state=state))
        time.sleep(0.006)
    if s is None or pending is not None:
        raise PendingObservation(
            "no consistent native caret observation within the original target deadline"
        ) from pending
    state = dict(s)
    state.pop("events", None)
    rows[-1].update(expected=text, observed_at_failure=state)
    raise AssertionError(dict(expected=text, actual=state))


xlib.XkbGetState.argtypes = [pointer, ctypes.c_uint, ctypes.c_void_p]


def groups():
    vals = []
    for devnr in [256, 3, devId]:
        state = ctypes.create_string_buffer(48)
        assert xlib.XkbGetState(display, devnr, ctypes.byref(state)) == 0
        vals.append(int.from_bytes(state.raw[:1], "little"))
    return vals


def gpin(when):
    status = [cmd("qdbus6", "org.kde.keyboard", "/Layouts", "getLayout"), cmd("ibus", "engine"), groups()]
    print("GROUP", when, len(rows), status, flush=True)
    return status


def layout(ru=True):
    # Fixture preparation through ordinary user source controls, never an IME route override.
    time.sleep(0.15)
    query = [
        "gdbus",
        "call",
        "--session",
        "--dest",
        "org.kde.keyboard",
        "--object-path",
        "/Layouts",
        "--method",
    ]
    mapping = ast.literal_eval(
        subprocess.check_output(query + ["org.kde.KeyboardLayouts.getLayoutsList"], text=True, timeout=3)
    )[0]
    names = [x[0] for x in mapping]
    if names.count("us") != 1 or names.count("ru") != 1:
        raise ObservationBlocked("actual KDE keyboard map lacks unique us/ru: " + repr(names))
    index = names.index("ru" if ru else "us")
    r = subprocess.run(
        query + ["org.kde.KeyboardLayouts.setLayout", str(index)], capture_output=True, text=True, timeout=3
    )
    assert not r.returncode and "(true,)" in r.stdout, r.stderr
    time.sleep(0.30)
    if cmd("ibus", "engine") != ("lay-ime-ru" if ru else "lay-ime-us"):
        raise ObservationBlocked("unconfirmed setup engine")
    actual = ast.literal_eval(
        subprocess.check_output(query + ["org.kde.KeyboardLayouts.getLayoutsList"], text=True, timeout=3)
    )[0]
    group = ast.literal_eval(
        subprocess.check_output(
            query + ["org.kde.KeyboardLayouts.getLayout"], text=True, timeout=3
        ).replace("uint32 ", "")
    )[0]
    if actual != mapping or group != index:
        raise ObservationBlocked("actual KDE keyboard map/group changed during source preparation")
    gpin("layout")
    result.setdefault("layout_preflight", []).append(
        dict(names=names, target_index=index, observed_index=group)
    )


def clear():
    current = focus()
    if current["raw_text"] != "" or current["selection"] or current["caret"] not in (0, None):
        send(0xFFE3, True)
        tap(ord("a"))
        send(0xFFE3, False)
        tap(0xFF08)
        target("")
    try:
        rows[-1]["native_ready_after_clear"] = native_prepare()
    except Exception as error:
        raise ObservationBlocked("post-clear native setup: " + str(error)) from error


def double_shift(starts=None, scheduled=None):
    focus()
    if scheduled is not None:
        remaining = scheduled - time.monotonic()
        if remaining <= 0:
            raise ObservationBlocked("focus check exceeded the gesture gap")
        time.sleep(remaining)
    if starts is not None:
        starts.append(time.monotonic())
        if scheduled is not None and starts[-1] > scheduled + 0.001:
            raise ObservationBlocked("gesture missed its scheduled start")
    tap(0xFFE1, 0.045, 0.07)
    return tap(0xFFE1, 0.045)


def decoder(text, ru):
    query = [
        "gdbus",
        "call",
        "--session",
        "--dest",
        "org.kde.keyboard",
        "--object-path",
        "/Layouts",
        "--method",
    ]
    names = [
        x[0]
        for x in ast.literal_eval(
            subprocess.check_output(
                query + ["org.kde.KeyboardLayouts.getLayoutsList"], text=True, timeout=3
            )
        )[0]
    ]
    group = ast.literal_eval(
        subprocess.check_output(
            query + ["org.kde.KeyboardLayouts.getLayout"], text=True, timeout=3
        ).replace("uint32 ", "")
    )[0]
    rows[-1].setdefault("before_probe", []).append([names, group])
    physical_keycode(52)
    target(text + ("я" if ru else "z"))
    tap(0xFF08)
    target(text)
    rows[-1].setdefault("decoder_probes", []).append(
        dict(
            x11_keycode=52,
            ibus_keycode=44,
            expected="я" if ru else "z",
            kde_layout_list=names,
            kde_group=group,
            status="PASS",
        )
    )


def prepare(name):
    global field
    field = name
    js("document.getElementById(arguments[0]).scrollIntoView({block:'center',behavior:'instant'});", field)
    # Observe layout stabilization before one native click. Never focus via DOM.
    deadline = time.monotonic() + 0.5
    previous = None
    stable = None
    while time.monotonic() < deadline:
        s = js(SNAP, field)
        pin = json.dumps([s["rect"], s["screen"], s["geometry"]], sort_keys=True)
        if pin == previous:
            if stable is None:
                stable = time.monotonic()
            if time.monotonic() - stable >= 0.06:
                break
        else:
            stable = None
        previous = pin
        time.sleep(0.015)
    else:
        raise AssertionError("fixture geometry did not stabilize")
    s = js(SNAP, field)
    scale = s["geometry"]["dpr"]
    x, y = screen_point(s)
    record = {k: s[k] for k in ["rect", "screen", "geometry", "focused"]}
    record.update(
        field=name,
        css_to_rfb_scale=scale,
        click=[x, y],
        window_geometry=subprocess.check_output(
            ["xdotool", "getwindowgeometry", "--shell", xid], text=True
        ),
    )
    result.setdefault("native_focus_geometry", []).append(record)

    def capture(label):
        subprocess.run(
            ["xwd", "-root", "-silent", "-out", str(a.output / (label + "-" + field + ".png")) + ".xwd"],
            check=True,
        )

    # Give Chrome a fresh pointer sample on the private X server before reading geometry again.
    now = cmd("xdotool", "getmouselocation")
    px = round(x + 9) if "x:" + str(x) + " " in now else x
    subprocess.check_call(["xdotool", "mousemove", str(px), str(y)])
    time.sleep(0.09)
    new = js(SNAP, field)
    if new["geometry"] != s["geometry"] or new["rect"] != s["rect"]:
        raise ObservationBlocked("geometry changed before click")
    nx, ny = screen_point(new)
    print("POINT", field, [x, y], [nx, ny], new["geometry"]["innerHeight"], flush=True)
    x, y = nx, ny
    record.update(calibrated_click=[x, y], calibrated_origin=new["screen"])
    subprocess.check_call(["xdotool", "mousemove", str(x), str(y), "click", "1"])
    time.sleep(0.14)
    print(
        "CLICK",
        field,
        x,
        y,
        cmd("xdotool", "getmouselocation"),
        js(SNAP, field)["focused"],
        s["screen"],
        s["geometry"],
        flush=True,
    )
    try:
        setup = native_prepare()
        focus()
        record["status"] = "PASS"
        return setup
    except Exception:
        record["status"] = "BLOCKED"
        record["after"] = js(SNAP, field)
        capture("focus-failed")
        raise


import sys

sys.path.insert(0, "/tmp/lay-private/fields")
import browser_ime_kde_layout as observer

print("OBS172", hashlib.sha256(Path(observer.__file__).read_bytes()).hexdigest(), flush=True)
# The existing observer in release-173.../mode-proof.py supplied the time bounds
# and D-Bus parsing. Use the contract for the measured word, for every row.
import re


def verify_mode(r, events, w, t, u, observer):
    if abs(t - u) > 0.002:
        raise observer.IncompleteKdeLayout("changing clock offset")
    frames = []
    for j, l in enumerate(w):
        if not l.startswith(("signal", "method call")) or not l.endswith("member=UpdateProperty"):
            continue
        if j + 1 >= len(w):
            raise observer.IncompleteKdeLayout("truncated property")
        if w[j + 1] != 'string "InputMode"':
            continue
        if j + 3 >= len(w):
            raise observer.IncompleteKdeLayout("truncated InputMode")
        assert w[j + 2] == w[j + 3] and w[j + 2] in ('string "EN"', 'string "RU"')
        stamp = float(re.search("time=([.0-9]+)", l)[1]) - t
        device = re.search(r"interface=org\.freedesktop\.IBus\.(\w+);", l)[1]
        assert device in ("Engine", "Panel")
        frames.append((stamp, device, w[j + 2].split('"')[1]))
    states = r.get("observations", r.get("steps"))
    starts = r["gesture_starts"]
    rel = r["releases"]
    if r["name"] == "DS04":
        if not r["native_trace_complete"]:
            raise observer.IncompleteKdeLayout("incomplete correction trace")
        replies = [i for i, e in enumerate(events) if e["kind"] == "ibus_manual_toggle_rpc"]
        assert len(starts) == len(rel) == len(replies) == len(states) == int(turns)
        previous = -1
        confirmations = []
        for i in replies:
            event = events[i]
            assert event["stage"] == "complete" and event["status"] == 1 and event["target_layout_is_ru"]
            part = events[previous + 1:i]
            assert [e["status"] for e in part if e["kind"] == "ibus_auto_undo"] == ["restored_exact_original"]
            if not any(e["kind"] == "ibus_visible_postcondition" and e.get("status") == "observed" for e in part):
                raise observer.IncompleteKdeLayout("unconfirmed spelling postcondition")
            reads = [e["stage"] for e in part if e["kind"] == "ibus_firefox_spelling_return"]
            if reads:
                assert client == "firefox" and previous >= 0 and reads == ["confirmed"]
                assert len(r["word"]) == len("привет")
                confirmations.append("firefox-atspi")
            elif any(e["kind"] == "ibus_surrounding_text" for e in part):
                confirmations.append("ibus")
            elif client == "chrome" and any(e["kind"] == "ibus_native_document" for e in part):
                confirmations.append("chrome-native")
            else:
                raise observer.IncompleteKdeLayout("unpaired spelling result")
            previous = i
        (probe,) = r["decoder_probes"]
        index = probe["kde_layout_list"].index("ru")
        assert probe["status"] == "PASS" and probe["expected"] == "я" and probe["kde_group"] == index
        assert r["before_mode"] == [str(index), "lay-ime-ru"]
        assert all(s["mode"] == r["before_mode"] for s in states)
        return dict(completed=len(replies), layout="ru", confirmations=confirmations)
    n = 3 if r["name"] in ("DS15", "DS16") else 8
    assert len(states) == len(starts) == len(rel) == n
    layouts = r["before_probe"][0][0]
    assert all(names == layouts for names, group in r["before_probe"])
    assert r["before_mode"] == [str(layouts.index("ru")), "lay-ime-ru"]
    steps = []
    for i, s in enumerate(rel):
        o = states[i]
        target = "ru" if i % 2 else "us"
        assert starts[i] < s and (i + 1 == n or s < starts[i + 1])
        if r["name"] == "rapid-eight":
            end = starts[i + 1] if i + 1 < n else o["ts"]
            assert s < o["ts"] <= end
            assert r["latencies_ms"][i] + r["clock_mapping_uncertainty_ms"] < (end - s) * 1000
            matched = r["matched_targets"][i]
            text = matched["text"]
            if r["field"] == "email" and r["word"] == "space":
                native_text = matched.get("native_text")
                if not isinstance(native_text, str):
                    raise observer.IncompleteKdeLayout("missing native text for projected email gesture")
                assert projected_mail_value(native_text, text, field_name=r["field"]), (
                    "inconsistent email DOM/native projection"
                )
                text = native_text
            assert (
                o["text"] == text
                and o["focused"]
                and not o["selection"]
                and o["caret"] == len(o["text"])
            )
        elif r["name"] == "probe-eight":
            end = o.get("ts", o["at"] + 0.06)
            assert r["decoder_probes"][i]["expected"] == ("я" if target == "ru" else "z")
        else:
            end = o["ts"]
            assert o["want_ru"] == (target == "ru") and o["caret"] == len(o["text"])
        if i + 1 < n:
            assert end <= starts[i + 1]
        updates = [(actor, mode) for stamp, actor, mode in frames if s - 0.002 < stamp < end]
        steps.append(dict(target=target, group=int(o["mode"][0]), engine=o["mode"][1], updates=updates))
    assert all(
        p["status"] == "PASS"
        and p["kde_layout_list"][p["kde_group"]] == ("ru" if p["expected"] == "я" else "us")
        for p in r["decoder_probes"]
    )
    routes = observer.verify_kde_layouts(
        events,
        steps,
        initial_engine=r["before_mode"][1],
        layouts=layouts,
        complete=r["native_trace_complete"],
        after_space=r["word"] == "space",
    )
    return dict(steps=steps, routes=routes)


def capture_chunks(path, stop, parts):
    last = None
    while not stop.wait(0.18):
        try:
            now = path.stat().st_mtime_ns
            if now == last:
                continue
            data = path.read_text()
            if not data or not data.endswith("\n"):
                continue
        except (OSError, UnicodeError):
            continue
        parts.append(data)
        last = now


def trace_series(parts, marker):
    out = []
    for p in parts:
        if not marker or p.count(marker) != 1:
            return parts[-1], False
        out.append(p[p.index(marker) + len(marker) :])
        marker = "".join(p.splitlines(keepends=True)[-12:])
    return "".join(out), True


def row(mode, name, boundary, fn):
    r = dict(window=mode, field=field, name=name, word=boundary, start=time.monotonic())
    r["planned_gestures"] = int(turns) if name == "DS04" else 8
    rows.append(r)
    time.sleep(1.13)
    trace_path = Path(os.environ["LAY_IBUS_TRACE_PATH"])
    trace_anchor = (
        "".join(trace_path.read_text().splitlines(keepends=True)[-12:]) if trace_path.exists() else ""
    )
    stop = threading.Event()
    parts = []
    tap_trace = threading.Thread(target=capture_chunks, args=(trace_path, stop, parts), daemon=True)
    tap_trace.start()
    try:
        assert_runtime()
        time.sleep(0.27)
        focus_start = time.monotonic()
        try:
            r["native_setup"] = prepare(field)
        except Exception as e:
            raise ObservationBlocked("native setup: " + str(e)) from e
        finally:
            r["focus_span"] = [focus_start, time.monotonic()]
        layout(True)
        time.sleep(0.2)
        r["before_mode"] = mode_read()
        exercise_start = time.monotonic()
        try:
            fn(r)
        finally:
            r["exercise_span"] = [exercise_start, time.monotonic()]
        assert_runtime()
        r.update(status="PASS", actual=compact_snapshot())
    except RuntimeChanged as e:
        r.update(status="BLOCKED", error=str(e))
        raise
    except ObservationBlocked as e:
        r.update(status="BLOCKED", error=str(e))
    except Exception as e:
        assert_runtime()
        r.update(status="FAIL", error=str(e))
        try:
            r["actual"] = compact_snapshot()
        except Exception:
            pass
        try:
            count = native_call(*_native_field, "org.a11y.atspi.Text", "GetNSelections")[0]
            r["post_failure_native"] = dict(
                selection_count=count,
                caret=native_property("CaretOffset"),
                state=native_states(),
                selection=native_call(*_native_field, "org.a11y.atspi.Text", "GetSelection", "(i)", (0,))
                if count
                else None,
            )
        except Exception as observed:
            r["post_failure_native_error"] = str(observed)
    try:
        time.sleep(1.16)
        stop.set()
        tap_trace.join(timeout=2)
        assert not tap_trace.is_alive()
        parts.append(trace_path.read_text())
        r["segments"] = len(parts)
        payload, complete = trace_series(parts, trace_anchor)
        trace_name = (
            "row-" + str(len(rows)) + "-native-trace" + ("" if complete else "-tail-incomplete") + ".jsonl"
        )
        (a.output / trace_name).write_text(payload)
        r.update(native_trace=trace_name, native_trace_complete=complete)
        if r["status"] == "PASS":
            w = [
                l.strip()
                for l in mlog.read_text().splitlines()
                if any(
                    k in l
                    for k in (
                        "UpdateProperty",
                        "RegisterProperties",
                        "GlobalEngineChanged",
                        '"EN"',
                        '"RU"',
                        '"InputMode"',
                        "Failed",
                        "error",
                        "permission",
                        "refused",
                        "Warning",
                        "Error",
                        "Connecting",
                        "monitoring",
                    )
                )
            ]
            events = [json.loads(line) for line in payload.splitlines()]
            r["layout_readback"] = verify_mode(
                r, events, w, wire_offset, time.time() - time.monotonic(), observer
            )
            assert_runtime()
    except (OSError, observer.IncompleteKdeLayout, ValueError) as error:
        r.update(status="BLOCKED", error=repr(error))
    except Exception as error:
        r.update(status="FAIL", error=repr(error))
    r["elapsed_ms"] = (time.monotonic() - r["start"]) * 1000
    (a.output / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    print(
        json.dumps(
            {k: r.get(k) for k in ["window", "field", "name", "word", "status", "error"]},
            ensure_ascii=False,
        ),
        flush=True,
    )


def spelling_return(r, turns):
    # One clean profile per trial. Never type a decoder probe between gestures.
    def field_state(expected):
        state = compact_snapshot()
        assert state["focused"] and not state["selection"] and state["caret"] == len(expected)
        assert state["text"] == expected
        return {key: state[key] for key in ("text", "raw_text", "caret", "selection", "focused")}

    clear()
    typo, corrected = r["word"] + " ", "привет "
    type_text(r["word"])
    time.sleep(0.22)
    r["before_space"] = field_state(r["word"])
    r["phase"] = "autocorrect"
    released = tap(32)
    try:
        matched = target(corrected, timeout=1.35, settle=0.16)
        r["corrected"] = field_state(corrected)
    except AssertionError as error:
        raise ObservationBlocked(f"no initial correction: {error}") from error
    r.update(correction_ms=round(1000 * (matched - released), 2), steps=[], gesture_starts=[], releases=[])
    for i, text in enumerate([typo, corrected][:turns], 1):
        r["phase"] = f"shift{i}"
        released = double_shift(r["gesture_starts"])
        r["releases"].append(released)
        matched = target(text, timeout=1.35, settle=0.16)
        r["steps"].append(dict(field_state(text), ms=round(1000 * (matched - released), 2), mode=mode_read()))
        time.sleep(0.12)
    r["phase"] = "decoder"
    decoder(text, True)


def extra_decoder(boundary, r):
    clear()
    suffix = " " if boundary else ""
    type_text("привет" + suffix)
    target("привет" + suffix)
    r["steps"] = []
    for i in range(8):
        ru = bool(i % 2)
        wanted = ("привет" if ru else "ghbdtn") + suffix
        r.setdefault("gesture_starts", [])
        rel = double_shift(r["gesture_starts"])
        r.setdefault("releases", []).append(rel)
        end = target(wanted)
        m = mode_read()
        r["steps"].append(dict(text=wanted, at=end, ts=time.monotonic(), ms=(end - rel) * 1000, mode=m))
        decoder(wanted, ru)
        assert m[0] == str(r["before_probe"][-1][0].index("ru" if ru else "us")), m


def email_burst_snapshot(r, gesture, done):
    native_field = _native_field
    try:
        return snapshot()
    except PendingEmailObservation as error:
        if client != "firefox" or field != "email" or native_field is None:
            raise
        retry = dict(gesture=gesture, reason=str(error), retried=False)
        r.setdefault("email_snapshot_retries", []).append(retry)
        if _native_field != native_field:
            raise ObservationBlocked("native email field changed before retry") from error
        retry_at = done - 0.052
        remaining = retry_at - time.monotonic()
        if remaining > 0:
            time.sleep(remaining)
        if not retry_at <= time.monotonic() < done:
            raise ObservationBlocked("email retry outside the original gesture gap") from error
        if field != "email" or _native_field != native_field:
            raise ObservationBlocked("native email field changed before retry") from error
        retry["retried"] = True
        state = snapshot()
        if time.monotonic() > done:
            raise ObservationBlocked("email retry exceeded the original gesture gap") from error
        return state


def burst(boundary, r):
    clear()
    suffix = " " if boundary else ""
    type_text("привет" + suffix)
    target("привет" + suffix)
    start = snapshot()
    releases = []
    starts = []
    r.update(gesture_starts=starts, releases=releases)
    for n in range(8):
        # Include the next focus check in the fixed gap. No waiting for text.
        scheduled = releases[-1] + 0.036 + 0.120 if releases else None
        releases.append(double_shift(starts, scheduled))
        done = releases[-1] + 0.036 + 0.120
        if field != "email" or not boundary:
            time.sleep(0.068)
            sample = snapshot()
            r.setdefault("observations", []).append(
                dict(
                    text=sample["raw_text"],
                    mode=mode_read(),
                    focused=sample["focused"],
                    caret=sample["caret"],
                    selection=sample["selection"],
                    ts=time.monotonic(),
                )
            )
            remaining = done - time.monotonic()
            if remaining < 0:
                raise ObservationBlocked("field capture exceeded the 120 ms gesture gap")
            if n == 7:
                time.sleep(remaining)
            continue
        # Reserve the same time for mode and focus as in the other fields.
        time.sleep(0.068)
        try:
            state = email_burst_snapshot(r, n + 1, done)
            literal = dict(
                native=state["natural"],
                dom=state["raw_text"],
                ts=time.monotonic(),
                caret=state["caret"],
                focused=state["focused"],
                selection=state["selection"],
            )
            if literal["ts"] >= done:
                raise ObservationBlocked("no time for email mode observation in the gesture gap")
            observation = dict(
                text=literal["native"],
                mode=mode_read(),
                focused=literal["focused"],
                caret=literal["caret"],
                selection=literal["selection"],
                ts=time.monotonic(),
            )
        except Exception as e:
            rows[-1].setdefault("literal_burst", []).append(dict(unconfirmed=str(e)))
        else:
            rows[-1].setdefault("literal_burst", []).append(literal)
            r.setdefault("observations", []).append(observation)
        if time.monotonic() > done:
            r["overran_sample_budget"] = True
        if n == 7:
            time.sleep(max(0, done - time.monotonic()))
    target("привет" + suffix)
    end = snapshot(include_events=True)
    events = [e for e in end["events"] if e["id"] == field and e["t"] >= start["now"]]
    expected = [("ghbdtn" if i % 2 == 0 else "привет") + suffix for i in range(8)]
    matched = []
    for e in events:
        j = len(matched)
        if j == 8:
            break
        if field == "email" and boundary:
            if e["text"] != expected[j][:-1]:
                continue
            v = r["literal_burst"][j]
            if "unconfirmed" in v:
                raise ObservationBlocked("native email gesture not observed")
            assert (
                v["focused"]
                and not v["selection"]
                and v["native"] == expected[j]
                and v["caret"] == len(expected[j])
                and v["dom"] == e["text"]
            ), v
            if j < 7:
                assert releases[j] < v["ts"] < starts[j + 1]
            matched.append(dict(e, native_text=v["native"]))
        elif e["text"] == expected[j]:
            matched.append(e)
    if r.get("overran_sample_budget"):
        raise ObservationBlocked("extra read exceeded existing fixed gesture interval")
    r.update(
        releases=releases,
        gesture_starts=starts,
        matched_targets=matched,
        cadence_ms=dict(
            hold=45, intra_shift=70, post_release=36, between_gestures=120, wait_for_target_between=False
        ),
    )
    assert len(matched) == 8, dict(expected=expected, observed=events)
    observations = r.get("observations", [])
    if len(observations) != len(expected):
        raise ObservationBlocked(f"expected {len(expected)} gesture observations, got {len(observations)}")
    # Match clocks through the two bounded DOM snapshots; all intermediate targets must precede the next gesture.
    r["timing_scope"] = "DOM event times; release mapping from post-seed performance/time anchor"
    anchor_before = time.monotonic()
    anchor_dom = snapshot()["now"]
    anchor_after = time.monotonic()
    anchor_python = (anchor_before + anchor_after) / 2
    r["latencies_ms"] = []
    late = []
    r["clock_mapping_uncertainty_ms"] = (anchor_after - anchor_before) * 500
    for i, e in enumerate(matched):
        observed = anchor_python + (e["t"] - anchor_dom) / 1000
        r["latencies_ms"].append(max(0, (observed - releases[i]) * 1000))
        if i < 7 and observed + (anchor_after - anchor_before) / 2 >= starts[i + 1]:
            late.append(dict(target=i, observed=observed, next_gesture_start=starts[i + 1]))
    decoder("привет" + suffix, True)
    assert all(
        s["text"] == expected[i]
        and s["focused"]
        and not s["selection"]
        and s["caret"] == len(expected[i])
        and s["mode"][0] == str(r["before_probe"][-1][0].index("ru" if i % 2 else "us"))
        for i, s in enumerate(observations)
    ), observations
    assert not late, dict(late_targets=late, clock_mapping_uncertainty_ms=r["clock_mapping_uncertainty_ms"])


def held_core():
    x = ctypes.CDLL("libX11.so.6")
    x.XOpenDisplay.restype = ctypes.c_void_p
    x.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x.XQueryKeymap.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    x.XCloseDisplay.argtypes = [ctypes.c_void_p]
    d = x.XOpenDisplay(None)
    assert d
    keys = (ctypes.c_ubyte * 32)()
    try:
        x.XQueryKeymap(d, keys)
        return [i for i in range(256) if keys[i // 8] & (1 << (i % 8))]
    finally:
        x.XCloseDisplay(d)


mlog = Path("/tmp/private/out/private-mode-capture")
watchbus = open(mlog, "wb")
addr = subprocess.check_output(["ibus", "address"], text=True, timeout=3).strip()
assert addr and os.environ["HOME"] == "/tmp/private"
watcher = subprocess.Popen(
    [
        "stdbuf",
        "-oL",
        "dbus-monitor",
        "--address",
        addr,
        "type='signal',interface='org.freedesktop.IBus.Engine',member='UpdateProperty'",
        "type='signal',interface='org.freedesktop.IBus.Engine',member='RegisterProperties'",
        "type='method_call',interface='org.freedesktop.IBus.Panel',member='UpdateProperty'",
        "type='signal',interface='org.freedesktop.IBus',member='GlobalEngineChanged'",
    ],
    stdout=watchbus,
    stderr=subprocess.STDOUT,
)
wire_offset = time.time() - time.monotonic()
print("WIRE-CLOCK", wire_offset, flush=True)

try:

    def mine():
        global xid, pid
        xid = cmd("xdotool", "getactivewindow")
        if "Lay field QA" not in cmd("xdotool", "getwindowname", xid):
            return False
        pid = cmd("xdotool", "getwindowpid", xid)
        return int(pid) == process.pid and Path("/proc/" + pid + "/exe").resolve().name == client

    wait(mine, 14)
    print("LAY-SPAN launch", launch_start, time.monotonic(), flush=True)
    print("LAY setup", pid, client, mode, launchid, flush=True)
    assert not held_core()
    subprocess.check_call(["xdotool", "mousemove", "120", "212"])
    time.sleep(0.12)
    subprocess.check_call(["xdotool", "mousemove", "150", "221"])
    time.sleep(0.12)
    try:
        tool = "/tmp/lay-private/desktoptool/agent-desktop"
        proc = subprocess.run([tool, "list-windows"], capture_output=True, timeout=4, text=True)
        print(
            "FIELD_OBSERVER list-windows", proc.returncode, (proc.stdout or proc.stderr)[:510], flush=True
        )
    except Exception as ex:
        print("FIELD_OBSERVER_ERROR", repr(ex), flush=True)
    for field, name, word in manifest:

        def check(r):
            if name == "DS04":
                return spelling_return(r, int(turns))
            {"probe-eight": extra_decoder, "rapid-eight": burst}[name](word == "space", r)

        row(mode, name, word, check)
        time.sleep(0.16)
        assert not held and not held_core()
        print("RESULT", json.dumps(rows[-1], ensure_ascii=False), flush=True)
        time.sleep(0.15)
finally:
    cleanup_start = time.monotonic()
    for key in held.copy():
        send(key, False)
    print("LAY END", len(rows), len(manifest), held_core(), flush=True)
    if watcher.poll() is None:
        watcher.terminate()
        watcher.wait(timeout=2)
    watchbus.close()
    print("WIRE-CLOCK-END", time.time() - time.monotonic(), watcher.returncode, flush=True)
    for line in mlog.read_text(errors="replace").splitlines():
        if any(
            k in line
            for k in (
                "UpdateProperty",
                "RegisterProperties",
                "GlobalEngineChanged",
                '"EN"',
                '"RU"',
                '"InputMode"',
                "Failed",
                "error",
                "permission",
                "refused",
                "Warning",
                "Error",
                "Connecting",
                "monitoring",
            )
        ):
            print("WIRE173", line, flush=True)
    # Keep diagnostics after all gesture timing, without changing any trial.
    import gzip, base64

    for row_num, trial in enumerate(rows, 1):
        if trial.get("native_trace"):
            details = (a.output / trial["native_trace"]).read_bytes()
            print(
                "QA-EVENTS",
                row_num,
                base64.b64encode(gzip.compress(details, compresslevel=2)).decode(),
                flush=True,
            )
    xiobs.terminate()
    xiobs.wait(timeout=2)
    rawlog.seek(0)
    output = rawlog.read()
    print(
        "RAW KEY SOURCES",
        [
            entry.split("device:")[1].splitlines()[0]
            for entry in output.split("EVENT type")
            if "RawKeyPress" in entry and "device:" in entry
        ][:25],
        flush=True,
    )
    xlib.XCloseDisplay(display)
    if process.poll() is None:
        process.terminate()
    print("LAY-SPAN cleanup", cleanup_start, time.monotonic(), flush=True)

if len(rows) != len(manifest) or any(t["status"] != "PASS" for t in rows):
    raise SystemExit(1)
