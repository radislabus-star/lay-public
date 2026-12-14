import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk?version=4.0';
import GLib from 'gi://GLib';

import {APP_ICON_NAME, CONFIG_PATH, isPlasmaDesktop, isPlasmaX11} from './tray_support.js';
import {createSettingsPage} from './settings_view.js';

function settingsId() {
    const id = 'io.github.radislabus_star.LaySettings';
    if (!isPlasmaDesktop())
        return id;

    // Multiple logins share a user bus. Reuse only this desktop's window
    // and profile, even when an older settings application owns the base ID.
    const scope = JSON.stringify([GLib.getenv('XDG_SESSION_ID'),
        GLib.getenv('WAYLAND_DISPLAY') || GLib.getenv('DISPLAY'), CONFIG_PATH]);
    return id + '.Plasma' + GLib.compute_checksum_for_string(
        GLib.ChecksumType.SHA256, scope, -1).slice(0, 20);
}

// The .desktop entry also starts this module without the Qt tray.
if (isPlasmaX11())
    Gdk.set_allowed_backends('x11');

const app = new Adw.Application({application_id: settingsId()});

let settingsWindow = null;

app.connect('activate', () => {
    if (settingsWindow) {
        settingsWindow.present();
        return;
    }

    const window = new Adw.PreferencesWindow({
        title: 'Настройки Lay',
        default_width: 640,
        default_height: 780,
    });
    window.set_icon_name(APP_ICON_NAME);
    window.add(createSettingsPage());
    window.connect('close-request', () => {
        settingsWindow = null;
        return false;
    });
    window.set_application(app);
    settingsWindow = window;
    window.present();
});

app.run([]);
