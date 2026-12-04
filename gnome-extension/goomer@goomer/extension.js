import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Flashspot} from 'resource:///org/gnome/shell/ui/screenshot.js';

const HELPER_DBUS_IFACE = `
<node>
  <interface name="io.github.goomer.Helper">
    <method name="CaptureScreen">
      <arg type="b" direction="in" name="include_cursor"/>
      <arg type="b" direction="in" name="flash"/>
      <arg type="b" direction="in" name="window_animation"/>
      <arg type="b" direction="out" name="success"/>
      <arg type="s" direction="out" name="path"/>
    </method>
    <method name="SetWindowAnimation">
      <arg type="b" direction="in" name="enabled"/>
    </method>
    <method name="Ping">
      <arg type="s" direction="out" name="version"/>
    </method>
  </interface>
</node>
`;

const HELPER_OBJECT_PATH = '/io/github/goomer/Helper';

function isGoomerActor(actor) {
    const win = actor?.meta_window;
    if (!win)
        return false;

    const candidates = [
        win.get_wm_class?.(),
        win.get_wm_class_instance?.(),
        win.get_gtk_application_id?.(),
    ];

    return candidates.some(v => typeof v === 'string' && v.toLowerCase() === 'goomer');
}

export default class GoomerHelperExtension extends Extension {
    enable() {
        this._seq = 0;
        this._skipWindowAnimation = true;
        this._dbus = Gio.DBusExportedObject.wrapJSObject(HELPER_DBUS_IFACE, this);
        this._dbus.export(Gio.DBus.session, HELPER_OBJECT_PATH);

        this._origShouldAnimateActor = Main.wm._shouldAnimateActor;
        const orig = this._origShouldAnimateActor;
        const ext = this;
        Main.wm._shouldAnimateActor = function (actor, types) {
            if (ext._skipWindowAnimation && isGoomerActor(actor))
                return false;
            return orig.call(this, actor, types);
        };
    }

    disable() {
        if (this._origShouldAnimateActor) {
            Main.wm._shouldAnimateActor = this._origShouldAnimateActor;
            this._origShouldAnimateActor = null;
        }

        if (this._dbus) {
            this._dbus.unexport();
            this._dbus = null;
        }
    }

    Ping() {
        return '2';
    }

    SetWindowAnimation(enabled) {
        this._skipWindowAnimation = !Boolean(enabled);
    }

    async CaptureScreenAsync(params, invocation) {
        const [includeCursor, flash, windowAnimation] = params;
        this._skipWindowAnimation = !Boolean(windowAnimation);

        const runtimeDir = GLib.get_user_runtime_dir() || GLib.get_tmp_dir();
        const filename = GLib.build_filenamev([
            runtimeDir,
            `goomer-${GLib.get_monotonic_time()}-${++this._seq}.png`,
        ]);

        const file = Gio.File.new_for_path(filename);
        let stream = null;

        try {
            stream = file.replace(null, false, Gio.FileCreateFlags.PRIVATE, null);
            const shooter = new Shell.Screenshot();
            if (flash) {
                shooter.connect('screenshot_taken', (_s, area) => {
                    const flashspot = new Flashspot(area);
                    flashspot.fire();
                });
            }

            const monitors = Main.layoutManager.monitors;
            const current = Main.layoutManager.currentMonitor;
            if (monitors && monitors.length > 1 && current) {
                await shooter.screenshot_area(
                    current.x,
                    current.y,
                    current.width,
                    current.height,
                    stream
                );
            } else {
                await shooter.screenshot(Boolean(includeCursor), stream);
            }

            stream.close(null);
            stream = null;
            invocation.return_value(new GLib.Variant('(bs)', [true, filename]));
        } catch (e) {
            if (stream) {
                try {
                    stream.close(null);
                } catch {
                    // ignore cleanup error
                }
            }
            try {
                file.delete(null);
            } catch {
                // ignore cleanup error
            }
            invocation.return_value(new GLib.Variant('(bs)', [false, '']));
            logError(e, 'Goomer Helper: CaptureScreen failed');
        }
    }
}
