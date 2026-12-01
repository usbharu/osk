import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import {getIBusManager} from 'resource:///org/gnome/shell/misc/ibusManager.js';
import {PopupAnimation} from 'resource:///org/gnome/shell/ui/boxpointer.js';
import {Keyboard} from 'resource:///org/gnome/shell/ui/keyboard.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import {getInputSourceManager} from 'resource:///org/gnome/shell/ui/status/keyboard.js';

type CandidatePage = {
    labels?: string[];
    items?: string[];
    page?: number;
    pages?: number;
    cursor?: number | null;
    previous?: boolean;
    next?: boolean;
};

type CandidateText = {text?: string; visible?: boolean};
type CandidateState = {
    preedit: CandidateText;
    auxiliary: CandidateText;
    page: CandidatePage;
    visible: boolean;
};

type Client = {
    process: any;
    input: any;
    output: any;
    cancellable: any;
    pending?: Uint8Array | null;
    writing?: boolean;
    automatic: boolean;
};

type KeyEvent = {kind: string; keysym?: number; control?: boolean; index?: number};

const LABEL = 'osk';
const HOTKEYS = new Set([
    Clutter.KEY_Escape, Clutter.KEY_Delete, Clutter.KEY_BackSpace, Clutter.KEY_Tab,
    Clutter.KEY_Return, Clutter.KEY_Zenkaku_Hankaku,
    Clutter.KEY_Left, Clutter.KEY_Right, Clutter.KEY_Up, Clutter.KEY_Down,
]);

function readPage(table): CandidatePage {
    const count = table.get_number_of_candidates();
    const size = table.get_page_size();
    if (!count || !size)
        return {};

    const position = table.get_cursor_pos();
    const page = Math.floor(position / size);
    const pages = Math.ceil(count / size);
    const start = page * size;
    const end = Math.min(start + size, count);
    const labels = [];
    const items = [];
    for (let index = start; index < end; index++) {
        labels.push(table.get_label(index - start)?.get_text() ?? '');
        items.push(table.get_candidate(index).get_text());
    }
    return {
        labels, items, page, pages,
        cursor: table.is_cursor_visible() ? position - start : null,
        previous: pages > 1 && (table.is_round() || page > 0),
        next: pages > 1 && (table.is_round() || page + 1 < pages),
    };
}

export default class OskExtension extends Extension {
    declare _ibus: any;
    declare _sources: any;
    declare _popup: any;
    declare _patches: Array<() => void>;
    declare _panelSignals: number[];
    declare _readyId: number;
    declare _autoSignals: Array<[any, number]>;
    declare _autoDismissed: boolean;
    declare _sourceId: number;
    declare _panel: any;
    declare _device: any;
    declare _indicator: any;
    declare _client: Client | null;
    declare _candidates: CandidateState;

