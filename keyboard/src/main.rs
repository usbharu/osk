mod layout;

use gdk4_x11::X11Surface;
use gtk::{gio, glib, prelude::*};
use serde::Deserialize;
use serde_json::json;
use std::{cell::Cell, error::Error, io::{self, BufRead, Write}, rc::Rc, sync::mpsc, time::Duration};
use x11rb::{connection::Connection, protocol::xproto::{self, ConnectionExt, ConfigureWindowAux}};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Candidates {
    preedit: String,
    auxiliary: String,
    labels: Vec<String>,
    items: Vec<String>,
    cursor: Option<usize>,
    page: usize,
    pages: usize,
    previous: bool,
    next: bool,
}

struct CandidatePane {
    list: gtk::ListBox,
    preedit: gtk::Label,
    auxiliary: gtk::Label,
    page: gtk::Label,
    previous: gtk::Button,
    next: gtk::Button,
}

fn send(value: serde_json::Value) {
    let mut stdout = io::stdout().lock();
    let _ = writeln!(stdout, "{value}").and_then(|_| stdout.flush());
}

fn candidate_pane() -> (gtk::Box, CandidatePane) {
    let pane = gtk::Box::new(gtk::Orientation::Vertical, 5);
    pane.set_width_request(195);
    pane.add_css_class("osk-candidates");
    let title = gtk::Label::new(Some("変換候補"));
    title.add_css_class("osk-candidate-title");
    title.set_xalign(0.);
    pane.append(&title);
    let preedit = gtk::Label::new(None);
    let auxiliary = gtk::Label::new(None);
    for label in [&preedit, &auxiliary] {
        label.set_xalign(0.);
        label.set_wrap(true);
        pane.append(label);
    }

    let list = gtk::ListBox::new();
    list.add_css_class("osk-candidate-list");
    list.set_focusable(false);
    list.set_activate_on_single_click(true);
    list.connect_row_activated(|_, row| send(json!({"kind": "candidate", "index": row.index()})));
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    pane.append(&scroll);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    footer.add_css_class("osk-candidate-controls");
    let previous = gtk::Button::with_label("前へ");
    let next = gtk::Button::with_label("次へ");
    let page = gtk::Label::new(None);
    page.add_css_class("osk-page-number");
    page.set_hexpand(true);
    for (button, kind) in [(&previous, "previous"), (&next, "next")] {
        button.set_focusable(false);
        button.connect_clicked(move |_| send(json!({"kind": kind})));
    }
    footer.append(&previous);
    footer.append(&page);
    footer.append(&next);
    pane.append(&footer);
    let widgets = CandidatePane {list, preedit, auxiliary, page, previous, next};
    widgets.update(Candidates::default());
    (pane, widgets)
}

impl CandidatePane {
    fn update(&self, state: Candidates) {
        self.preedit.set_label(&state.preedit);
        self.preedit.set_visible(!state.preedit.is_empty());
        self.auxiliary.set_label(&state.auxiliary);
        self.auxiliary.set_visible(!state.auxiliary.is_empty());
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        for (index, text) in state.items.iter().enumerate() {
            let row = gtk::ListBoxRow::new();
            row.set_focusable(false);
            let fallback = (index + 1).to_string();
            let label = state.labels.get(index).filter(|label| !label.is_empty()).unwrap_or(&fallback);
            let text = gtk::Label::new(Some(&format!("{label}  {text}")));
            text.set_xalign(0.);
            text.set_wrap(true);
            row.set_child(Some(&text));
            self.list.append(&row);
        }
        if let Some(row) = state.cursor.and_then(|i| self.list.row_at_index(i as i32)) {
            self.list.select_row(Some(&row));
        }
        let page = if state.pages > 0 { format!("{} / {}", state.page + 1, state.pages) } else { String::new() };
        self.page.set_label(&page);
        self.previous.set_sensitive(state.previous);
        self.next.set_sensitive(state.next);
    }
}

type ShiftState = Rc<Cell<bool>>;
type Legends = Rc<std::cell::RefCell<Vec<(gtk::Button, layout::Key)>>>;

fn label_for(key: layout::Key, shifted: bool) -> String {
    match key.action {
        layout::Action::Character(_, upper) if shifted => upper.to_string(),
        layout::Action::Character(lower, _) if key.label.is_empty() => lower.to_string(),
        _ => key.label.to_owned(),
    }
}

