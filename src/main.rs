mod prefs;
mod theme;
mod tray;
mod update;
mod web;
use gtk::{gio, glib, prelude::*};
use serde_json::{Value as V, json};
use std::{
    cell::RefCell,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    rc::Rc,
};
use webkit6::prelude::*;
const ID: &str = "io.github.SeanCreations15.WhatsAppLinux";
const HOME: &str = "https://web.whatsapp.com/";
const NAME: &str = "WhatsApp Linux";
fn dir() -> PathBuf {
    glib::user_config_dir().join(ID)
}
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".whatsapp-{}-{}",
        std::process::id(),
        glib::monotonic_time()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(tmp, path)
}
fn load() -> V {
    let mut p = json!({"automaticUpdates":true,"closeBehavior":"ask","launchAtLogin":false,"startHidden":false,"spellcheck":true,"spellcheckLanguage":"en_GB","appearance":*theme::DEFAULT,"window":{"width":1200,"height":800,"maximized":false,"zoomFactor":1.0}});
    if let Ok(data) = fs::read(dir().join("settings.json"))
        && let Ok(old) = serde_json::from_slice::<V>(&data)
    {
        for (key, item) in p.as_object_mut().unwrap() {
            if std::mem::discriminant(item) == std::mem::discriminant(&old[key]) {
                *item = old[key].clone()
            }
        }
        p["appearance"] = theme::clean(&p["appearance"]);
    }
    p
}
fn autostart(p: &V) -> std::io::Result<()> {
    let path = glib::user_config_dir()
        .join("autostart")
        .join(format!("{ID}.desktop"));
    if p["launchAtLogin"] != true {
        if path.exists() {
            fs::remove_file(path)?
        }
        return Ok(());
    }
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_exe()?);
    let file = exe
        .to_string_lossy()
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('%', "%%")
        .replace('$', "\\\\$")
        .replace('\x60', "\\\\\x60");
    let arg = if p["startHidden"] == true {
        " --hidden"
    } else {
        ""
    };
    write_private(&path,format!("[Desktop Entry]\nType=Application\nName={NAME}\nExec=\"{file}\"{arg}\nIcon={ID}\nTerminal=false\n").as_bytes())
}
struct Shell {
    updater: Option<Rc<update::Updater>>,
    app: gtk::Application,
    win: gtk::ApplicationWindow,
    view: webkit6::WebView,
    p: RefCell<V>,
    tray: Option<ksni::blocking::Handle<tray::Tray>>,
    settings: glib::WeakRef<gtk::Window>,
}
impl Shell {
    fn save(&self) {
        let mut p = self.p.borrow_mut();
        let (w, h) = self.win.default_size();
        if !self.win.is_maximized() && w >= 600 && h >= 480 {
            p["window"]["width"] = json!(w);
            p["window"]["height"] = json!(h)
        }
        p["window"]["maximized"] = json!(self.win.is_maximized());
        p["window"]["zoomFactor"] = json!(self.view.zoom_level());
        if let Err(e) = write_private(
            &dir().join("settings.json"),
            &serde_json::to_vec_pretty(&*p).unwrap(),
        ) {
            self.error(&e.to_string())
        }
    }
    fn error(&self, msg: &str) {
        gtk::AlertDialog::builder()
            .message("WhatsApp Linux")
            .detail(msg)
            .build()
            .show(Some(&self.win))
    }
    fn apply(&self, p: &V) {
        let ctx = self.view.web_context().unwrap();
        ctx.set_spell_checking_enabled(p["spellcheck"] == true);
        let lang = p["spellcheckLanguage"]
            .as_str()
            .unwrap_or("en_GB")
            .replace('-', "_");
        ctx.set_spell_checking_languages(&[&lang]);
        let a = &p["appearance"];
        if let Some(settings) = gtk::Settings::default() {
            let mode = a["nativeTheme"].as_str().unwrap_or("system");
            if settings.has_property("gtk-interface-color-scheme") {
                if mode == "system" {
                    settings.reset_property("gtk-interface-color-scheme");
                } else {
                    let key = "gtk-interface-color-scheme";
                    if let Some(v) =
                        glib::EnumClass::with_type(settings.property_value(key).type_())
                            .and_then(|class| class.to_value_by_nick(mode))
                    {
                        settings.set_property_from_value(key, &v);
                    }
                }
            } else if mode == "system" {
                settings.reset_property("gtk-application-prefer-dark-theme");
            } else {
                settings.set_gtk_application_prefer_dark_theme(mode == "dark");
            }
        }
        let manager = self.view.user_content_manager().unwrap();
        manager.remove_all_style_sheets();
        let css = theme::css(a);
        if !css.is_empty() {
            manager.add_style_sheet(&webkit6::UserStyleSheet::new(
                &css,
                webkit6::UserContentInjectedFrames::TopFrame,
                webkit6::UserStyleLevel::User,
                &["https://web.whatsapp.com/*"],
                &[],
            ))
        }
    }
    fn action(self: &Rc<Self>, act: &str) {
        match act {
            "open" => self.win.present(),
            "quit" => {
                self.save();
                self.app.quit()
            }
            "reload" => self.view.load_uri(HOME),
            "settings" => prefs::show(self),
            "in" | "out" | "reset" => {
                let z = self.view.zoom_level();
                self.view.set_zoom_level(
                    match act {
                        "in" => z + 0.1,
                        "out" => z - 0.1,
                        _ => 1.,
                    }
                    .clamp(0.5, 2.),
                );
                self.save()
            }
            _ => (),
        }
    }
    fn close(self: &Rc<Self>) {
        self.save();
        let behavior = self.p.borrow()["closeBehavior"].clone();
        if behavior == "quit" || self.tray.is_none() {
            self.app.quit();
            return;
        }
        if behavior == "tray" {
            self.win.set_visible(false);
            return;
        }
        let s = self.clone();
        gtk::AlertDialog::builder()
            .message("Keep WhatsApp running?")
            .detail("Remember this choice when closing the window. You can change it in Settings.")
            .buttons(["Cancel", "Keep in tray", "Quit"])
            .cancel_button(0)
            .build()
            .choose(Some(&self.win), None::<&gio::Cancellable>, move |r| {
                if let Ok(i @ (1 | 2)) = r {
                    s.p.borrow_mut()["closeBehavior"] = json!(if i == 1 { "tray" } else { "quit" });
                    s.close()
                }
            });
    }
    fn new(app: &gtk::Application) -> Rc<Self> {
        let p = load();
        let w = &p["window"];
        let win = gtk::ApplicationWindow::builder()
            .application(app)
            .title(NAME)
            .icon_name(ID)
            .default_width(w["width"].as_i64().unwrap_or(1200).clamp(600, 10000) as i32)
            .default_height(w["height"].as_i64().unwrap_or(800).clamp(480, 10000) as i32)
            .build();
        win.set_size_request(600, 480);
        if w["maximized"] == true {
            win.maximize()
        }
        let (view, content) = web::create(app, &win);
        win.set_child(Some(&content));
        view.set_zoom_level(w["zoomFactor"].as_f64().unwrap_or(1.).clamp(0.5, 2.));
        let s = Rc::new(Self {
            updater: update::Updater::installed(),
            win,
            view,
            app: app.clone(),
            tray: tray::start(),
            p: RefCell::new(p),
            settings: glib::WeakRef::new(),
        });
        let header = gtk::HeaderBar::new();
        for (name, icon, tip) in [
            ("reload", "view-refresh-symbolic", "Reload (Ctrl+R)"),
            ("settings", "emblem-system-symbolic", "Settings (Ctrl+,)"),
        ] {
            let b = gtk::Button::from_icon_name(icon);
            b.set_tooltip_text(Some(tip));
            b.set_action_name(Some(&format!("app.{name}")));
            if name == "reload" {
                header.pack_start(&b)
            } else {
                header.pack_end(&b)
            }
        }
        let menu = gio::Menu::new();
        for (label, action) in [
            ("Zoom in", "in"),
            ("Zoom out", "out"),
            ("Actual size", "reset"),
            ("Quit", "quit"),
        ] {
            menu.append(Some(label), Some(&format!("app.{action}")))
        }
        header.pack_end(
            &gtk::MenuButton::builder()
                .icon_name("open-menu-symbolic")
                .menu_model(&menu)
                .build(),
        );
        s.win.set_titlebar(Some(&header));
        for (act, keys) in [
            ("open", &[][..]),
            ("quit", &["<Ctrl>q"]),
            ("reload", &["<Ctrl>r", "F5"]),
            ("settings", &["<Ctrl>comma"]),
            ("in", &["<Ctrl>plus", "<Ctrl>equal"]),
            ("out", &["<Ctrl>minus"]),
            ("reset", &["<Ctrl>0"]),
        ] {
            let a = gio::SimpleAction::new(act, None);
            let weak = Rc::downgrade(&s);
            a.connect_activate(move |_, _| {
                if let Some(s) = weak.upgrade() {
                    s.action(act)
                }
            });
            app.add_action(&a);
            app.set_accels_for_action(&format!("app.{act}"), keys);
        }
        let weak = Rc::downgrade(&s);
        s.win.connect_close_request(move |_| {
            if let Some(s) = weak.upgrade() {
                s.close()
            }
            glib::Propagation::Stop
        });
        let weak = Rc::downgrade(&s);
        s.view.connect_title_notify(move |v| {
            if let Some(s) = weak.upgrade() {
                let title = v.title().unwrap_or_default();
                let count = tray::unread(&title);
                let label = if count > 0 {
                    format!("({count}) {NAME}")
                } else {
                    NAME.to_owned()
                };
                s.win.set_title(Some(&label));
                if let Some(h) = &s.tray {
                    h.update(|t| t.unread = count);
                }
            }
        });
        s.apply(&s.p.borrow());
        s
    }
}
fn main() -> glib::ExitCode {
    glib::set_application_name(NAME);
    let app = gtk::Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let instance = RefCell::new(None::<Rc<Shell>>);
    app.connect_activate(|a| a.activate_action("open", None));
    app.connect_command_line(move |app, cmd| {
        let args = cmd.arguments();
        let mut current = instance.borrow_mut();
        let first = current.is_none();
        let s = current.get_or_insert_with(|| Shell::new(app));
        if first {
            update::schedule(s);
        }
        let link = args
            .iter()
            .find_map(|arg| web::deep(&arg.to_string_lossy()));
        if first || link.is_some() {
            s.view.load_uri(link.as_deref().unwrap_or(HOME))
        }
        if !args.iter().any(|x| x == "--hidden") || s.tray.is_none() || link.is_some() {
            s.win.present()
        }
        if args.iter().any(|x| x == "--settings") {
            s.action("settings")
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

#[cfg(test)]
mod integration {
    use super::*;
    fn wait(condition: impl Fn() -> bool) {
        let start = std::time::Instant::now();
        while !condition() {
            assert!(
                start.elapsed().as_secs() < 20,
                "timed out waiting for WebKit"
            );
            glib::MainContext::default().iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    fn click(widget: &gtk::Widget, name: &str) -> bool {
        if let Some(b) = widget.downcast_ref::<gtk::Button>()
            && b.label().as_deref() == Some(name)
        {
            b.emit_clicked();
            return true;
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            if click(&c, name) {
                return true;
            }
            child = c.next_sibling()
        }
        false
    }
    #[test]
    #[ignore = "requires an isolated XDG profile, D-Bus and a display"]
    fn desktop() {
        assert!(dir().starts_with(std::env::temp_dir()));
        gtk::init().unwrap();
        let app = gtk::Application::builder()
            .application_id("io.github.SeanCreations15.TestShell")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gio::Cancellable>).unwrap();
        let s = Shell::new(&app);
        s.win.present();
        s.view.load_html(
            "<title>(12) WhatsApp</title><textarea>hello</textarea>",
            Some(HOME),
        );
        wait(|| s.view.title().is_some_and(|t| t.contains("(12)")));
        assert_eq!(s.win.title().unwrap(), "(12) WhatsApp Linux");
        s.action("in");
        assert!(s.view.zoom_level() > 1.0);
        s.action("settings");
        let w = s.settings.upgrade().unwrap();
        s.action("settings");
        assert_eq!(s.settings.upgrade().unwrap(), w);
        assert!(click(w.upcast_ref(), "Reset theme"));
        assert!(click(w.upcast_ref(), "Reset theme"));
        assert!(click(w.upcast_ref(), "Save"));
        assert!(s.settings.upgrade().is_none());
        assert_eq!(load()["window"]["zoomFactor"], 1.1);
        let mut p = load();
        p["appearance"]["enabled"] = json!(true);
        p["appearance"]["nativeTheme"] = json!("dark");
        p["spellcheck"] = json!(false);
        s.apply(&p);
        assert!(!s.view.web_context().unwrap().is_spell_checking_enabled());
        let js = "JSON.stringify([typeof window.require,typeof window.whatsappLinux,typeof navigator.mediaDevices?.getUserMedia,typeof navigator.mediaDevices?.getDisplayMedia,getComputedStyle(document.documentElement).getPropertyValue('--WAL-accent')])";
        let result = glib::MainContext::default()
            .block_on(s.view.evaluate_javascript_future(js, None, None))
            .unwrap()
            .to_str();
        println!("Remote APIs and theme {result}");
        assert!(result.starts_with("[\"undefined\",\"undefined\""));
        assert!(result.contains("#1daa61"));
        p["launchAtLogin"] = json!(true);
        p["startHidden"] = json!(true);
        autostart(&p).unwrap();
        let startup = glib::user_config_dir()
            .join("autostart")
            .join(format!("{ID}.desktop"));
        assert!(fs::read_to_string(&startup).unwrap().contains("--hidden"));
        autostart(&load()).unwrap();
        assert!(!startup.exists());
        if std::env::var_os("WHATSAPP_CHECK_LOGIN").is_some() {
            s.view.load_uri(HOME);
            wait(|| s.view.estimated_load_progress() >= 1.0 && !s.view.is_loading());
            for _ in 0..30 {
                let check=glib::MainContext::default().block_on(s.view.evaluate_javascript_future("document.querySelector('canvas')!==null && /scan|link with phone/i.test(document.body.innerText)",None,None)).unwrap();
                if check.to_boolean() {
                    println!("QR login loaded");
                    return;
                }
                glib::MainContext::default()
                    .block_on(glib::timeout_future(std::time::Duration::from_millis(500)));
            }
            panic!("no QR login page")
        }
    }
}