    enable() {
        this._ibus = getIBusManager();
        this._sources = getInputSourceManager();
        this._popup = this._ibus._candidatePopup;
        this._patches = [];
        this._panelSignals = [];
        this._autoSignals = [];
        this._autoDismissed = false;
        this._readyId = this._ibus.connect('ready', () => this._bindPanel());
        this._sourceId = this._sources.connect('current-source-changed', () => {
            this._resetCandidates();
            this._popup._updateVisibility();
        });

        try {
            this._bindPanel();
            const shellPopupUpdate = this._popup._updateVisibility;
            this._patch(this._popup, '_updateVisibility', () => {
                if (this._client && this._isMozc())
                    this._popup.close(PopupAnimation.NONE);
                else
                    shellPopupUpdate.call(this._popup);
            });

            const seat = global.stage.context.get_backend().get_default_seat();
            this._device = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);

            const indicator = new PanelMenu.Button(0, LABEL, true);
            this._indicator = indicator;
            indicator.can_focus = false;
            const button = new St.Button({
                accessible_name: LABEL,
                can_focus: false,
                child: new St.Icon({
                    icon_name: 'input-keyboard-symbolic',
                    style_class: 'system-status-icon',
                }),
            });
            button.connect('clicked', () => this._toggle());
            indicator.add_child(button);
            Main.panel.addToStatusArea(this.uuid, indicator);

            for (const method of ['open', 'gestureProgress', 'gestureActivate'])
                this._patch(Keyboard.prototype, method, () => {});
            Main.keyboard.close();
            this._connectAutoShow();
        } catch (error) {
            this.disable();
            throw error;
        }
    }

    _patch(object, name, replacement) {
        const previous = Object.getOwnPropertyDescriptor(object, name);
        object[name] = replacement;
        this._patches.push(() => {
            if (object[name] !== replacement)
                return;
            if (previous)
                Object.defineProperty(object, name, previous);
            else
                delete object[name];
        });
    }

    _isMozc() {
        const source = this._sources.currentSource;
        return source?.type === 'ibus' && source.id === 'mozc-jp';
    }

    _bindPanel() {
        const panel = this._ibus._panelService;
        if (this._panel === panel && this._candidates)
            return;
        this._unbindPanel();
        this._panel = panel;
        this._resetCandidates();
        if (!panel)
            return;

        const listen = (name, callback) => this._panelSignals.push(panel.connect(name, callback));
        for (const [signal, field] of [['preedit-text', 'preedit'], ['auxiliary-text', 'auxiliary']]) {
            const update = visible => {
                this._candidates[field].visible = visible;
                this._sendCandidates();
            };
            listen('update-' + signal, (_panel, text, ...args) => {
                this._candidates[field].text = text.get_text();
                update(args.at(-1));
            });
            listen('show-' + signal, () => update(true));
            listen('hide-' + signal, () => update(false));
        }
        listen('update-lookup-table', (_panel, table, visible) => {
            this._candidates.page = readPage(table);
            this._candidates.visible = visible;
            this._sendCandidates();
        });
        listen('show-lookup-table', () => {
            this._candidates.visible = true;
            this._sendCandidates();
        });
        listen('hide-lookup-table', () => {
            this._candidates.visible = false;
            this._sendCandidates();
        });
        listen('focus-out', () => this._resetCandidates());
        listen('destroy', () => {
            this._panel = null;
            this._panelSignals = [];
            this._resetCandidates();
        });
    }

    _unbindPanel() {
        for (const id of this._panelSignals)
            this._panel.disconnect(id);
        this._panelSignals = [];
        this._panel = null;
    }

    _resetCandidates() {
        this._candidates = {preedit: {}, auxiliary: {}, page: {}, visible: false};
        this._sendCandidates();
    }

    _sendCandidates() {
        const client = this._client;
        if (!client)
            return;
        const {preedit, auxiliary, page, visible} = this._candidates;
        const state = this._isMozc() ? {
            preedit: preedit.visible ? preedit.text : '',
            auxiliary: auxiliary.visible ? auxiliary.text : '',
            ...(visible ? page : {}),
        } : {};
        client.pending = new TextEncoder().encode(JSON.stringify(state) + '\n');
        this._flush(client);
    }

    _flush(client: Client) {
        if (client.writing || !client.pending || this._client !== client)
            return;
        const bytes = client.pending;
        client.pending = null;
        client.writing = true;
        client.output.write_all_async(bytes, GLib.PRIORITY_DEFAULT, client.cancellable, (stream, result) => {
            client.writing = false;
            try {
                stream.write_all_finish(result);
            } catch (error) {
                if (this._client === client)
                    this._stop();
                return;
            }
            this._flush(client);
        });
    }

    _connectAutoShow() {
        const method = Main.inputMethod;
        const stage = global.stage;
        const listen = (object, signal, callback) =>
            this._autoSignals.push([object, object.connect(signal, callback)]);
        const focusIn = () => {
            this._autoDismissed = false;
            this._showAutomatically();
        };
        const focusOut = () => {
            this._autoDismissed = false;
            if (this._client?.automatic)
                this._stop();
        };

        listen(method, 'input-panel-state', (_method, state) => {
            if (state === Clutter.InputPanelState.ON)
                this._showAutomatically();
            else if (state === Clutter.InputPanelState.OFF)
                focusOut();
            else if (state === Clutter.InputPanelState.TOGGLE) {
                if (this._client?.automatic)
                    this._dismiss();
                else
                    this._showAutomatically();
            }
        });
        listen(this._ibus, 'focus-in', focusIn);
        listen(this._ibus, 'focus-out', () => {
            if (!method.currentFocus && !(stage.key_focus instanceof Clutter.Text))
                focusOut();
        });
        listen(stage, 'notify::key-focus', () => {
            if (stage.key_focus instanceof Clutter.Text)
                focusIn();
            else if (!method.currentFocus && this._client?.automatic)
                focusOut();
        });

        if (method.currentFocus || stage.key_focus instanceof Clutter.Text)
            this._showAutomatically();
    }

    _showAutomatically() {
        const hints = Main.inputMethod.content_hints ?? 0;
        if (!this._autoDismissed && !(hints & Clutter.InputContentHintFlags.INHIBIT_OSK))
            this._open(true);
    }

    _dismiss() {
        this._autoDismissed = true;
        this._stop();
    }

    _toggle() {
        if (this._client) {
            this._dismiss();
            return;
        }
        this._open(false);
    }

    _open(automatic) {
        if (this._client)
            return;

        try {
            const binary = GLib.build_filenamev([this.path, 'osk']);
            const process = Gio.Subprocess.new(
                [binary], Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE);
            const client = {
                automatic,
                process,
                input: new Gio.DataInputStream({base_stream: process.get_stdout_pipe()}),
                output: process.get_stdin_pipe(),
                cancellable: new Gio.Cancellable(),
            };
            this._client = client;
            process.wait_async(null, (child, result) => {
                child.wait_finish(result);
                if (this._client === client) {
                    const success = child.get_successful();
                    if (success)
                        this._autoDismissed = true;
                    this._stop(false);
                    if (!success)
                        Main.notify(LABEL, 'Rust キーボードを起動できませんでした。GNOME Shell のログを確認してください。');
                }
            });
            this._popup._updateVisibility();
            this._sendCandidates();
            this._read(client);
        } catch (error) {
            logError(error);
            this._stop();
            Main.notify(LABEL, 'Rust キーボードの起動に失敗しました。README のビルド手順を確認してください。');
        }
    }

    _read(client: Client) {
        client.input.read_line_async(GLib.PRIORITY_DEFAULT, client.cancellable, async (stream, result) => {
            try {
                const [line] = stream.read_line_finish_utf8(result);
                if (this._client !== client || line === null)
                    return;
                await this._dispatch(client, JSON.parse(line));
            } catch (error) {
                if (this._client !== client)
                    return;
                logError(error);
            }
            this._read(client);
        });
    }

    async _dispatch(client: Client, event: KeyEvent) {
        if (event.kind === 'key') {
            const key = event.keysym;
            if (!Number.isInteger(key) || (!(key >= 0x20 && key <= 0x7e) && !HOTKEYS.has(key)))
                return;
            const control = event.control === true;
            if (!control && this._isMozc() && Main.inputMethod.currentFocus &&
                await Main.inputMethod.handleVirtualKey(key))
                return;
            if (this._client !== client)
                return;
            const time = GLib.get_monotonic_time();
            if (control)
                this._device.notify_keyval(time, Clutter.KEY_Control_L, Clutter.KeyState.PRESSED);
            try {
                this._device.notify_keyval(time, key, Clutter.KeyState.PRESSED);
                this._device.notify_keyval(time, key, Clutter.KeyState.RELEASED);
            } finally {
                if (control)
                    this._device.notify_keyval(time, Clutter.KEY_Control_L, Clutter.KeyState.RELEASED);
            }
            return;
        }
        if (!this._isMozc() || !this._panel || !this._candidates.visible)
            return;
        const {page} = this._candidates;
        if (event.kind === 'candidate' && Number.isInteger(event.index) &&
            event.index >= 0 && event.index < (page.items?.length ?? 0))
            this._panel.candidate_clicked(event.index, 1, 0);
        else if (event.kind === 'previous' && page.previous)
            this._panel.page_up();
        else if (event.kind === 'next' && page.next)
            this._panel.page_down();
    }

    _stop(force = true) {
        const client = this._client;
        if (!client)
            return;
        this._client = null;
        client.cancellable.cancel();
        if (force)
            client.process.force_exit();
        this._popup._updateVisibility();
    }

    disable() {
        for (const [object, id] of this._autoSignals)
            object.disconnect(id);
        this._autoSignals = [];
        this._stop();
        this._indicator?.destroy();
        this._indicator = null;
        this._unbindPanel();
        this._ibus.disconnect(this._readyId);
        this._sources.disconnect(this._sourceId);
        for (const restore of this._patches.reverse())
            restore();
        this._patches = [];
        this._device?.run_dispose();
        this._device = null;
    }
}
