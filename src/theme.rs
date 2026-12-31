use base64::{Engine, engine::general_purpose::STANDARD};
use regex::Regex;
use serde_json::{Value as V, json};
use std::{fs, sync::LazyLock};
pub static DEFAULT: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/defaults.json")).unwrap());
pub static THEMES: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/themes.json")).unwrap());
pub static BOUNDS: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/bounds.json")).unwrap());
pub static OPTIONS: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../assets/options.json")).unwrap());
pub fn color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit())
}
pub fn clean(v: &V) -> V {
    let mut out = DEFAULT.clone();
    for (k, d) in out.as_object_mut().unwrap() {
        let x = &v[k];
        if let Some(b) = BOUNDS[k].as_array() {
            if let Some(n) = x.as_f64() {
                *d = json!(n.clamp(b[0].as_f64().unwrap(), b[1].as_f64().unwrap()));
            }
        } else if let Some(opts) = OPTIONS[k].as_array() {
            if opts.contains(x) {
                *d = x.clone()
            }
        } else if d.is_boolean() && x.is_boolean() {
            *d = x.clone()
        } else if let Some(s) = x.as_str() {
            if d.as_str().is_some_and(color) {
                if color(s) {
                    *d = x.clone()
                }
            } else if k == "wallpaperFile" {
                if s.starts_with("wallpaper-")
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
                {
                    *d = x.clone()
                }
            } else if d.is_string() {
                *d = json!(
                    s.chars()
                        .filter(|c| !c.is_control() || *c == '\n')
                        .take(if k == "customCss" { 50000 } else { 120 })
                        .collect::<String>()
                )
            }
        }
    }
    out
}
fn safe_css(s: &str) -> &str {
    static BLOCK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)@|\\|/\*|url\s*\(|image(-set)?\s*\(|src\s*\(").unwrap());
    if BLOCK.is_match(s) { "" } else { s }
}
fn expand(template: &str, a: &V) -> String {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{(\w+)\}\}").unwrap());
    TOKEN
        .replace_all(template, |c: &regex::Captures| {
            let k = &c[1];
            let v = &a[k];
            assert!(!v.is_null(), "unknown theme token {k}");
            v.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string())
        })
        .into_owned()
}
pub fn css(input: &V) -> String {
    let mut a = clean(input);
    if a["enabled"] != true {
        return String::new();
    }
    for (k, v) in a.clone().as_object().unwrap() {
        if let Some(s) = v.as_str().filter(|s| color(s)) {
            let rgb = [1, 3, 5]
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap().to_string())
                .join(", ");
            a[format!("{k}Rgb")] = json!(rgb);
        }
    }
    let s = |k: &str| a[k].as_str().unwrap_or_default();
    let wall = match s("wallpaperMode") {
        "gradient" => format!(
            "linear-gradient({}deg, {}, {})",
            a["gradientAngle"],
            s("gradientStart"),
            s("gradientEnd")
        ),
        "solid" => format!("linear-gradient({0}, {0})", s("wallpaperColor")),
        "image" => {
            let name = s("wallpaperFile");
            let path = crate::dir().join(name);
            let mime = match name.rsplit('.').next() {
                Some("jpg" | "jpeg") => "jpeg",
                Some("gif") => "gif",
                Some("webp") => "webp",
                _ => "png",
            };
            fs::read(path)
                .map(|b| format!("url(\"data:image/{mime};base64,{}\")", STANDARD.encode(b)))
                .unwrap_or_else(|_| "none".into())
        }
        _ => "none".into(),
    };
    let font = if s("customFontFamily").trim().is_empty() {
        s("fontFamily")
    } else {
        s("customFontFamily")
    };
    a["font"] = json!(serde_json::to_string(font).unwrap());
    a["wallpaper"] = json!(wall);
    for (key, source, factor) in [
        ("fontPercent", "fontScale", 100.),
        ("shadow", "shadowStrength", 0.01),
        ("inset", "wallpaperBlur", 2.),
    ] {
        a[key] = json!(a[source].as_f64().unwrap() * factor);
    }
    for (key, source, on, off) in [
        ("panelAlpha", "translucentPanels", "d9", "ff"),
        ("contrast", "highContrast", "contrast(1.18)", "none"),
        ("decoration", "underlineLinks", "underline", "inherit"),
        ("avatarFilter", "grayscaleAvatars", "grayscale(1)", "none"),
        (
            "monochromeIcons",
            "monochromeIcons",
            "filter: grayscale(1); color: {{accentColor}} !important;",
            "",
        ),
        (
            "hideWallpaperPattern",
            "hideWallpaperPattern",
            "[data-testid=\"conversation-panel-body\"]::before {display:none!important}",
            "",
        ),
        (
            "customScrollbars",
            "customScrollbars",
            "*{scrollbar-color:{{secondaryText}} transparent} ::-webkit-scrollbar{width:{{scrollbarWidth}}px;height:{{scrollbarWidth}}px} ::-webkit-scrollbar-thumb{background:{{secondaryText}};border-radius:999px}",
            "",
        ),
        (
            "reducedMotion",
            "reducedMotion",
            "*,*::before,*::after{animation-duration:.001ms!important;animation-iteration-count:1!important;transition-duration:.001ms!important;scroll-behavior:auto!important}",
            "",
        ),
    ] {
        a[key] = json!(if a[source] == true {
            expand(on, &a)
        } else {
            off.into()
        });
    }
    a["repeat"] = json!("no-repeat");
    if a["wallpaperSize"] == "tile" {
        a["wallpaperSize"] = json!("auto");
        a["repeat"] = json!("repeat");
    }
    a["wallpaperRules"] = json!(if a["wallpaperMode"] == "default" {
        String::new()
    } else {
        expand(include_str!("../assets/wallpaper.css"), &a)
    });
    a["customCss"] = json!(safe_css(a["customCss"].as_str().unwrap()));
    expand(include_str!("../assets/chat.css"), &a)
}
#[test]
fn palettes() {
    for p in THEMES.as_object().unwrap().values() {
        let mut a = clean(p);
        a["enabled"] = json!(true);
        a["wallpaperMode"] = json!("gradient");
        let s = css(&a);
        assert!(s.contains("linear-gradient"));
        assert!(!s.contains("{{"));
    }
}
#[test]
fn sanitize() {
    let a = clean(&json!({"wallpaperFile":"../../etc/passwd","accentColor":"red;","density":30}));
    assert_eq!(a["wallpaperFile"], "");
    assert_eq!(a["density"], 1.3);
    assert_eq!(safe_css("a{background:URL(x)}"), "");
    assert_eq!(a["accentColor"], DEFAULT["accentColor"]);
}