fn make_key(key: layout::Key, unit: f64, shift: &ShiftState, legends: &Legends, loop_: &glib::MainLoop) -> gtk::Button {
    let button = gtk::Button::with_label(&label_for(key, false));
    button.set_focusable(false);
    button.set_size_request((key.width * unit).round() as i32 - 4, 37);
    button.add_css_class("osk-key");
    if !matches!(key.action, layout::Action::Character(..)) {
        button.add_css_class("osk-key-special");
    }
    legends.borrow_mut().push((button.clone(), key));

    let shift = shift.clone();
    let legends = Rc::downgrade(legends);
    let loop_ = loop_.clone();
    button.connect_clicked(move |_| {
        match key.action {
            layout::Action::Character(lower, upper) => {
                let character = if shift.replace(false) { upper } else { lower };
                send(json!({"kind": "key", "keysym": character as u32}));
            }
            layout::Action::Key(keysym) => send(json!({"kind": "key", "keysym": keysym})),
            layout::Action::Shift => shift.set(!shift.get()),
            layout::Action::Close => loop_.quit(),
        }
        if let Some(legends) = legends.upgrade() {
            for (button, key) in legends.borrow().iter() {
                button.set_label(&label_for(*key, shift.get()));
                if matches!(key.action, layout::Action::Shift) {
                    if shift.get() {
                        button.add_css_class("suggested-action");
                    } else {
                        button.remove_css_class("suggested-action");
                    }
                }
            }
        }
    });
    button
}

fn build_keyboard(unit: f64, loop_: &glib::MainLoop, legends: &Legends) -> (gtk::Box, gtk::Box) {
    let shift = Rc::new(Cell::new(false));
    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let row = |keys: &[layout::Key]| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for key in keys {
            row.append(&make_key(*key, unit, &shift, legends, loop_));
        }
        row
    };
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let action_button = |key| {
        let button = make_key(key, unit, &shift, legends, loop_);
        button.add_css_class("osk-key-action");
        button.set_height_request(27);
        button
    };
    actions.append(&action_button(layout::ESCAPE));
    let handle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    handle.set_hexpand(true);
    handle.set_cursor_from_name(Some("move"));
    handle.add_css_class("osk-drag-handle");
    let grip = gtk::Label::new(Some("⠿"));
    grip.set_hexpand(true);
    handle.append(&grip);
    actions.append(&handle);
    actions.append(&action_button(layout::DELETE));
    column.append(&actions);
    column.append(&row(layout::NUMBERS));
    let middle = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let letters = gtk::Box::new(gtk::Orientation::Vertical, 4);
    letters.append(&row(layout::QWERTY));
    letters.append(&row(layout::HOME));
    middle.append(&letters);
    middle.append(&make_key(layout::ENTER, unit, &shift, legends, loop_));
    column.append(&middle);
    column.append(&row(layout::LOWER));
    column.append(&row(layout::SPACE));
    (column, handle)
}

fn apply_theme(window: &gtk::Window, display: &gtk::gdk::Display) -> Option<gio::Settings> {
    window.add_css_class("osk");
    let defaults = gtk::CssProvider::new();
    let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
    gtk::style_context_add_provider_for_display(display, &defaults, priority);
    let load = move |dark| {
        let palette = if dark { include_str!("../dark.css") } else { include_str!("../light.css") };
        defaults.load_from_data(&format!("{palette}\n{}", include_str!("../theme.css")));
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(dark);
        }
    };

    let path = glib::user_config_dir().join("osk").join("theme.css");
    match std::fs::read_to_string(&path) {
        Ok(source) => {
            let custom = gtk::CssProvider::new();
            custom.load_from_data(&source);
            gtk::style_context_add_provider_for_display(display, &custom, priority + 1);
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => eprintln!("osk: {}: {error}", path.display()),
    }

    let schema = gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup("org.gnome.desktop.interface", true));
    let settings = schema.filter(|schema| schema.has_key("color-scheme")).map(|schema| {
        gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None)
    });
    load(settings.as_ref().is_some_and(|settings| settings.string("color-scheme") == "prefer-dark"));
    if let Some(settings) = &settings {
        settings.connect_changed(Some("color-scheme"), move |settings, _| {
            load(settings.string("color-scheme") == "prefer-dark");
        });
    }
    settings
}

#[derive(Clone, Copy)]
struct WindowDrag {
    offset: (i32, i32),
    size: (i32, i32),
    start: (i32, i32),
}

impl WindowDrag {
    fn position(self, pointer: (i32, i32)) -> (i32, i32) {
        (pointer.0 - self.offset.0, pointer.1 - self.offset.1)
    }

    fn should_close(self, pointer: (i32, i32), bounds: (i32, i32), edge: i32) -> bool {
        let (x, y) = self.position(pointer);
        (pointer.0 < edge && x < 0)
            || (pointer.1 < edge && y < 0)
            || (pointer.0 >= bounds.0 - edge && x + self.size.0 > bounds.0)
            || (pointer.1 >= bounds.1 - edge && y + self.size.1 > bounds.1)
    }
}

