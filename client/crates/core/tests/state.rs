//! The store against a local server over real HTTP and `/ws` (T8.2.5).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use client_core::api::{Api, Change, Failure, Nothing, Platform, Submission};
use client_core::connection::{Connection, Timing};
use client_core::contracts::error::ErrorCode;
use client_core::session::{Session, Token};
use client_core::state::{Data, Mutation, Observer, Query, Snapshot, Status, Store, Topic};
use client_testing::backend::Backend;
use serde::Deserialize;
use serde_json::json;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const TASKS: &str = "GET /tasks";
/// Long enough for a request that should not have been sent to arrive.
const A_MOMENT: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Task {
    title: String,
    done: bool,
}

type Tasks = Vec<Task>;

fn tasks() -> Query<Tasks> {
    Query::new("/tasks")
        .about(Topic::kind("task"))
        .about(Topic::Items)
}

fn one(title: &str, done: bool) -> serde_json::Value {
    json!([{ "title": title, "done": done }])
}

struct App {
    backend: Backend,
    session: Session,
    store: Store,
    _connection: Connection,
}

/// A signed-in app with a live channel.
async fn app() -> App {
    let backend = Backend::start().await;
    let session = Session::new();
    session.sign_in(Token::new("ada"));
    let api = Api::new(backend.origin(), Platform::MacOs, session.clone()).unwrap();
    let connection = Connection::start(api.clone(), Timing::default());
    let store = Store::start(api, &connection);
    backend.wait_live().await;
    App {
        backend,
        session,
        store,
        _connection: connection,
    }
}

async fn until<T: Data>(
    observer: &mut Observer<T>,
    done: impl Fn(&Snapshot<T>) -> bool,
) -> Snapshot<T> {
    let waiting = async {
        loop {
            let snapshot = observer.snapshot();
            if done(&snapshot) {
                return snapshot;
            }
            assert!(observer.changed().await, "the observer is over");
        }
    };
    timeout(Duration::from_secs(10), waiting)
        .await
        .expect("the expected state")
}

async fn ready<T: Data>(observer: &mut Observer<T>) -> Arc<T> {
    let snapshot = until(observer, |it| it.status == Status::Ready).await;
    snapshot.data.unwrap()
}

fn first(snapshot: &Snapshot<Tasks>) -> Option<(&str, bool)> {
    let task = snapshot.data.as_ref()?.first()?;
    Some((&task.title, task.done))
}

#[tokio::test]
async fn the_same_data_is_asked_for_once_at_a_time() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    app.backend.hold(TASKS);
    let mut observers: Vec<_> = (0..5).map(|_| app.store.observe(&tasks())).collect();
    assert_eq!(observers[0].snapshot().status, Status::Loading);
    app.backend.wait_asked(TASKS, 1).await;
    // Another screen opens while the answer is on its way.
    observers.push(app.store.observe(&tasks()));
    sleep(A_MOMENT).await;
    app.backend.release(TASKS);

    let data = ready(&mut observers[0]).await;
    for observer in &mut observers {
        assert!(Arc::ptr_eq(&ready(observer).await, &data));
    }
    // A screen that opens now shows it at once.
    let late = app.store.observe(&tasks()).snapshot();
    assert_eq!(
        (late.status.clone(), first(&late)),
        (Status::Ready, Some(("a", false)))
    );
    sleep(A_MOMENT).await;
    assert_eq!(app.backend.asked(TASKS), 1);

    // Other values are other data.
    app.backend.set("GET /tasks?done=true", one("b", true));
    let done = tasks().param("done", "true");
    assert_eq!(ready(&mut app.store.observe(&done)).await[0].title, "b");
}

