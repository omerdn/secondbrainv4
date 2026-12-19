//! Settings and the account (PRD `UX6`, `UX8`, `UX9`, `HS2`, `HS3`, `HS6`, T8.4.5): the theme of
//! this device, the account's language and date format, the username and password, the modules,
//! the data export, deleting the account and About. The window is
//! `ui/slint/features/settings`.
//!
//! Requests run on the tokio runtime given to [`SettingsPanel::attach`]; the window only waits for
//! their answers. Every change is sent through a [`Submission`] of its own kind, so that pressing
//! again after a lost answer cannot apply it twice.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use chrono::Local;
use client_core::account::{self, Field, Problem, Refusal};
use client_core::api::{Api, ApiError, Change, Failure, Nothing, Submission};
use client_core::contracts::exports::{DataExport, ExportStatus};
use client_core::contracts::identity::{
    AccountDeletion, ChangePasswordRequest, CurrentUser, DateFormat, UpdateProfileRequest,
};
use client_core::contracts::items::{
    ModuleState, OwnedSharedItem, SetModuleRequest, TransferOwnershipRequest,
};
use client_core::i18n::{Language, Localization};
use client_core::preferences::{DevicePreferences, Theme};
use client_core::session::Session;
use client_ui::settings::{
    Choice, ExportState, ModuleRow, Settings, SettingsNote, SettingsProblem, SharedRow,
};
use serde::de::DeserializeOwned;
use slint::{ComponentHandle, Global, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};
use tokio::runtime::Handle;

/// The themes in the order of the window's choices.
const THEMES: [Theme; 4] = [Theme::System, Theme::Day, Theme::Evening, Theme::Automatic];
/// The languages in the order of the window's choices.
const LANGUAGES: [Language; 2] = [Language::Turkish, Language::English];
/// The date formats in the order of the window's choices.
const DATE_FORMATS: [DateFormat; 4] = [
    DateFormat::DayMonthYear,
    DateFormat::YearMonthDayDots,
    DateFormat::MonthDayYear,
    DateFormat::Iso,
];
/// How often an export being prepared is looked at while the window is open.
const EXPORT_CHECK: Duration = Duration::from_secs(5);

/// What the window needs from the app around it.
pub struct Surroundings {
    pub api: Api,
    pub runtime: Handle,
    /// The API's address, before the paths of the export's files.
    pub origin: String,
    pub preferences: DevicePreferences,
    pub localization: Localization,
    pub session: Session,
    pub version: String,
    pub licenses: String,
    /// Opens an address in the system's browser.
    pub open: Box<dyn Fn(&str)>,
    /// The account changed: its language and date format are followed.
    pub user_changed: Box<dyn Fn(&CurrentUser)>,
    /// A module was turned on or off: the screens that come with it follow (`M1`).
    pub modules_changed: Box<dyn Fn()>,
}

/// The settings of a window. Use it on the interface thread.
pub struct SettingsPanel<W: ComponentHandle + 'static> {
    inner: Rc<Inner<W>>,
}

impl<W: ComponentHandle + 'static> Clone for SettingsPanel<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

struct Inner<W: ComponentHandle + 'static> {
    window: Weak<W>,
    around: Surroundings,
    state: RefCell<State>,
    /// Looks at an export being prepared.
    export_check: Timer,
}

#[derive(Default)]
struct State {
    submissions: HashMap<&'static str, Submission>,
    /// The paths of the export's files: JSON, Markdown.
    export: (Option<String>, Option<String>),
    shared: Vec<OwnedSharedItem>,
}

fn problem(problem: Problem) -> SettingsProblem {
    match problem {
        Problem::UsernameChars => SettingsProblem::UsernameChars,
        Problem::UsernameShort => SettingsProblem::UsernameShort,
        Problem::UsernameLong => SettingsProblem::UsernameLong,
        Problem::UsernameTaken => SettingsProblem::UsernameTaken,
        Problem::PasswordShort => SettingsProblem::PasswordShort,
        Problem::PasswordLong => SettingsProblem::PasswordLong,
        _ => SettingsProblem::Required,
    }
}

/// What a refused change says when it is not about a field.
fn note(error: &ApiError, otherwise: SettingsNote) -> SettingsNote {
    if error.failure == Failure::Network {
        SettingsNote::Network
    } else {
        otherwise
    }
}