fn enable_drag(
    handle: &gtk::Box,
    x11: impl Connection + 'static,
    root: u32,
    xid: u32,
    bounds: (i32, i32),
    edge: i32,
    loop_: &glib::MainLoop,
) {
    let x11 = Rc::new(x11);
    let offset = Rc::new(Cell::new(None));
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);

    let connection = x11.clone();
    let start = offset.clone();
    drag.connect_drag_begin(move |_, _, _| {
        let geometry = connection.get_geometry(xid).ok().and_then(|cookie| cookie.reply().ok());
        let pointer = connection.query_pointer(root).ok().and_then(|cookie| cookie.reply().ok());
        start.set(geometry.zip(pointer).map(|(window, pointer)| WindowDrag {
            offset: (
                i32::from(pointer.root_x) - i32::from(window.x),
                i32::from(pointer.root_y) - i32::from(window.y),
            ),
            size: (i32::from(window.width), i32::from(window.height)),
            start: (i32::from(pointer.root_x), i32::from(pointer.root_y)),
        }));
    });

    let connection = x11.clone();
    let active = offset.clone();
    drag.connect_drag_update(move |_, _, _| {
        let Some(active) = active.get() else { return };
        let Some(pointer) = connection.query_pointer(root).ok().and_then(|cookie| cookie.reply().ok()) else { return };
        let (x, y) = active.position((i32::from(pointer.root_x), i32::from(pointer.root_y)));
        if connection.configure_window(xid, &ConfigureWindowAux::new().x(x).y(y)).is_ok() {
            let _ = connection.flush();
        }
    });

    let quit = loop_.clone();
    drag.connect_drag_end(move |_, _, _| {
        let Some(active) = offset.take() else { return };
        let Some(pointer) = x11.query_pointer(root).ok().and_then(|cookie| cookie.reply().ok()) else { return };
        let pointer = (i32::from(pointer.root_x), i32::from(pointer.root_y));
        if pointer != active.start && active.should_close(pointer, bounds, edge) {
            quit.quit();
        }
    });
    handle.add_controller(drag);
}

fn run() -> Result<(), Box<dyn Error>> {
    gtk::gdk::set_allowed_backends("x11");
    gtk::init()?;
    let (x11, screen) = x11rb::connect(None)?;
    let screen = &x11.setup().roots[screen];
    let window = gtk::Window::builder().title("osk").decorated(false).resizable(false).build();
    let loop_ = glib::MainLoop::new(None, false);
    let quit = loop_.clone();
    window.connect_close_request(move |_| { quit.quit(); glib::Propagation::Proceed });

    gtk::prelude::WidgetExt::realize(&window);
    let surface = window.surface().ok_or("GTK surface unavailable")?.downcast::<X11Surface>().map_err(|_| "X11 surface unavailable")?;
    let xid = u32::try_from(surface.xid())?;
    let scale = surface.scale_factor().max(1);
    let display_width = i32::from(screen.width_in_pixels) / scale;
    let display_height = i32::from(screen.height_in_pixels) / scale;
    let unit = f64::from(((display_width - 233) / 16).clamp(29, 50));
    let width = (unit * 15.75).ceil() as i32 + 222;
    let height = 264;
    let _system_appearance = apply_theme(&window, &surface.display());
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    body.set_margin_start(8);
    body.set_margin_end(8);
    body.set_margin_top(8);
    body.set_margin_bottom(8);
    let legends = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (keys, handle) = build_keyboard(unit, &loop_, &legends);
    body.append(&keys);
    let (pane, widgets) = candidate_pane();
    body.append(&pane);
    window.set_child(Some(&body));
    window.set_default_size(width, height);

    // GDK and x11rb use distinct X connections. Publish the surface first.
    surface.display().sync();
    x11.change_window_attributes(xid, &xproto::ChangeWindowAttributesAux::new().override_redirect(1u32))?.check()?;
    x11.configure_window(xid, &ConfigureWindowAux::new()
        .x(((display_width - width) / 2).max(0) * scale)
        .y((display_height - height).max(0) * scale))?.check()?;

    let root = screen.root;
    let bounds = (i32::from(screen.width_in_pixels), i32::from(screen.height_in_pixels));
    enable_drag(&handle, x11, root, xid, bounds, 8 * scale, &loop_);

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(state) = serde_json::from_str::<Candidates>(&line) {
                if tx.send(state).is_err() {
                    break;
                }
            }
        }
    });
    let quit = loop_.clone();
    glib::timeout_add_local(Duration::from_millis(25), move || {
        let mut newest = None;
        loop {
            match rx.try_recv() {
                Ok(state) => newest = Some(state),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    quit.quit();
                    return glib::ControlFlow::Break;
                }
            }
        }
        if let Some(state) = newest {
            widgets.update(state);
        }
        glib::ControlFlow::Continue
    });
    window.set_visible(true);
    loop_.run();
    drop(legends);
    window.close();
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("osk: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod drag_tests {
    use super::WindowDrag;

    #[test]
    fn slight_overhang_keeps_its_position() {
        let drag = WindowDrag {offset: (100, 15), size: (400, 250), start: (200, 200)};
        assert_eq!(drag.position((90, 400)), (-10, 385));
        assert!(!drag.should_close((90, 400), (1200, 800), 8));
    }

    #[test]
    fn releasing_at_an_edge_closes_an_overhanging_window() {
        let drag = WindowDrag {offset: (100, 15), size: (400, 250), start: (200, 200)};
        for pointer in [(0, 400), (1196, 400), (600, 0), (600, 799)] {
            assert!(drag.should_close(pointer, (1200, 800), 8));
        }
    }
}
