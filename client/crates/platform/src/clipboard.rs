//! The system clipboard with plain text and HTML (`Y4`, T8.6.6). On macOS and Windows it is the
//! one Slint uses there (`arboard`); on Android and iOS the editor's clipboard comes with the
//! mobile editor (T8.6.8), and until then nothing is read or written here.

/// What the clipboard holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub text: Option<String>,
    pub html: Option<String>,
}

/// The clipboard's text and HTML, whichever it has. Nothing is logged of them.
#[must_use]
pub fn read() -> Contents {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            tracing::warn!("the clipboard cannot be opened");
            return Contents::default();
        };
        let html = clipboard.get().html().ok().filter(|html| !html.is_empty());
        let text = clipboard.get_text().ok().filter(|text| !text.is_empty());
        Contents { text, html }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Contents::default()
    }
}

/// Puts text on the clipboard, with HTML beside it when given.
pub fn write(text: &str, html: Option<&str>) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            tracing::warn!("the clipboard cannot be opened");
            return;
        };
        let written = match html {
            Some(html) => clipboard.set_html(html, Some(text)),
            None => clipboard.set_text(text),
        };
        if written.is_err() {
            tracing::warn!("the clipboard did not take the text");
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (text, html);
    }
}