impl<W> SettingsPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> Settings<'a>: Global<'a, W>,
{
    /// Connects the settings of `window`.
    pub fn attach(window: &W, around: Surroundings) -> Self {
        let panel = Self {
            inner: Rc::new(Inner {
                window: window.as_weak(),
                around,
                state: RefCell::default(),
                export_check: Timer::default(),
            }),
        };
        let model = window.global::<Settings<'_>>();
        model.set_version(panel.inner.around.version.as_str().into());
        model.set_licenses(panel.inner.around.licenses.as_str().into());
        let weak = Rc::downgrade(&panel.inner);
        let with = move |run: &dyn Fn(Self)| {
            if let Some(inner) = weak.upgrade() {
                run(Self { inner });
            }
        };
        let on = with.clone();
        model.on_opened(move || on(&|panel| panel.opened()));
        let on = with.clone();
        model.on_theme_chosen(move |index| on(&|panel| panel.theme_chosen(index)));
        let on = with.clone();
        model.on_language_chosen(move |index| on(&|panel| panel.language_chosen(index)));
        let on = with.clone();
        model.on_date_format_chosen(move |index| on(&|panel| panel.date_format_chosen(index)));
        let on = with.clone();
        model.on_save_username(move |name| on(&|panel| panel.save_username(&name)));
        let on = with.clone();
        model.on_change_password(move |current, new| {
            on(&|panel| panel.change_password(&current, &new));
        });
        let on = with.clone();
        model.on_module_switched(move |key, enabled| {
            on(&|panel| panel.switch_module(&key, enabled));
        });
        let on = with.clone();
        model.on_request_export(move || on(&|panel| panel.request_export()));
        let on = with.clone();
        model.on_download(move |markdown| on(&|panel| panel.download(markdown)));
        let on = with.clone();
        model.on_transfer(move |index| on(&|panel| panel.transfer(index)));
        let on = with.clone();
        model.on_request_deletion(move || on(&|panel| panel.request_deletion()));
        let on = with.clone();
        model.on_cancel_deletion(move || on(&|panel| panel.cancel_deletion()));
        model.on_sign_out(move || with(&|panel| panel.sign_out()));
        panel
    }

    /// Shows the settings.
    pub fn open(&self) {
        self.show(|model| model.set_open(true));
    }