#[tokio::test]
async fn live_events_refresh_what_they_are_about() {
    let app = app().await;
    let id = Uuid::new_v4();
    let goals: Query<Tasks> = Query::new("/goals").about(Topic::kind("goal"));
    app.backend.set(TASKS, one("a", false));
    app.backend.set("GET /goals", json!([]));
    let mut list = app.store.observe(&tasks());
    let mut other = app.store.observe(&goals);
    let before = ready(&mut list).await;
    ready(&mut other).await;

    // The content is the same: nobody has to draw anything.
    app.backend
        .event("item.changed", json!({ "id": id, "kind": "task" }));
    app.backend.wait_asked(TASKS, 2).await;
    assert!(Arc::ptr_eq(&ready(&mut list).await, &before));

    app.backend.set(TASKS, one("b", false));
    app.backend
        .event("item.changed", json!({ "id": id, "kind": "task" }));
    until(&mut list, |it| first(it) == Some(("b", false))).await;
    assert_eq!(app.backend.asked("GET /goals"), 1);
}

/// The answer on its way may have been read before the change.
#[tokio::test]
async fn a_change_during_a_request_leads_to_one_more() {
    let app = app().await;
    app.backend.set(TASKS, one("old", false));
    app.backend.hold(TASKS);
    let mut list = app.store.observe(&tasks());
    app.backend.wait_asked(TASKS, 1).await;
    app.backend.set(TASKS, one("new", false));
    for _ in 0..20 {
        app.store.invalidate(&[Topic::Items]);
    }
    app.backend.release(TASKS);
    until(&mut list, |it| first(it) == Some(("new", false))).await;
    ready(&mut list).await;
    sleep(A_MOMENT).await;
    assert_eq!(app.backend.asked(TASKS), 2);
}

#[tokio::test]
async fn a_reconnect_refreshes_everything_and_gives_up_old_requests() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    // Without a topic no event could refresh it.
    let mut list = app.store.observe(&Query::<Tasks>::new("/tasks"));
    ready(&mut list).await;
    app.backend.hold(TASKS);
    list.refresh();
    app.backend.wait_asked(TASKS, 2).await;

    // The held answer never comes; the new request must not wait for it.
    app.backend.set(TASKS, one("b", false));
    app.backend.drop_live();
    app.backend.wait_asked(TASKS, 3).await;
    app.backend.release(TASKS);
    until(&mut list, |it| first(it) == Some(("b", false))).await;
}

#[tokio::test]
async fn nothing_is_asked_for_while_the_app_is_hidden() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;
    app.store.set_visible(false);
    app.store.invalidate(&[Topic::Items]);
    sleep(A_MOMENT).await;
    assert_eq!(app.backend.asked(TASKS), 1);
    app.store.set_visible(true);
    app.backend.wait_asked(TASKS, 2).await;
    ready(&mut list).await;
    // Nothing happened this time.
    app.store.set_visible(false);
    app.store.set_visible(true);
    sleep(A_MOMENT).await;
    assert_eq!(app.backend.asked(TASKS), 2);
}

/// Not observed: not refreshed until a screen wants it again.
#[tokio::test]
async fn unused_data_is_not_refreshed() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;
    drop(list);
    app.store.invalidate(&[Topic::Items]);
    sleep(A_MOMENT).await;
    assert_eq!(app.backend.asked(TASKS), 1);

    app.backend.set(TASKS, one("b", false));
    let mut list = app.store.observe(&tasks());
    let at_once = list.snapshot();
    assert_eq!(at_once.status, Status::Refreshing);
    assert_eq!(first(&at_once), Some(("a", false)));
    until(&mut list, |it| first(it) == Some(("b", false))).await;
}

fn finish() -> Mutation {
    Mutation::new(Change::post("/finish")).edit(&tasks(), |tasks| {
        for task in tasks {
            task.done = true;
        }
    })
}

