use super::*;
use std::{
    cell::Cell,
    io::{self, Error, Read},
    os::unix::fs::{MetadataExt, PermissionsExt},
    process::{Command, Stdio},
};

const RELEASES: &str = "https://github.com/SeanCreations15/whatsapp-linux/releases";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next()?;
        *n = part.parse().ok()?;
        if n.to_string() != part {
            return None;
        }
    }
    parts.next().is_none().then_some(numbers)
}

fn manifest(text: &str) -> Option<(&str, &str, &str)> {
    let (hash, file) = text.trim_end().split_once("  ")?;
    let tag = file
        .strip_prefix("WhatsApp-Linux-")?
        .strip_suffix("-x86_64.AppImage")?;
    version(tag)?;
    (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some((tag, file, hash))
}

// Never accept a download URL from remote metadata. Limit the body even on
// chunked transfers and ignore per-user curl options (including output paths).
fn fetch(path: &str, limit: u64) -> io::Result<Vec<u8>> {
    let mut child = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
        ])
        .arg(format!("{RELEASES}/{path}"))
        .stdout(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|_| Error::other("Could not start curl. Install curl to check for updates."))?;
    let mut data = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut data);
    let status = child.wait()?;
    read?;
    if !status.success() || data.len() as u64 > limit {
        return Err(Error::other("GitHub download failed. Try again later."));
    }
    Ok(data)
}

fn digest(bytes: &[u8]) -> String {
    glib::compute_checksum_for_data(glib::ChecksumType::Sha256, bytes)
        .unwrap()
        .to_string()
}

fn replace(path: &Path, original: (u64, u64), bytes: &[u8], expected: &str) -> io::Result<()> {
    if !bytes.starts_with(b"\x7fELF\x02\x01\x01\0AI\x02")
        || bytes.get(18..20) != Some(&[62, 0])
        || digest(bytes) != expected
    {
        return Err(Error::other(
            "AppImage verification failed. The installed version was kept.",
        ));
    }
    let parent = path.parent().unwrap();
    let stage = tempfile::tempdir_in(parent)?;
    let new = stage.path().join("update");
    let mut file = fs::File::create_new(&new)?;
    file.write_all(bytes)?;
    file.set_permissions(fs::Permissions::from_mode(0o755))?;
    file.sync_all()?;
    drop(file);
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || (meta.dev(), meta.ino()) != original {
        return Err(Error::other(
            "The installed file changed. Restart before checking again.",
        ));
    }
    let backup = stage.path().join("previous");
    fs::hard_link(path, &backup)?;
    fs::rename(backup, path.with_extension("AppImage.previous"))?;
    fs::rename(new, path)
}

fn check(path: &Path, original: (u64, u64), current: &str) -> io::Result<Option<String>> {
    let sums = fetch("latest/download/SHA256SUMS", 4096)?;
    let (tag, name, hash) = std::str::from_utf8(&sums)
        .ok()
        .and_then(manifest)
        .ok_or_else(|| Error::other("Unexpected GitHub release metadata."))?;
    if version(tag) <= version(current) {
        return Ok(None);
    }
    let bytes = fetch(&format!("download/v{tag}/{name}"), 64 * 1024 * 1024)?;
    replace(path, original, &bytes, hash)?;
    Ok(Some(tag.into()))
}

pub struct Updater {
    path: PathBuf,
    original: (u64, u64),
    status: RefCell<String>,
    label: glib::WeakRef<gtk::Label>,
    busy: Cell<bool>,
    ready: Cell<bool>,
}

impl Updater {
    pub fn installed() -> Option<Rc<Self>> {
        let path = glib::home_dir().join("Applications/WhatsApp-Linux.AppImage");
        if std::env::var_os("APPIMAGE")? != path || !cfg!(target_arch = "x86_64") {
            return None;
        }
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        Some(Rc::new(Self {
            path,
            original: (meta.dev(), meta.ino()),
            status: RefCell::new(format!("Version {VERSION}")),
            label: glib::WeakRef::new(),
            busy: Cell::new(false),
            ready: Cell::new(false),
        }))
    }

    fn show(&self, text: String) {
        if let Some(label) = self.label.upgrade() {
            label.set_text(&text);
        }
        self.status.replace(text);
    }

    pub fn controls(self: &Rc<Self>, page: &gtk::Box) {
        let button = gtk::Button::with_label("Check for updates now");
        let u = self.clone();
        button.connect_clicked(move |_| u.start());
        page.append(&button);
        let label = gtk::Label::builder()
            .wrap(true)
            .xalign(0.)
            .label(&*self.status.borrow())
            .build();
        self.label.set(Some(&label));
        page.append(&label);
    }