    fn show(&self, set: impl FnOnce(&Settings<'_>)) {
        if let Some(window) = self.inner.window.upgrade() {
            set(&window.global::<Settings<'_>>());
        }
    }

    /// Everything as it is now, from this device and the server.
    fn opened(&self) {
        let locale = self.inner.around.localization.current();
        let theme = self.inner.around.preferences.current().theme;
        let today = Local::now().date_naive();
        let formats: Vec<Choice> = DATE_FORMATS
            .iter()
            .map(|format| {
                let shown = client_core::i18n::Locale {
                    date_format: *format,
                    ..locale
                };
                Choice {
                    text: shown.day_pattern().into(),
                    detail: shown.day(today).into(),
                    ..Choice::default()
                }
            })
            .collect();
        self.show(|model| {
            model.set_note(SettingsNote::None);
            model.set_busy(false);
            model.set_username_problem(SettingsProblem::None);
            model.set_current_password_problem(SettingsProblem::None);
            model.set_new_password_problem(SettingsProblem::None);
            model.set_theme(index_of(&THEMES, &theme));
            model.set_language(index_of(&LANGUAGES, &locale.language));
            model.set_date_formats(ModelRc::new(VecModel::from(formats)));
            model.set_date_format(index_of(&DATE_FORMATS, &locale.date_format));
        });
        self.read("/me", |panel, user: Result<CurrentUser, ApiError>| {
            if let Ok(user) = user {
                panel.show(|model| model.set_username(user.username.as_str().into()));
            }
        });
        self.load_modules();
        self.load_export();
        self.load_deletion();
    }

    fn theme_chosen(&self, index: i32) {
        if let Some(theme) = at(&THEMES, index) {
            self.inner
                .around
                .preferences
                .update(|preferences| preferences.theme = theme);
            self.show(|model| model.set_theme(index));
        }
    }

    fn language_chosen(&self, index: i32) {
        let Some(language) = at(&LANGUAGES, index) else {
            return;
        };
        let request = UpdateProfileRequest {
            locale: Some(language.tag().to_owned()),
            ..UpdateProfileRequest::default()
        };
        self.update_profile("language", request, SettingsNote::LanguageFailed);
    }

    fn date_format_chosen(&self, index: i32) {
        let Some(format) = at(&DATE_FORMATS, index) else {
            return;
        };
        let request = UpdateProfileRequest {
            date_format: Some(format),
            ..UpdateProfileRequest::default()
        };
        self.update_profile("date-format", request, SettingsNote::DateFormatFailed);
    }

    /// Sends a change of the profile; the answer is the account as it is now.
    fn update_profile(
        &self,
        kind: &'static str,
        request: UpdateProfileRequest,
        failed: SettingsNote,
    ) {
        self.show(|model| model.set_note(SettingsNote::None));
        self.send(
            kind,
            Change::patch("/me").json(&request),
            move |panel, answer: Result<CurrentUser, ApiError>| match answer {
                Ok(user) => panel.user_changed(&user),
                Err(error) => {
                    let shown = note(&error, failed);
                    panel.show(|model| model.set_note(shown));
                    // The choice goes back to what is in force.
                    panel.opened_choices();
                }
            },
        );
    }

    fn user_changed(&self, user: &CurrentUser) {
        (self.inner.around.user_changed)(user);
        self.opened_choices();
    }

    /// The language and date format as they are in force.
    fn opened_choices(&self) {
        let locale = self.inner.around.localization.current();
        self.show(|model| {
            model.set_language(index_of(&LANGUAGES, &locale.language));
            model.set_date_format(index_of(&DATE_FORMATS, &locale.date_format));
        });
    }

    fn save_username(&self, name: &str) {
        let name = name.trim();
        if let Some(found) = account::check_username(name) {
            return self.show(|model| model.set_username_problem(problem(found)));
        }
        self.show(|model| {
            model.set_username_problem(SettingsProblem::None);
            model.set_note(SettingsNote::None);
            model.set_busy(true);
        });
        let request = UpdateProfileRequest {
            username: Some(name.to_owned()),
            ..UpdateProfileRequest::default()
        };
        self.send(
            "username",
            Change::patch("/me").json(&request),
            |panel, answer: Result<CurrentUser, ApiError>| {
                panel.show(|model| model.set_busy(false));
                match answer {
                    Ok(user) => {
                        panel.show(|model| {
                            model.set_username(user.username.as_str().into());
                            model.set_note(SettingsNote::UsernameSaved);
                        });
                        panel.user_changed(&user);
                    }
                    Err(error) => match account::explain(&error, account::Form::Other) {
                        Refusal::Fields(fields) => {
                            let found = fields
                                .iter()
                                .find(|(field, _)| *field == Field::Username)
                                .map_or(SettingsProblem::Required, |(_, found)| problem(*found));
                            panel.show(|model| model.set_username_problem(found));
                        }
                        _ => {
                            let shown = note(&error, SettingsNote::Failed);
                            panel.show(|model| model.set_note(shown));
                        }
                    },
                }
            },
        );
    }

    fn change_password(&self, current: &str, new: &str) {
        let current_problem = if current.is_empty() {
            SettingsProblem::Required
        } else {
            SettingsProblem::None
        };
        let new_problem = account::check_new_password(new).map_or(SettingsProblem::None, problem);
        self.show(|model| {
            model.set_current_password_problem(current_problem);
            model.set_new_password_problem(new_problem);
            model.set_note(SettingsNote::None);
        });
        if current_problem != SettingsProblem::None || new_problem != SettingsProblem::None {
            return;
        }
        self.show(|model| model.set_busy(true));
        let request = ChangePasswordRequest {
            current_password: current.to_owned(),
            new_password: new.to_owned(),
        };
        self.send(
            "password",
            Change::post("/auth/password/change").json(&request),
            |panel, answer: Result<Nothing, ApiError>| {
                panel.show(|model| model.set_busy(false));
                match answer {
                    Ok(_) => panel.show(|model| model.set_note(SettingsNote::PasswordSaved)),
                    Err(error) if error.field("current_password").is_some() => {
                        panel.show(|model| {
                            model.set_current_password_problem(SettingsProblem::PasswordWrong);
                        })
                    }
                    Err(error) if error.field("new_password").is_some() => panel.show(|model| {
                        model.set_new_password_problem(SettingsProblem::PasswordShort);
                    }),
                    Err(error) => {
                        let shown = note(&error, SettingsNote::Failed);
                        panel.show(|model| model.set_note(shown));
                    }
                }
            },
        );
    }

    fn load_modules(&self) {
        self.read(
            "/modules",
            |panel, modules: Result<Vec<ModuleState>, ApiError>| {
                if let Ok(modules) = modules {
                    panel.show_modules(&modules);
                }
            },
        );
    }

    fn show_modules(&self, modules: &[ModuleState]) {
        let rows: Vec<ModuleRow> = modules
            .iter()
            .map(|module| ModuleRow {
                key: module.key.as_str().into(),
                enabled: module.enabled,
            })
            .collect();
        self.show(|model| model.set_modules(ModelRc::new(VecModel::from(rows))));
    }

    fn switch_module(&self, key: &str, enabled: bool) {
        self.show(|model| model.set_note(SettingsNote::None));
        self.send(
            "module",
            Change::put(format!("/modules/{key}")).json(&SetModuleRequest { enabled }),
            |panel, answer: Result<ModuleState, ApiError>| {
                if let Err(error) = answer {
                    let shown = note(&error, SettingsNote::ModuleFailed);
                    panel.show(|model| model.set_note(shown));
                }
                // The switch shows what the server has.
                panel.load_modules();
                (panel.inner.around.modules_changed)();
            },
        );
    }

    fn load_export(&self) {
        self.read(
            "/account/exports",
            |panel, export: Result<Option<DataExport>, ApiError>| {
                if let Ok(export) = export {
                    panel.show_export(export.as_ref());
                }
            },
        );
    }

    fn show_export(&self, export: Option<&DataExport>) {
        let state = match export.map(|export| export.status) {
            None => ExportState::None,
            Some(ExportStatus::Pending) => ExportState::Pending,
            Some(ExportStatus::Ready) => ExportState::Ready,
            Some(ExportStatus::Failed) => ExportState::Failed,
        };
        let until = export.map_or_else(String::new, |export| {
            let locale = self.inner.around.localization.current();
            locale.moment(&export.expires_at.with_timezone(&Local))
        });
        self.inner.state.borrow_mut().export = export.map_or((None, None), |export| {
            (export.json_path.clone(), export.markdown_path.clone())
        });
        self.show(|model| {
            model.set_export_state(state);
            model.set_export_until(until.into());
        });
        if state == ExportState::Pending {
            let weak = Rc::downgrade(&self.inner);
            self.inner
                .export_check
                .start(TimerMode::SingleShot, EXPORT_CHECK, move || {
                    if let Some(inner) = weak.upgrade() {
                        let panel = Self { inner };
                        // Only while somebody looks.
                        if panel.is_open() {
                            panel.load_export();
                        }
                    }
                });
        } else {
            self.inner.export_check.stop();
        }
    }

    fn is_open(&self) -> bool {
        self.inner
            .window
            .upgrade()
            .is_some_and(|window| window.global::<Settings<'_>>().get_open())
    }

    fn request_export(&self) {
        self.show(|model| {
            model.set_note(SettingsNote::None);
            model.set_busy(true);
        });
        self.send(
            "export",
            Change::post("/account/exports"),
            |panel, answer: Result<DataExport, ApiError>| {
                panel.show(|model| model.set_busy(false));
                match answer {
                    Ok(export) => panel.show_export(Some(&export)),
                    Err(error) => {
                        let shown = note(&error, SettingsNote::ExportFailed);
                        panel.show(|model| model.set_note(shown));
                    }
                }
            },
        );
    }

    /// The file is fetched by the system's browser, which saves it where the platform saves
    /// downloads or offers to share it (`HS3`).
    fn download(&self, markdown: bool) {
        let path = {
            let state = self.inner.state.borrow();
            if markdown {
                state.export.1.clone()
            } else {
                state.export.0.clone()
            }
        };
        if let Some(path) = path {
            let origin = self.inner.around.origin.trim_end_matches('/');
            (self.inner.around.open)(&format!("{origin}{path}"));
        }
    }

    fn load_deletion(&self) {
        self.read(
            "/account/deletion",
            |panel, deletion: Result<AccountDeletion, ApiError>| {
                if let Ok(deletion) = deletion {
                    panel.show_deletion(&deletion);
                }
            },
        );
        self.read(
            "/account/shared-items",
            |panel, shared: Result<Vec<OwnedSharedItem>, ApiError>| {
                if let Ok(shared) = shared {
                    let rows: Vec<SharedRow> = shared
                        .iter()
                        .map(|item| SharedRow {
                            title: item.title.as_str().into(),
                            heir: item.heir_name.as_str().into(),
                        })
                        .collect();
                    panel.inner.state.borrow_mut().shared = shared;
                    panel.show(|model| model.set_shared(ModelRc::new(VecModel::from(rows))));
                }
            },
        );
    }

    fn show_deletion(&self, deletion: &AccountDeletion) {
        let locale = self.inner.around.localization.current();
        let on = deletion
            .deletes_at
            .map(|at| locale.day(at.with_timezone(&Local).date_naive()))
            .unwrap_or_default();
        self.show(|model| model.set_deletes_on(SharedString::from(on)));
    }

    /// `HS2`: a shared item goes to the member who would get it anyway, now.
    fn transfer(&self, index: i32) {
        let item = usize::try_from(index)
            .ok()
            .and_then(|index| self.inner.state.borrow().shared.get(index).cloned());
        let Some(item) = item else {
            return;
        };
        self.show(|model| {
            model.set_note(SettingsNote::None);
            model.set_busy(true);
        });
        let request = TransferOwnershipRequest {
            user_id: item.heir_id,
        };
        self.send(
            "transfer",
            Change::put(format!("/items/{}/owner", item.item_id)).json(&request),
            |panel, answer: Result<Nothing, ApiError>| {
                panel.show(|model| model.set_busy(false));
                if let Err(error) = answer {
                    let shown = note(&error, SettingsNote::TransferFailed);
                    panel.show(|model| model.set_note(shown));
                }
                panel.load_deletion();
            },
        );
    }

    fn request_deletion(&self) {
        self.deletion(Change::post("/account/deletion"));
    }

    fn cancel_deletion(&self) {
        self.deletion(Change::delete("/account/deletion"));
    }

    fn deletion(&self, change: Change) {
        self.show(|model| {
            model.set_note(SettingsNote::None);
            model.set_busy(true);
        });
        self.send(
            "deletion",
            change,
            |panel, answer: Result<AccountDeletion, ApiError>| {
                panel.show(|model| model.set_busy(false));
                match answer {
                    Ok(deletion) => panel.show_deletion(&deletion),
                    Err(error) => {
                        let shown = note(&error, SettingsNote::DeletionFailed);
                        panel.show(|model| model.set_note(shown));
                    }
                }
            },
        );
    }

    /// Ends the session on the server, then here whatever it answers.
    fn sign_out(&self) {
        self.show(|model| model.set_open(false));
        self.send(
            "sign-out",
            Change::post("/auth/logout"),
            |panel, _: Result<Nothing, ApiError>| panel.inner.around.session.sign_out(),
        );
    }

    fn send<T>(
        &self,
        kind: &'static str,
        change: Change,
        then: impl FnOnce(&Self, Result<T, ApiError>) + 'static,
    ) where
        T: DeserializeOwned + Send + 'static,
    {
        let api = self.inner.around.api.clone();
        let mut submission = self
            .inner
            .state
            .borrow_mut()
            .submissions
            .remove(kind)
            .unwrap_or_default();
        let task = self.inner.around.runtime.spawn(async move {
            let result = api.submit::<T>(&mut submission, change).await;
            (submission, result)
        });
        let weak = Rc::downgrade(&self.inner);
        let spawned = slint::spawn_local(async move {
            let Ok((submission, result)) = task.await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                let panel = Self { inner };
                panel
                    .inner
                    .state
                    .borrow_mut()
                    .submissions
                    .insert(kind, submission);
                then(&panel, result);
            }
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "a settings request could not wait for its answer");
        }
    }

    fn read<T>(&self, path: &'static str, then: impl FnOnce(&Self, Result<T, ApiError>) + 'static)
    where
        T: DeserializeOwned + Send + 'static,
    {
        let api = self.inner.around.api.clone();
        let task = self
            .inner
            .around
            .runtime
            .spawn(async move { api.get::<T>(path, &[]).await });
        let weak = Rc::downgrade(&self.inner);
        let spawned = slint::spawn_local(async move {
            let Ok(result) = task.await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                then(&Self { inner }, result);
            }
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "a settings request could not wait for its answer");
        }
    }
}

fn index_of<T: PartialEq>(all: &[T], found: &T) -> i32 {
    all.iter()
        .position(|one| one == found)
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(0)
}

fn at<T: Copy>(all: &[T], index: i32) -> Option<T> {
    usize::try_from(index)
        .ok()
        .and_then(|index| all.get(index).copied())
}
