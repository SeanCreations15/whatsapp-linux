use super::*;
use gtk::{
    Box as Row,
    Orientation::{Horizontal, Vertical},
};
struct Editor {
    shell: Rc<Shell>,
    draft: RefCell<V>,
    win: glib::WeakRef<gtk::Window>,
    stack: glib::WeakRef<gtk::Stack>,
    timer: RefCell<Option<glib::SourceId>>,
}
fn label(key: &str) -> String {
    match key {
        "rose" => "Rosé Pine".into(),
        "oled" => "OLED".into(),
        "whatsapp" => "WhatsApp".into(),
        "enabled" => "Enable custom theme".into(),
        "customCss" => "Custom CSS".into(),
        "spellcheckLanguage" => "Spelling dictionary".into(),
        "launchAtLogin" => "Launch at login".into(),
        "automaticUpdates" => "Automatically install GitHub updates".into(),
        "startHidden" => "Start hidden at login".into(),
        _ => {
            let mut s = String::new();
            for c in key.chars() {
                if s.is_empty() {
                    s.push(c.to_ascii_uppercase())
                } else if c.is_uppercase() {
                    s.push(' ');
                    s.push(c.to_ascii_lowercase())
                } else {
                    s.push(c)
                }
            }
            s
        }
    }
}
fn languages() -> V {
    let mut names = vec!["en_GB".to_string(), "en_US".into()];
    for path in [
        glib::user_config_dir().join("enchant/hunspell"),
        PathBuf::from("/usr/share/hunspell"),
        PathBuf::from("/usr/share/myspell/dicts"),
    ] {
        if let Ok(list) = fs::read_dir(path) {
            for f in list.flatten() {
                let path = f.path();
                if path.extension().is_some_and(|e| e == "dic")
                    && let Some(stem) = path.file_stem()
                {
                    names.push(stem.to_string_lossy().into_owned())
                }
            }
        }
    }
    names.sort();
    names.dedup();
    json!(names)
}
fn row(title: &str) -> Row {
    let r = Row::new(Horizontal, 12);
    r.set_margin_top(5);
    r.set_margin_bottom(5);
    let name = gtk::Label::builder()
        .label(title)
        .xalign(0.)
        .hexpand(true)
        .build();
    r.append(&name);
    r
}
impl Editor {
    fn preview(self: &Rc<Self>) {
        if let Some(t) = self.timer.take() {
            t.remove()
        }
        let weak = Rc::downgrade(self);
        self.timer.replace(Some(glib::timeout_add_local_once(
            std::time::Duration::from_millis(120),
            move || {
                if let Some(e) = weak.upgrade() {
                    e.timer.take();
                    if e.win.upgrade().is_some_and(|w| w.is_visible()) {
                        e.shell.apply(&e.draft.borrow())
                    }
                }
            },
        )));
    }
    fn field(self: &Rc<Self>, key: &str, value: &V, appearance: bool) -> Row {
        let r = row(&label(key));
        let editor = self.clone();
        let k = key.to_owned();
        let change = move |v: V| {
            if appearance {
                editor.draft.borrow_mut()["appearance"][&k] = v;
            } else {
                editor.draft.borrow_mut()[&k] = v;
            }
            editor.preview()
        };
        let options = match key {
            "closeBehavior" => json!(["ask", "tray", "quit"]),
            "spellcheckLanguage" => languages(),
            "fontFamily" => json!([
                "system-ui",
                "Inter",
                "Noto Sans",
                "Roboto",
                "Ubuntu",
                "Cantarell",
                "Atkinson Hyperlegible",
                "monospace"
            ]),
            _ => theme::OPTIONS[key].clone(),
        };
        if let Some(opts) = options.as_array() {
            let names: Vec<_> = opts
                .iter()
                .map(|v| {
                    let s = v.as_str().unwrap();
                    if matches!(key, "fontFamily" | "spellcheckLanguage") {
                        s.into()
                    } else {
                        label(s)
                    }
                })
                .collect();
            let pick =
                gtk::DropDown::from_strings(&names.iter().map(String::as_str).collect::<Vec<_>>());
            pick.set_selected(opts.iter().position(|v| v == value).unwrap_or(0) as u32);
            let values = opts.clone();
            pick.connect_selected_notify(move |p| {
                if let Some(v) = values.get(p.selected() as usize) {
                    change(v.clone())
                }
            });
            r.append(&pick);
        } else if let Some(b) = value.as_bool() {
            let sw = gtk::Switch::builder()
                .active(b)
                .valign(gtk::Align::Center)
                .build();
            sw.connect_active_notify(move |s| change(json!(s.is_active())));
            r.append(&sw);
        } else if let Some(n) = value.as_f64() {
            let range = &theme::BOUNDS[key];
            let max = range[1].as_f64().unwrap();
            let step = if key == "fontWeight" {
                100.
            } else if max <= 2. {
                0.01
            } else {
                1.
            };
            let spin = gtk::SpinButton::with_range(range[0].as_f64().unwrap(), max, step);
            spin.set_value(n);
            spin.connect_value_changed(move |s| change(json!(s.value())));
            r.append(&spin);
        } else if let Some(s) = value.as_str() {
            if theme::color(theme::DEFAULT[key].as_str().unwrap_or("")) {
                let dlg = gtk::ColorDialog::builder().with_alpha(false).build();
                let b = gtk::ColorDialogButton::new(Some(dlg));
                if let Ok(c) = gtk::gdk::RGBA::parse(s) {
                    b.set_rgba(&c)
                }
                b.connect_rgba_notify(move |b| {
                    let c = b.rgba();
                    let hex = |x: f32| (x * 255.).round() as u8;
                    change(json!(format!(
                        "#{:02x}{:02x}{:02x}",
                        hex(c.red()),
                        hex(c.green()),
                        hex(c.blue())
                    )))
                });
                r.append(&b)
            } else if key == "customCss" {
                r.set_orientation(Vertical);
                let text = gtk::TextView::builder()
                    .monospace(true)
                    .wrap_mode(gtk::WrapMode::WordChar)
                    .build();
                let buf = text.buffer();
                buf.set_text(s);
                buf.connect_changed(move |b| {
                    change(json!(
                        b.text(&b.start_iter(), &b.end_iter(), false).as_str()
                    ))
                });
                r.append(
                    &gtk::ScrolledWindow::builder()
                        .min_content_height(160)
                        .child(&text)
                        .build(),
                );
                r.append(
                    &gtk::Label::builder()
                        .label("Imports, URLs and escaped CSS are blocked.")
                        .wrap(true)
                        .build(),
                );
            } else {
                let entry = gtk::Entry::builder().text(s).max_length(120).build();
                entry.connect_changed(move |e| change(json!(e.text().as_str())));
                r.append(&entry)
            }
        }
        r
    }
    fn refresh(self: &Rc<Self>) {
        let Some(stack) = self.stack.upgrade() else {
            return;
        };
        let old = stack.visible_child_name();
        // Keep the sidebar's pages alive while replacing their controls.
        // Removing attached pages crashes GTK 4.14 during theme reset.
        let draft = self.draft.borrow();
        let mut pages = Vec::new();
        for name in [
            "General",
            "Themes",
            "Colours",
            "Layout",
            "Wallpaper",
            "Effects",
        ] {
            let page = Row::new(Vertical, 5);
            page.set_margin_top(16);
            page.set_margin_bottom(16);
            page.set_margin_start(20);
            page.set_margin_end(20);
            let scroll = stack
                .child_by_name(name)
                .map(|child| child.downcast::<gtk::ScrolledWindow>().unwrap())
                .unwrap_or_else(|| {
                    let scroll = gtk::ScrolledWindow::builder()
                        .hscrollbar_policy(gtk::PolicyType::Never)
                        .build();
                    stack.add_titled(&scroll, Some(name), name);
                    scroll
                });
            scroll.set_child(Some(&page));
            pages.push(page);
        }
        for k in [
            "closeBehavior",
            "launchAtLogin",
            "startHidden",
            "spellcheck",
            "spellcheckLanguage",
        ] {
            pages[0].append(&self.field(k, &draft[k], false))
        }
        let info=gtk::Label::builder().label("Right-click a misspelt word for suggestions. More languages are available by installing Hunspell dictionaries.").wrap(true).xalign(0.).build();
        info.add_css_class("dim-label");
        pages[0].append(&info);
        if let Some(updater) = &self.shell.updater {
            pages[0].append(&self.field("automaticUpdates", &draft["automaticUpdates"], false));
            updater.controls(&pages[0]);
        }
        let a = &draft["appearance"];
        pages[1].append(&self.field("enabled", &a["enabled"], true));
        let grid = gtk::Grid::builder()
            .column_spacing(8)
            .row_spacing(8)
            .column_homogeneous(true)
            .build();
        for (i, (k, palette)) in theme::THEMES.as_object().unwrap().iter().enumerate() {
            let b = gtk::Button::new();
            let l = gtk::Label::new(None);
            l.set_markup(&format!(
                "<span foreground=\"{}\" size=\"large\">●</span>  {}",
                palette["accentColor"].as_str().unwrap(),
                label(k)
            ));
            b.set_child(Some(&l));
            if a["preset"] == *k {
                b.add_css_class("suggested-action")
            }
            let e = self.clone();
            b.connect_clicked(move |_| {
                {
                    let mut d = e.draft.borrow_mut();
                    let a = &mut d["appearance"];
                    for (field, v) in palette.as_object().unwrap() {
                        a[field] = v.clone()
                    }
                    a["enabled"] = json!(true);
                    a["preset"] = json!(k);
                }
                e.refresh();
                e.preview();
            });
            grid.attach(&b, i as i32 % 2, i as i32 / 2, 1, 1)
        }
        pages[1].append(&grid);
        for (k, v) in a.as_object().unwrap() {
            let page = match k.as_str() {
                "preset" | "enabled" | "wallpaperFile" => continue,
                "nativeTheme" => 1,
                k if k.starts_with("wallpaper")
                    || k.starts_with("gradient")
                    || k == "hideWallpaperPattern" =>
                {
                    4
                }
                _ if v.as_str().is_some_and(theme::color) => 2,
                "customCss" | "scrollbarWidth" | "panelBlur" => 5,
                _ if v.is_boolean() => 5,
                _ => 3,
            };
            pages[page].append(&self.field(k, v, true))
        }
        for (index, title) in [
            (1, "Import theme"),
            (1, "Export theme"),
            (1, "Reset theme"),
            (4, "Choose image"),
            (4, "Clear image"),
        ] {
            let b = gtk::Button::with_label(title);
            let e = self.clone();
            b.connect_clicked(move |_| e.file(title));
            pages[index].append(&b);
        }
        if let Some(name) = old {
            stack.set_visible_child_name(&name)
        }
    }
    fn file(self: &Rc<Self>, act: &str) {
        let Some(w) = self.win.upgrade() else { return };
        let dialog = gtk::FileDialog::builder().title(act).build();
        if act == "Reset theme" || act == "Clear image" {
            {
                let mut d = self.draft.borrow_mut();
                let a = &mut d["appearance"];
                if act == "Reset theme" {
                    *a = theme::DEFAULT.clone()
                } else {
                    a["wallpaperFile"] = json!("");
                    a["wallpaperMode"] = json!("default")
                }
            }
            self.refresh();
            self.preview();
            return;
        }
        let e = self.clone();
        if act == "Export theme" {
            dialog.set_initial_name(Some("whatsapp-linux-theme.json"));
            dialog.save(Some(&w), None::<&gio::Cancellable>, move |r| {
                if let Some(path) = r.ok().and_then(|f| f.path())
                    && let Err(err) = write_private(
                        &path,
                        &serde_json::to_vec_pretty(&e.draft.borrow()["appearance"]).unwrap(),
                    )
                {
                    e.shell.error(&err.to_string())
                }
            });
            return;
        }
        let image = act == "Choose image";
        dialog.open(Some(&w), None::<&gio::Cancellable>, move |r| {
            let Some(path) = r.ok().and_then(|f| f.path()) else {
                return;
            };
            if !path
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() < if image { 12_000_000 } else { 200_000 })
            {
                e.shell.error("Choose a smaller file.");
                return;
            }
            let Ok(data) = fs::read(&path) else {
                e.shell.error("Could not read file");
                return;
            };
            if image {
                let ext = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif")
                    || gtk::gdk::Texture::from_bytes(&glib::Bytes::from(&data)).is_err()
                {
                    e.shell.error("Choose a PNG, JPEG, WebP or GIF image.");
                    return;
                }
                let name = format!("wallpaper-{}.{}", glib::real_time(), ext);
                if let Err(err) = write_private(&dir().join(&name), &data) {
                    e.shell.error(&err.to_string());
                    return;
                }
                let mut d = e.draft.borrow_mut();
                let a = &mut d["appearance"];
                a["wallpaperFile"] = json!(name);
                a["wallpaperMode"] = json!("image");
                a["enabled"] = json!(true);
            } else if let Ok(mut theme @ V::Object(_)) = serde_json::from_slice(&data) {
                theme["wallpaperFile"] = json!("");
                e.draft.borrow_mut()["appearance"] = theme::clean(&theme);
            } else {
                e.shell.error("Invalid JSON theme");
                return;
            }
            e.refresh();
            e.preview();
        });
    }
}
pub fn show(s: &Rc<Shell>) {
    if let Some(w) = s.settings.upgrade() {
        w.present();
        return;
    }
    let win = gtk::Window::builder()
        .transient_for(&s.win)
        .destroy_with_parent(true)
        .application(&s.app)
        .title("WhatsApp Linux Settings")
        .default_width(680)
        .default_height(580)
        .build();
    s.settings.set(Some(&win));
    let stack = gtk::Stack::builder().hexpand(true).build();
    let sidebar = gtk::StackSidebar::new();
    sidebar.set_stack(&stack);
    let content = Row::new(Horizontal, 0);
    content.append(&sidebar);
    content.append(&stack);
    win.set_child(Some(&content));
    let header = gtk::HeaderBar::new();
    let save = gtk::Button::with_label("Save");
    save.add_css_class("suggested-action");
    header.pack_end(&save);
    win.set_titlebar(Some(&header));
    let editor = Rc::new(Editor {
        shell: s.clone(),
        draft: RefCell::new(s.p.borrow().clone()),
        win: win.downgrade(),
        stack: stack.downgrade(),
        timer: RefCell::new(None),
    });
    editor.refresh();
    let e = editor.clone();
    save.connect_clicked(move |_| {
        let mut p = e.draft.borrow().clone();
        p["window"] = e.shell.p.borrow()["window"].clone();
        if let Err(err) = autostart(&p) {
            e.shell.error(&err.to_string());
            return;
        }
        e.shell.p.replace(p);
        e.shell.save();
        if let Some(w) = e.win.upgrade() {
            w.close()
        }
    });
    win.connect_close_request(move |_| {
        if let Some(t) = editor.timer.take() {
            t.remove()
        }
        editor.shell.apply(&editor.shell.p.borrow());
        editor.shell.settings.set(None);
        let keep = editor.shell.p.borrow()["appearance"]["wallpaperFile"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if let Ok(entries) = fs::read_dir(dir()) {
            for file in entries.flatten() {
                let n = file.file_name();
                if n.to_string_lossy().starts_with("wallpaper-") && n.to_string_lossy() != keep {
                    let _ = fs::remove_file(file.path());
                }
            }
        }
        glib::Propagation::Proceed
    });
    win.present()
}
