use gtk::{gio, glib, prelude::*};
use ksni::{blocking::TrayMethods, menu::StandardItem};
pub struct Tray {
    pub unread: u32,
}
fn dispatch(action: &'static str) {
    glib::idle_add_once(move || {
        if let Some(a) = gio::Application::default() {
            a.activate_action(action, None)
        }
    });
}
pub fn unread(title: &str) -> u32 {
    title
        .trim()
        .strip_prefix('(')
        .and_then(|s| s.split_once(')'))
        .and_then(|(n, _)| n.parse().ok())
        .unwrap_or(0)
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        crate::ID.into()
    }
    fn title(&self) -> String {
        format!("{} · {} unread", crate::NAME, self.unread)
    }
    fn icon_name(&self) -> String {
        self.id()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.title(),
            ..Default::default()
        }
    }
    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        dispatch("open")
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [
            (format!("Open · {} unread", self.unread), "open"),
            ("Settings".into(), "settings"),
            ("Reload".into(), "reload"),
            ("Quit".into(), "quit"),
        ]
        .into_iter()
        .map(|(label, act)| {
            StandardItem {
                label,
                activate: Box::new(move |_, _| dispatch(act)),
                ..Default::default()
            }
            .into()
        })
        .collect()
    }
}
pub fn start() -> Option<ksni::blocking::Handle<Tray>> {
    Tray { unread: 0 }
        .spawn()
        .map_err(|e| eprintln!("Tray unavailable: {e}"))
        .ok()
}
#[test]
fn count() {
    assert_eq!(unread("(35) WhatsApp"), 35);
    assert_eq!(unread("WhatsApp"), 0)
}