    fn start(self: &Rc<Self>) {
        if self.ready.get() || self.busy.replace(true) {
            return;
        }
        self.show("Checking GitHub for updates…".into());
        let path = self.path.clone();
        let original = self.original;
        let u = self.clone();
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || check(&path, original, VERSION)).await;
            u.busy.set(false);
            match result {
                Ok(Ok(Some(tag))) => {
                    u.ready.set(true);
                    let text = format!(
                        "Version {tag} installed. Quit and reopen WhatsApp Linux to use it."
                    );
                    u.show(text.clone());
                    let note = gio::Notification::new("WhatsApp Linux updated");
                    note.set_body(Some(&text));
                    if let Some(app) = gio::Application::default() {
                        app.send_notification(Some("app-update"), &note);
                    }
                }
                Ok(Ok(None)) => u.show(format!("Version {VERSION} is up to date.")),
                Ok(Err(err)) => u.show(format!("Update failed. {err}")),
                Err(_) => u.show("Could not check for updates.".into()),
            }
        });
    }
}

pub fn schedule(shell: &Rc<Shell>) {
    let Some(updater) = shell.updater.clone() else {
        return;
    };
    if std::env::var_os("WHATSAPP_DISABLE_AUTO_UPDATE").is_some() {
        return;
    }
    if shell.p.borrow()["automaticUpdates"] == true {
        updater.start();
    }
    let weak = Rc::downgrade(shell);
    glib::timeout_add_seconds_local(86400, move || {
        let Some(shell) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if shell.p.borrow()["automaticUpdates"] == true {
            updater.start();
        }
        glib::ControlFlow::Continue
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_only() {
        let hash = "a".repeat(64);
        let valid = format!("{hash}  WhatsApp-Linux-1.10.0-x86_64.AppImage\n");
        assert_eq!(manifest(&valid).unwrap().0, "1.10.0");
        assert!(version("1.10.0") > version("1.9.9"));
        assert!(version("1.0.0") < version(VERSION));
        for bad in ["1.0.0-rc1", "../../x", "2.0", "01.0.0", "1.0.1.2", "1.0.+2"] {
            assert!(manifest(&valid.replace("1.10.0", bad)).is_none());
        }
        for bad in [
            valid.replace("x86_64", "arm64"),
            valid.repeat(2),
            valid.replace(&hash, "bad"),
        ] {
            assert!(manifest(&bad).is_none());
        }
    }

    fn fixture() -> (tempfile::TempDir, PathBuf, (u64, u64)) {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("WhatsApp-Linux.AppImage");
        fs::write(&path, b"original").unwrap();
        let meta = path.metadata().unwrap();
        (tmp, path, (meta.dev(), meta.ino()))
    }

    const IMAGE: &[u8] = b"\x7fELF\x02\x01\x01\0AI\x02\0\0\0\0\0\x03\0\x3e\0example";

    #[test]
    fn verified_swap_and_rollback() {
        let (_tmp, path, id) = fixture();
        assert!(replace(&path, id, IMAGE, &digest(b"corrupt")).is_err());
        assert!(replace(&path, id, b"html", &digest(b"html")).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        replace(&path, id, IMAGE, &digest(IMAGE)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), IMAGE);
        assert_ne!(path.metadata().unwrap().mode() & 0o100, 0);
        assert!(replace(&path, id, IMAGE, &digest(IMAGE)).is_err());
        fs::rename(path.with_extension("AppImage.previous"), &path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"original");
    }

    #[test]
    fn backup_failure_leaves_original() {
        let (_tmp, path, id) = fixture();
        fs::create_dir(path.with_extension("AppImage.previous")).unwrap();
        assert!(replace(&path, id, IMAGE, &digest(IMAGE)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
    }

    #[test]
    #[ignore = "downloads the latest public release to a temporary directory"]
    fn live_upgrade() {
        let (_tmp, path, id) = fixture();
        let tag = check(&path, id, "0.0.0").unwrap().unwrap();
        println!("Verified GitHub v{tag}");
        let meta = path.metadata().unwrap();
        assert_eq!(check(&path, (meta.dev(), meta.ino()), &tag).unwrap(), None);
        assert_eq!(
            fs::read(path.with_extension("AppImage.previous")).unwrap(),
            b"original"
        );
    }
}
