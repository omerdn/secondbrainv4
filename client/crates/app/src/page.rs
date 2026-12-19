//! What a page in the editor needs from the system, wherever it is shown: the keyboard's
//! conventions, the clipboard (`Y4`) and the browser for links.

use client_editor::caret::Keys;
use client_editor::view::PageView;
use client_ui::editor::PageEditor;
use slint::ComponentHandle;

/// The platform's keyboard conventions.
#[must_use]
pub fn keys() -> Keys {
    if cfg!(any(target_os = "macos", target_os = "ios")) {
        Keys::Apple
    } else {
        Keys::Other
    }
}

/// The system clipboard (`Y4`) and the browser for links in the page.
pub fn connect_system<W>(view: &PageView<W>)
where
    W: ComponentHandle + 'static,
    for<'a> PageEditor<'a>: slint::Global<'a, W>,
{
    view.set_clipboard(std::rc::Rc::new(SystemClipboard));
    view.on_open_link(|address| {
        client_platform::open_link(address);
    });
}

struct SystemClipboard;

impl client_editor::clip::Clipboard for SystemClipboard {
    fn read(&self) -> client_editor::clip::Clip {
        let contents = client_platform::clipboard::read();
        client_editor::clip::Clip {
            text: contents.text,
            html: contents.html,
        }
    }

    fn write(&self, clip: &client_editor::clip::Clip) {
        client_platform::clipboard::write(
            clip.text.as_deref().unwrap_or_default(),
            clip.html.as_deref(),
        );
    }
}