#[tokio::test]
async fn a_change_shows_at_once_and_stays() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    app.backend.set("POST /finish", json!(null));
    app.backend.hold("POST /finish");
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;

    let store = app.store.clone();
    let sending = tokio::spawn(async move {
        let mut submission = Submission::new();
        store
            .submit::<Nothing>(&mut submission, finish())
            .await
            .unwrap();
    });
    until(&mut list, |it| first(it) == Some(("a", true))).await;
    app.backend.wait_asked("POST /finish", 1).await;

    // Somebody else renames it meanwhile; their answer does not know about our change yet.
    app.backend.set(TASKS, one("b", false));
    app.store.invalidate(&[Topic::Items]);
    until(&mut list, |it| first(it) == Some(("b", true))).await;
    ready(&mut list).await;

    // Confirmed: from now on it is what the server says, and at no time the old state.
    app.backend.set(TASKS, one("b", true));
    app.backend.release("POST /finish");
    sending.await.unwrap();
    while app.backend.asked(TASKS) < 3 || list.snapshot().status != Status::Ready {
        assert_eq!(first(&list.snapshot()), Some(("b", true)));
        list.changed().await;
    }
    app.backend.set(TASKS, one("b", false));
    app.store.invalidate(&[Topic::Items]);
    until(&mut list, |it| first(it) == Some(("b", false))).await;
}

#[tokio::test]
async fn a_failed_change_is_taken_back() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;
    // Refused, and without an answer.
    for failure in [Failure::Server(ErrorCode::Forbidden), Failure::Network] {
        match failure {
            Failure::Network => app.backend.hang_up("POST /finish"),
            _ => app.backend.refuse("POST /finish", 403, "forbidden"),
        }
        app.backend.hold("POST /finish");
        let asked = app.backend.asked(TASKS);
        let store = app.store.clone();
        let sending = tokio::spawn(async move {
            let mut submission = Submission::new();
            store.submit::<Nothing>(&mut submission, finish()).await
        });
        until(&mut list, |it| first(it) == Some(("a", true))).await;
        app.backend.release("POST /finish");
        assert_eq!(sending.await.unwrap().unwrap_err().failure, failure);
        assert_eq!(first(&list.snapshot()), Some(("a", false)));
        // The truth is asked for as well: it may have been applied, or we saw something old.
        app.backend.wait_asked(TASKS, asked + 1).await;
        ready(&mut list).await;
    }
}

/// Two changes at once: taking one back leaves the other.
#[tokio::test]
async fn changes_do_not_undo_each_other() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    app.backend.refuse("POST /finish", 422, "validation_failed");
    app.backend.set("POST /rename", json!(null));
    app.backend.hold("POST /finish");
    app.backend.hold("POST /rename");
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;

    let rename = Mutation::new(Change::post("/rename")).edit(&tasks(), |tasks| {
        tasks[0].title = "b".to_owned();
    });
    for mutation in [finish(), rename] {
        let store = app.store.clone();
        tokio::spawn(async move {
            let _ = store
                .submit::<Nothing>(&mut Submission::new(), mutation)
                .await;
        });
    }
    until(&mut list, |it| first(it) == Some(("b", true))).await;
    app.backend.release("POST /finish");
    until(&mut list, |it| first(it) == Some(("b", false))).await;
}

/// The screen that sent it is closed, or the same form is sent again (BP3).
#[tokio::test]
async fn a_change_is_sent_to_the_end() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    app.backend.set("POST /finish", json!(null));
    app.backend.hold("POST /finish");
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;
    let mut submission = Submission::new();
    {
        let sending = app.store.submit::<Nothing>(&mut submission, finish());
        let closed = timeout(A_MOMENT, sending).await;
        assert!(closed.is_err(), "given up before the answer");
    }
    app.backend.set(TASKS, one("a", true));
    app.backend.release("POST /finish");
    app.backend.wait_asked(TASKS, 2).await;
    assert_eq!(
        *ready(&mut list).await,
        [Task {
            title: "a".into(),
            done: true
        }]
    );
}

#[tokio::test]
async fn what_a_change_affects_is_refreshed_unless_it_was_refused() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    app.backend.set("POST /tasks", json!(null));
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;
    let create = || Mutation::new(Change::post("/tasks")).affects([Topic::kind("task")]);
    let mut submission = Submission::new();
    let _: Nothing = app.store.submit(&mut submission, create()).await.unwrap();
    app.backend.wait_asked(TASKS, 2).await;
    ready(&mut list).await;

    app.backend.refuse("POST /tasks", 422, "validation_failed");
    let refused = app.store.submit::<Nothing>(&mut submission, create()).await;
    assert_eq!(
        refused.unwrap_err().code(),
        Some(ErrorCode::ValidationFailed)
    );
    sleep(A_MOMENT).await;
    assert_eq!(app.backend.asked(TASKS), 2);
}

