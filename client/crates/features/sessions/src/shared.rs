//! The list of open sessions and invitations (`W10`) and what is shared with friends (`W6`):
//! participants, calling friends, joining, and a session closed for everyone.

use std::sync::Arc;

use client_core::api::Nothing;
use client_core::contracts::sessions::WorkSession;
use client_core::i18n::Language;
use client_core::key;
use client_core::state::{Snapshot, Status};
use client_core::work;
use client_ui::sessions::{SessionInviteRow, SessionOpenRow, SessionPage, SessionPickRow};
use slint::{ComponentHandle, Global, JoinHandle, ModelRc, SharedString, VecModel};
use uuid::Uuid;

use crate::{SessionPanel, View, follow, words};

impl<W> SessionPanel<W>
where
    W: ComponentHandle + 'static,
    for<'a> SessionPage<'a>: Global<'a, W>,
{
    /// The shared sessions, the invitations and the friends, for the list.
    pub(crate) fn follow_list(&self) -> Vec<JoinHandle<()>> {
        let mut handles = Vec::new();
        handles.extend(follow(&self.inner, &work::shared(), |panel, snapshot| {
            if snapshot.data.is_some() {
                panel.inner.state.borrow_mut().shared = snapshot.data;
                panel.show();
            }
        }));
        handles.extend(follow(
            &self.inner,
            &work::invitations(),
            |panel, snapshot| {
                if snapshot.data.is_some() {
                    panel.inner.state.borrow_mut().invitations = snapshot.data;
                    panel.show();
                }
            },
        ));
        handles.extend(follow(&self.inner, &work::friends(), |panel, snapshot| {
            if snapshot.data.is_some() {
                panel.inner.state.borrow_mut().friends = snapshot.data;
                panel.show();
            }
        }));
        handles
    }

    /// Shows one shared session and follows it.
    pub(crate) fn follow_session(&self, id: Uuid) {
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.session_following.take() {
                handle.abort();
            }
        }
        let handle = follow(&self.inner, &work::session(id), move |panel, snapshot| {
            panel.answered_shared(id, snapshot);
        });
        self.inner.state.borrow_mut().session_following = handle;
    }

    fn answered_shared(&self, id: Uuid, snapshot: Snapshot<WorkSession>) {
        let now = self.inner.around.clock.now();
        {
            let mut state = self.inner.state.borrow_mut();
            if state.view != View::Shared(id) {
                return;
            }
            state.loading = matches!(snapshot.status, Status::Loading) && state.session.is_none();
            match (&snapshot.status, snapshot.data) {
                // No longer in it: someone closed it, or it closed with the last one out.
                (Status::Failed(error), _) if work::is_none(error) => {
                    state.gone = true;
                    state.failed = false;
                }
                (Status::Failed(_), None) => state.failed = state.session.is_none(),
                (_, Some(session)) => {
                    state.failed = false;
                    state.gone = !session.open;
                    Self::take(&mut state, session, now);
                }
                (_, None) => {}
            }
            if state.gone {
                state.session = None;
            }
        }
        if self.inner.state.borrow().gone
            && let Some(window) = self.inner.window.upgrade()
        {
            let model = window.global::<SessionPage<'_>>();
            model.set_focus(false);
            model.set_closing(false);
            model.set_picker_open(false);
            model.set_settings_open(false);
        }
        self.show();
    }

    /// Opens what a row of the list stands for.
    pub(crate) fn open_row(&self, index: i32) {
        let view = {
            let state = self.inner.state.borrow();
            usize::try_from(index)
                .ok()
                .and_then(|index| state.opens.get(index).copied())
        };
        match view {
            Some(View::Personal) => self.start_personal(),
            Some(View::Shared(id)) => self.show_shared(id, None),
            Some(View::List) | None => {}
        }
    }

    /// The personal session, or the card that opens one.
    pub(crate) fn start_personal(&self) {
        let now = self.inner.around.clock.now();
        {
            let mut state = self.inner.state.borrow_mut();
            state.view = View::Personal;
            state.gone = false;
            state.problem = None;
            state.session = None;
            state.failed = false;
            state.loading = state.personal_loading && state.personal.is_none();
            match state.personal.clone() {
                Some(session) => {
                    state.none = false;
                    Self::take(&mut state, session, now);
                }
                None => state.none = !state.loading,
            }
        }
        self.show();
    }

    fn show_shared(&self, id: Uuid, session: Option<WorkSession>) {
        let now = self.inner.around.clock.now();
        {
            let mut state = self.inner.state.borrow_mut();
            state.view = View::Shared(id);
            state.gone = false;
            state.none = false;
            state.failed = false;
            state.invited = false;
            state.problem = None;
            state.session = None;
            state.loading = session.is_none();
            if let Some(session) = session {
                Self::take(&mut state, Arc::new(session), now);
            }
        }
        self.follow_session(id);
        self.show();
    }

    /// Opens a shared session with the user in it (`W6`).
    pub(crate) fn start_shared(&self) {
        self.run(work::open_shared(), |panel, session: WorkSession| {
            panel.show_shared(session.id, Some(session));
        });
    }

    /// Joins the shared session of an invitation (`W6`).
    pub(crate) fn join(&self, index: i32) {
        let id = {
            let state = self.inner.state.borrow();
            usize::try_from(index).ok().and_then(|index| {
                state
                    .invitations
                    .as_deref()
                    .and_then(|invitations| invitations.get(index))
                    .map(|invitation| invitation.session_id)
            })
        };
        if let Some(id) = id {
            self.run(work::join(id), move |panel, session: WorkSession| {
                panel.show_shared(id, Some(session));
            });
        }
    }

    /// Calls a friend to the shared session shown (`W6`).
    pub(crate) fn invite(&self, index: i32) {
        let (session, friend) = {
            let state = self.inner.state.borrow();
            let session = state.session.as_ref().map(|session| session.id);
            let friend = usize::try_from(index)
                .ok()
                .and_then(|index| state.invitable.get(index).copied());
            (session, friend)
        };
        let (Some(session), Some(friend)) = (session, friend) else {
            return;
        };
        self.run(work::invite(session, friend), |panel, _: Nothing| {
            panel.inner.state.borrow_mut().invited = true;
        });
    }

    /// Back to the list of open sessions (`W10`).
    pub(crate) fn back(&self) {
        {
            let mut state = self.inner.state.borrow_mut();
            if let Some(handle) = state.session_following.take() {
                handle.abort();
            }
            state.view = View::List;
            state.session = None;
            state.gone = false;
            state.failed = false;
            state.loading = false;
            state.problem = None;
        }
        if let Some(window) = self.inner.window.upgrade() {
            let model = window.global::<SessionPage<'_>>();
            model.set_closing(false);
            model.set_focus(false);
            model.set_picker_open(false);
            model.set_settings_open(false);
        }
        self.show();
    }

    /// The list, and who is in the session shown.
    pub(crate) fn show_list(&self, model: &SessionPage<'_>, language: Language) {
        let mut state = self.inner.state.borrow_mut();
        let friends = state.friends.clone().unwrap_or_default();
        let you = language.text(key!("sessions.shared.you"));
        let someone = language.text(key!("sessions.shared.someone"));
        let me = state.me;
        let names = |session: &WorkSession| {
            session
                .participants
                .iter()
                .map(|id| work::participant(*id, me, &friends, you, someone))
                .collect::<Vec<_>>()
                .join(", ")
        };
        model.set_listing(state.view == View::List);
        model.set_list_loading(state.personal_loading && state.shared.is_none());
        let mut opens = Vec::new();
        let mut rows = Vec::new();
        if let Some(personal) = state.personal.as_deref() {
            opens.push(View::Personal);
            rows.push(SessionOpenRow {
                title: language.text(key!("sessions.list.personal")).into(),
                line: words::state_of(&personal.timer, language).into(),
                label: language.text(key!("sessions.list.openPersonal")).into(),
            });
        }
        for session in state.shared.iter().flat_map(|shared| shared.iter()) {
            let people = names(session);
            opens.push(View::Shared(session.id));
            rows.push(SessionOpenRow {
                title: language
                    .fill(key!("sessions.shared.with"), &[("names", &people)])
                    .into(),
                line: words::state_of(&session.timer, language).into(),
                label: language
                    .fill(key!("sessions.list.openShared"), &[("names", &people)])
                    .into(),
            });
        }
        model.set_opens(ModelRc::new(VecModel::from(rows)));
        state.opens = opens;
        model.set_has_personal(state.personal.is_some());
        let has_friends = !friends.is_empty();
        model.set_can_share(has_friends);
        model.set_need_friends(state.friends.is_some() && !has_friends);
        model.set_invites(ModelRc::new(VecModel::from(
            state
                .invitations
                .iter()
                .flat_map(|invitations| invitations.iter())
                .map(|invitation| {
                    let name =
                        work::participant(invitation.invited_by, None, &friends, you, someone);
                    SessionInviteRow {
                        text: language
                            .fill(key!("sessions.shared.invitedBy"), &[("name", name)])
                            .into(),
                        label: language
                            .fill(key!("sessions.shared.joinOf"), &[("name", name)])
                            .into(),
                    }
                })
                .collect::<Vec<_>>(),
        )));
        // The session shown, if it is shared.
        let shown = state.session.clone().filter(|session| session.shared);
        model.set_shared(matches!(state.view, View::Shared(_)));
        model.set_gone(state.gone);
        model.set_leaves(
            shown
                .as_deref()
                .zip(me)
                .is_some_and(|(session, me)| work::leaves(session, me)),
        );
        let people: Vec<SharedString> = shown.as_deref().map_or_else(Vec::new, |session| {
            session
                .participants
                .iter()
                .map(|id| work::participant(*id, me, &friends, you, someone).into())
                .collect()
        });
        model.set_people(ModelRc::new(VecModel::from(people)));
        let outside = shown
            .as_deref()
            .map_or_else(Vec::new, |session| work::invitable(&friends, session));
        model.set_invitable(ModelRc::new(VecModel::from(
            outside
                .iter()
                .map(|friend| SessionPickRow {
                    title: friend.display_name.as_str().into(),
                    kind: SharedString::new(),
                })
                .collect::<Vec<_>>(),
        )));
        state.invitable = outside.iter().map(|friend| friend.user_id).collect();
        model.set_invite_note(if state.invited {
            language.text(key!("sessions.shared.invited")).into()
        } else {
            SharedString::new()
        });
    }
}
