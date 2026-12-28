//! The one dark look: mockup B's style sheet and its font, sized by the system's text size. SPDX-License-Identifier: GPL-3.0-only

use gtk4::{gdk, glib};
use std::ffi::CString;
use std::path::Path;

const CSS: &str = include_str!("style.css");

#[link(name = "fontconfig")]
unsafe extern "C" {
    fn FcConfigAppFontAddFile(config: *mut std::ffi::c_void, file: *const u8) -> i32;
}

/// Makes Foyer's own font known to this program. Call before GTK starts.
pub fn add_fonts(image: Option<&Path>) {
    let data = Path::new("usr/share/lutris-console/nxe/nxe/fonts");
    let dirs = [image.map(|i| i.join(data)), Some(Path::new("/").join(data))];
    for dir in dirs.into_iter().flatten() {
        let mut found = false;
        for file in ["TitilliumWeb-Regular.ttf", "TitilliumWeb-SemiBold.ttf"] {
            let Ok(path) = CString::new(dir.join(file).into_os_string().into_encoded_bytes())
            else {
                continue;
            };
            // SAFETY: a NUL-terminated path, and null means the current configuration.
            found |=
                unsafe { FcConfigAppFontAddFile(std::ptr::null_mut(), path.as_ptr().cast()) } != 0;
        }
        if found {
            break;
        }
    }
}

/// `14tx` becomes `14px` times the text size.
pub fn sized(css: &str, scale: f64) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("tx") {
        let before = &rest[..at];
        let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let ends = rest[at + 2..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '-');
        if digits > 0 && ends {
            let number: f64 = before[before.len() - digits..].parse().unwrap_or(14.0);
            out.push_str(&before[..before.len() - digits]);
            out.push_str(&format!("{:.1}px", number * scale));
        } else {
            out.push_str(&rest[..at + 2]);
        }
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// The system's text size as a factor of the usual 96 dpi.
pub fn text_scale(settings: &gtk4::Settings) -> f64 {
    let dpi = settings.gtk_xft_dpi();
    if dpi <= 0 {
        1.0
    } else {
        (f64::from(dpi) / (96.0 * 1024.0)).clamp(0.8, 2.5)
    }
}

/// Loads the look and keeps it in step with the text size; `changed` hears every new factor.
pub fn install(fixed: Option<f64>, changed: impl Fn(f64) + 'static) {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let settings = gtk4::Settings::default();
    if let Some(s) = &settings {
        s.set_gtk_application_prefer_dark_theme(true);
        s.set_gtk_enable_animations(true);
    }
    let provider = gtk4::CssProvider::new();
    provider.connect_parsing_error(|_, section, error| {
        glib::g_warning!("foyer-setup", "style: {} {}", section.to_str(), error);
    });
    // Above anything a user's own style sheet could say.
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_USER + 10,
    );
    let load = move |settings: Option<&gtk4::Settings>| {
        let scale = fixed.unwrap_or_else(|| settings.map_or(1.0, text_scale));
        provider.load_from_string(&sized(CSS, scale));
        changed(scale);
    };
    load(settings.as_ref());
    if let Some(s) = &settings {
        s.connect_gtk_xft_dpi_notify(move |s| load(Some(s)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_grow_with_the_text() {
        assert_eq!(
            sized("a { font-size: 14tx; }", 1.5),
            "a { font-size: 21.0px; }"
        );
        assert_eq!(
            sized("button.tx-a { x: 1px }", 2.0),
            "button.tx-a { x: 1px }"
        );
        assert!(!sized(CSS, 1.0).contains("tx;"));
    }
}
