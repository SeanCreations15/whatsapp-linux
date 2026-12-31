use super::*;
use url::Url;
use webkit6::{LoadEvent, NavigationPolicyDecision, NetworkSession, PolicyDecisionType, WebView};
pub fn deep(arg: &str) -> Option<String> {
    let u = Url::parse(arg).ok()?;
    if u.scheme() != "whatsapp" {
        return None;
    }
    let mut dest = Url::parse(HOME).ok()?;
    dest.set_path(
        format!(
            "{}/{}",
            u.host_str().unwrap_or(""),
            u.path().trim_start_matches('/')
        )
        .trim_matches('/'),
    );
    dest.set_query(u.query());
    dest.set_fragment(u.fragment());
    Some(dest.into())
}
fn trusted(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.host_str().is_some_and(|h| {
                ["whatsapp.com", "whatsapp.net"]
                    .iter()
                    .any(|base| h == *base || h.ends_with(&format!(".{base}")))
            })
    })
}
fn external(uri: &str) {
    if Url::parse(uri).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "mailto")) {
        let _ = gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>);
    }
}
fn protect(view: &WebView, win: &gtk::Window) {
    view.connect_decide_policy(|view, decision, kind| {
        if let Some(nav) = decision.downcast_ref::<NavigationPolicyDecision>()
            && let Some(action) = nav.navigation_action()
            && let Some(uri) = action.request().and_then(|r| r.uri())
        {
            if trusted(&uri)
                || uri == "about:blank"
                || uri.starts_with("blob:https://web.whatsapp.com/")
            {
                return false;
            }
            decision.ignore();
            if action.is_user_gesture() {
                if let Some(u) = deep(&uri) {
                    view.load_uri(&u)
                } else {
                    external(&uri)
                }
            }
            return true;
        }
        if kind == PolicyDecisionType::Response
            && let Some(r) = decision.downcast_ref::<webkit6::ResponsePolicyDecision>()
            && !r.is_mime_type_supported()
        {
            decision.download();
            return true;
        }
        false
    });
    let parent = win.downgrade();
    view.connect_create(move |v, a| {
        let uri = a.request()?.uri()?;
        if !trusted(&uri) && uri != "about:blank" {
            if a.is_user_gesture() {
                external(&uri)
            }
            return None;
        }
        let child = WebView::builder().related_view(v).build();
        let win = gtk::Window::builder()
            .title(NAME)
            .transient_for(&parent.upgrade()?)
            .destroy_with_parent(true)
            .default_width(850)
            .default_height(640)
            .child(&child)
            .build();
        protect(&child, &win);
        let weak = win.downgrade();
        child.connect_close(move |_| {
            if let Some(w) = weak.upgrade() {
                w.close()
            }
        });
        win.present();
        Some(child.upcast())
    });
    let parent = win.downgrade();
    view.connect_permission_request(move |v, r| {
        if !v.uri().is_some_and(|u| u.starts_with(HOME)) {
            r.deny();
            return true;
        }
        if r.is::<webkit6::NotificationPermissionRequest>() {
            r.allow();
            return true;
        }
        let kind = if r.is::<webkit6::UserMediaPermissionRequest>() {
            "camera, microphone or screen capture"
        } else if r.is::<webkit6::ClipboardPermissionRequest>() {
            "clipboard access"
        } else if r.is::<webkit6::DeviceInfoPermissionRequest>() {
            "media device information"
        } else {
            r.deny();
            return true;
        };
        let req = r.clone();
        gtk::AlertDialog::builder()
            .message(format!("Allow WhatsApp Web to use {kind}?"))
            .buttons(["Deny", "Allow"])
            .cancel_button(0)
            .build()
            .choose(
                parent.upgrade().as_ref(),
                None::<&gio::Cancellable>,
                move |res| {
                    if matches!(res, Ok(1)) {
                        req.allow()
                    } else {
                        req.deny()
                    }
                },
            );
        true
    });
}
pub fn create(app: &gtk::Application, win: &gtk::ApplicationWindow) -> (WebView, gtk::Stack) {
    let data = glib::user_data_dir().join(ID);
    let cache = glib::user_cache_dir().join(ID);
    fs::create_dir_all(&data).expect("profile directory");
    let session = NetworkSession::new(data.to_str(), cache.to_str());
    session.cookie_manager().unwrap().set_persistent_storage(
        data.join("cookies.sqlite").to_str().unwrap(),
        webkit6::CookiePersistentStorage::Sqlite,
    );
    let parent = win.downgrade();
    session.connect_download_started(move |_, d| {
        let parent = parent.clone();
        d.connect_decide_destination(move |d, name| {
            let Some(w) = parent.upgrade() else {
                d.cancel();
                return true;
            };
            let download = d.clone();
            let dialog = gtk::FileDialog::builder()
                .title("Save download")
                .initial_name(
                    Path::new(name)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("download"),
                )
                .build();
            dialog.save(Some(&w), None::<&gio::Cancellable>, move |r| {
                if let Some(path) = r.ok().and_then(|f| f.path()) {
                    download.set_allow_overwrite(true);
                    download.set_destination(&path.to_string_lossy())
                } else {
                    download.cancel()
                }
            });
            true
        });
    });
    let settings = webkit6::Settings::new();
    settings.set_enable_media_stream(true);
    settings.set_enable_webrtc(true);
    settings.set_enable_mediasource(true);
    let context = webkit6::WebContext::new();
    for path in [
        data.join("gst"),
        glib::user_config_dir().join("enchant/hunspell"),
    ] {
        if path.is_dir() {
            context.add_path_to_sandbox(&path, true)
        }
    }
    let view = WebView::builder()
        .web_context(&context)
        .network_session(&session)
        .settings(&settings)
        .build();
    protect(&view, win.upcast_ref());
    let app = app.clone();
    view.connect_show_notification(move |v, n| {
        if v.uri().is_some_and(|u| u.starts_with(HOME)) {
            let note = gio::Notification::new(n.title().as_deref().unwrap_or(NAME));
            note.set_body(n.body().as_deref());
            note.set_default_action("app.open");
            let id = n.id().to_string();
            app.send_notification(Some(&id), &note);
            let a = app.clone();
            n.connect_closed(move |_| a.withdraw_notification(&id));
        }
        true
    });
    let stack = gtk::Stack::new();
    stack.add_named(&view, Some("web"));
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 16);
    panel.set_halign(gtk::Align::Center);
    panel.set_valign(gtk::Align::Center);
    let icon = gtk::Image::from_icon_name("network-offline-symbolic");
    icon.set_pixel_size(48);
    panel.append(&icon);
    let title = gtk::Label::new(Some("Couldn’t load WhatsApp Web"));
    title.add_css_class("title-1");
    panel.append(&title);
    let msg = gtk::Label::builder()
        .selectable(true)
        .wrap(true)
        .max_width_chars(58)
        .build();
    panel.append(&msg);
    let retry = gtk::Button::with_label("Try again");
    retry.set_action_name(Some("app.reload"));
    retry.add_css_class("suggested-action");
    panel.append(&retry);
    let copy = gtk::Button::with_label("Copy diagnostics");
    let label = msg.clone();
    copy.connect_clicked(move |b| b.clipboard().set_text(&label.text()));
    panel.append(&copy);
    stack.add_named(&panel, Some("error"));
    let weak = stack.downgrade();
    view.connect_load_changed(move |_, ev| {
        if ev == LoadEvent::Started
            && let Some(stack) = weak.upgrade()
        {
            stack.set_visible_child_name("web")
        }
    });
    let weak = stack.downgrade();
    let notice = msg.clone();
    view.connect_web_process_terminated(move |_, reason| {
        if let Some(stack) = weak.upgrade() {
            notice.set_text(&format!(
                "WebKit stopped ({reason:?}). Reload to reconnect."
            ));
            stack.set_visible_child_name("error")
        }
    });
    let weak = stack.downgrade();
    view.connect_load_failed(move |_, _, _, err| {
        if err.matches(webkit6::NetworkError::Cancelled)
            || err.matches(webkit6::PolicyError::FrameLoadInterruptedByPolicyChange)
        {
            return true;
        }
        if let Some(stack) = weak.upgrade() {
            msg.set_text(&format!(
                "{} · {}\n{}",
                NAME,
                env!("CARGO_PKG_VERSION"),
                err.message()
            ));
            stack.set_visible_child_name("error")
        }
        true
    });
    (view, stack)
}
#[test]
fn navigation() {
    assert!(trusted(HOME));
    for u in [
        "http://web.whatsapp.com/",
        "https://whatsapp.com.evil.com",
        "https://web.whatsapp.com@evil.com",
        "file:///etc/passwd",
        "javascript:alert(1)",
    ] {
        assert!(!trusted(u))
    }
}
#[test]
fn links() {
    assert_eq!(
        deep("whatsapp://send?phone=123").unwrap(),
        "https://web.whatsapp.com/send?phone=123"
    );
    assert!(deep("whatsapp:////evil.org").unwrap().starts_with(HOME));
    assert!(deep("file:/tmp").is_none())
}
