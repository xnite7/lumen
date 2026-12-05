//! couch's look, from the webview's base.css: OLED black, warm white text,
//! neon pink and lamp amber.
use gpui::{rgb, rgba, Hsla, Rgba};

#[cfg(not(target_os = "macos"))]
pub const FONT: &str = "Satoshi";
/// On the Mac: the system's own font (San Francisco, with SF Arabic).
#[cfg(target_os = "macos")]
pub const FONT: &str = ".SystemUIFont";

static CHOSEN: std::sync::OnceLock<gpui::SharedString> = std::sync::OnceLock::new();

/// The font the app is drawn in: the one above if this machine can really draw with it, else the next that can.
/// (Asking a Mac for its system font by name fails on some macOS versions, and then nothing has any text at all.)
pub fn font() -> gpui::SharedString {
    CHOSEN.get().cloned().unwrap_or_else(|| FONT.into())
}

/// Picks the font, once, after the bundled fonts are loaded.
pub fn choose_font(cx: &mut gpui::App) {
    let ts = cx.text_system().clone();
    // (a name the system doesn't have quietly becomes the fallback font: that's how a missing one shows itself)
    let missing = ts.resolve_font(&gpui::font("couch-no-such-font"));
    let works = |name: &str| -> bool {
        let id = ts.resolve_font(&gpui::font(name.to_string()));
        if id == missing && name != "Satoshi" {
            return false;
        }
        ts.advance(id, gpui::px(16.), 'a').map(|s| s.width > gpui::px(1.)).unwrap_or(false)
    };
    let tries: &[&str] = if cfg!(target_os = "macos") {
        &[FONT, ".AppleSystemUIFont", "SF Pro Text", "SF Pro", "Helvetica Neue", "Satoshi"]
    } else {
        &[FONT, "Satoshi", "Segoe UI"]
    };
    let pick = tries.iter().find(|n| works(n)).copied().unwrap_or("Satoshi");
    eprintln!("couch: drawing text in {pick}");
    let _ = CHOSEN.set(pick.into());
}

/// How text is drawn: "sharp" (ClearType, colour fringes on some screens),
/// "smooth" (grayscale, soft edges; the default) or "auto" (what Windows is set to).
pub fn text_mode() -> String {
    couch::state::try_get().and_then(|s| s.core.db.get::<String>("gpui_text_mode")).unwrap_or_else(|| "smooth".into())
}
pub fn apply_text_mode(cx: &mut gpui::App) {
    cx.set_text_rendering_mode(match text_mode().as_str() {
        "sharp" => gpui::TextRenderingMode::Subpixel,
        "smooth" => gpui::TextRenderingMode::Grayscale,
        _ => gpui::TextRenderingMode::PlatformDefault,
    });
}

pub fn bg() -> Rgba {
    rgb(0x000000)
}
pub fn surface() -> Rgba {
    rgb(0x0a0809)
}
pub fn surface2() -> Rgba {
    rgb(0x141113)
}
pub fn text() -> Rgba {
    rgb(0xf4eaf0)
}
/// label-2 / label-3: warm white at 60% / 34%
pub fn label2() -> Rgba {
    rgba(0xf4eaf099)
}
pub fn label3() -> Rgba {
    rgba(0xf4eaf057)
}
pub fn neon() -> Rgba {
    rgb(0xe0309a)
}
pub fn neon_soft() -> Rgba {
    rgb(0xff6ec4)
}
pub fn lamp() -> Rgba {
    rgb(0xffb25c)
}
pub fn white(a: f32) -> Hsla {
    let mut c: Hsla = text().into();
    c.a = a;
    c
}
pub fn black(a: f32) -> Hsla {
    let mut c: Hsla = rgb(0x000000).into();
    c.a = a;
    c
}

/// page side padding (the webview's --gutter on a wide window)
pub const GUTTER: f32 = 56.0;
