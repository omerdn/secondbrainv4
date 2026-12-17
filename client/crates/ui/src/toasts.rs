//! What is told for a moment at the bottom of the window, like "Görev tamamlandı" with "Geri al"
//! (T8.3.4). Every feature gets a clone from the shell.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::generated::{ToastRow, ToastTone, Toasts as Shown};

/// Older ones make room.
const MOST: usize = 3;
/// Counted again from the start after someone had the pointer on one.
const TIME: Duration = Duration::from_secs(5);

/// One message, already in the language of the user.
pub struct Toast {
    tone: ToastTone,
    message: SharedString,
    action: Option<(SharedString, Box<dyn FnOnce()>)>,
}

impl Toast {
    /// Something to know.
    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Info, message.into())
    }

    /// Something worked.
    pub fn done(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Done, message.into())
    }

    /// Something did not work.
    pub fn failed(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Failed, message.into())
    }

    fn new(tone: ToastTone, message: SharedString) -> Self {
        Self {
            tone,
            message,
            action: None,
        }
    }

    /// One thing to do about it, like "Geri al". It must also be possible elsewhere: the message is
    /// gone after a few seconds.
    #[must_use]
    pub fn action(mut self, label: impl Into<SharedString>, run: impl FnOnce() + 'static) -> Self {
        self.action = Some((label.into(), Box::new(run)));
        self
    }
}

/// The messages of a window. Used on the interface thread.
#[derive(Clone)]
pub struct Toasts(Rc<Inner>);

struct Inner {
    /// What is drawn; `open` has the rest of each, in the same order.
    rows: Rc<VecModel<ToastRow>>,
    open: RefCell<Vec<Open>>,
    last: Cell<i32>,
    held: Cell<bool>,
}

struct Open {
    action: Option<Box<dyn FnOnce()>>,
    time: Timer,
}

impl Toasts {
    /// For the window the application has; call it once.
    pub fn new<W>(window: &W) -> Self
    where
        W: ComponentHandle,
        for<'a> Shown<'a>: slint::Global<'a, W>,
    {
        let toasts = Self(Rc::new(Inner {
            rows: Rc::default(),
            open: RefCell::default(),
            last: Cell::new(0),
            held: Cell::new(false),
        }));
        let shown = window.global::<Shown<'_>>();
        shown.set_rows(ModelRc::from(Rc::clone(&toasts.0.rows)));
        // The window must not keep itself alive through an action.
        let with = |run: fn(&Self, i32)| {
            let inner = Rc::downgrade(&toasts.0);
            move |id| {
                if let Some(inner) = Weak::upgrade(&inner) {
                    run(&Self(inner), id);
                }
            }
        };
        shown.on_dismiss(with(|toasts, id| toasts.dismiss(id)));
        shown.on_act(with(|toasts, id| {
            if let Some(action) = toasts.take(id).and_then(|it| it.action) {
                action();
            }
        }));
        let inner = Rc::downgrade(&toasts.0);
        shown.on_hold(move |on| {
            if let Some(inner) = Weak::upgrade(&inner) {
                Self(inner).hold(on);
            }
        });
        toasts
    }

    /// Shows a message; returns what [`Self::dismiss`] needs.
    pub fn show(&self, toast: Toast) -> i32 {
        let id = self.0.last.get().wrapping_add(1);
        self.0.last.set(id);
        while self.0.rows.row_count() >= MOST {
            let Some(oldest) = self.0.rows.row_data(0) else {
                break;
            };
            self.dismiss(oldest.id);
        }
        let (label, action) = toast.action.unzip();
        self.0.open.borrow_mut().push(Open {
            action,
            time: Timer::default(),
        });
        self.0.rows.push(ToastRow {
            id,
            tone: toast.tone,
            message: toast.message,
            action: label.unwrap_or_default(),
        });
        if !self.0.held.get() {
            self.count(id);
        }
        id
    }

    /// Takes a message away, if it is still there.
    pub fn dismiss(&self, id: i32) {
        self.take(id);
    }

    fn take(&self, id: i32) -> Option<Open> {
        let index = self.index(id)?;
        self.0.rows.remove(index);
        let open = self.0.open.borrow_mut().remove(index);
        if self.0.rows.row_count() == 0 {
            // The pointer does not leave what is gone.
            self.0.held.set(false);
        }
        Some(open)
    }

    fn index(&self, id: i32) -> Option<usize> {
        self.0.rows.iter().position(|row| row.id == id)
    }

    fn count(&self, id: i32) {
        let Some(index) = self.index(id) else { return };
        let inner = Rc::downgrade(&self.0);
        let open = self.0.open.borrow();
        open[index]
            .time
            .start(TimerMode::SingleShot, TIME, move || {
                if let Some(inner) = Weak::upgrade(&inner) {
                    Self(inner).dismiss(id);
                }
            });
    }

    fn hold(&self, on: bool) {
        self.0.held.set(on);
        for row in self.0.rows.iter() {
            if on {
                if let Some(index) = self.index(row.id) {
                    self.0.open.borrow()[index].time.stop();
                }
            } else {
                self.count(row.id);
            }
        }
    }
}