/// V10: the content of an item is gone as soon as the access is.
#[tokio::test]
async fn lost_access_removes_the_content_at_once() {
    let app = app().await;
    let id = Uuid::new_v4();
    let path = format!("/tasks/{id}");
    let request = format!("GET {path}");
    let task: Query<Task> = Query::new(path).about(Topic::Item(id));
    app.backend
        .set(&request, json!({ "title": "secret", "done": false }));
    app.backend.set(TASKS, one("secret", false));
    let mut details = app.store.observe(&task);
    let mut list = app.store.observe(&tasks());
    ready(&mut details).await;
    ready(&mut list).await;

    app.backend.refuse(&request, 404, "not_found");
    app.backend.set(TASKS, json!([]));
    app.backend.hold(&request);
    app.backend.frame(json!({
        "type": "unsubscribed", "channel": format!("item:{id}"), "reason": "access_revoked"
    }));
    let gone = until(&mut details, |it| it.data.is_none()).await;
    assert_eq!(gone.status, Status::Loading);
    until(&mut list, |it| it.data.as_ref().unwrap().is_empty()).await;
    app.backend.release(&request);
    let failed = until(&mut details, |it| matches!(it.status, Status::Failed(_))).await;
    assert!(failed.data.is_none());
}

#[tokio::test]
async fn a_failure_keeps_the_data_unless_the_access_is_gone() {
    let app = app().await;
    app.backend.set(TASKS, one("a", false));
    let mut list = app.store.observe(&tasks());
    ready(&mut list).await;
    let failed = |it: &Snapshot<Tasks>| matches!(it.status, Status::Failed(_));

    app.backend.refuse(TASKS, 422, "validation_failed");
    list.refresh();
    let kept = until(&mut list, failed).await;
    assert_eq!(first(&kept), Some(("a", false)));
    // "Retry" works.
    app.backend.set(TASKS, one("a", false));
    list.refresh();
    ready(&mut list).await;

    app.backend.refuse(TASKS, 403, "forbidden");
    list.refresh();
    assert!(until(&mut list, failed).await.data.is_none());
}

#[tokio::test]
async fn a_passing_failure_is_tried_again_unseen() {
    let app = app().await;
    app.backend.refuse(TASKS, 500, "internal");
    let mut list = app.store.observe(&tasks());
    app.backend.wait_asked(TASKS, 1).await;
    app.backend.set(TASKS, one("a", false));
    assert_eq!(list.snapshot().status, Status::Loading);
    list.changed().await;
    assert_eq!(list.snapshot().status, Status::Ready);
    assert_eq!(app.backend.asked(TASKS), 2);
}

/// The next user never sees a byte of it, not even from an answer that comes late.
#[tokio::test]
async fn a_new_session_starts_with_nothing() {
    let app = app().await;
    app.backend.set(TASKS, one("ada's", false));
    let mut list = app.store.observe(&tasks());
    let mut other = app.store.observe(&tasks());
    ready(&mut list).await;
    app.backend.hold(TASKS);
    list.refresh();
    app.backend.wait_asked(TASKS, 2).await;

    app.session.sign_out();
    // Told without anybody touching the store.
    let over = async {
        while other.changed().await {}
        other.snapshot()
    };
    let over = timeout(Duration::from_secs(5), over).await.unwrap();
    assert!(over.data.is_none());

    app.session.sign_in(Token::new("can"));
    app.backend.set(TASKS, one("can's", false));
    let mut new = app.store.observe(&tasks());
    assert!(new.snapshot().data.is_none());
    app.backend.release(TASKS);
    assert_eq!(ready(&mut new).await[0].title, "can's");
    // The old observer has no say in the new session.
    drop(list);
    app.backend.set(TASKS, one("new", false));
    app.store.invalidate(&[Topic::Items]);
    until(&mut new, |it| first(it) == Some(("new", false))).await;
}
