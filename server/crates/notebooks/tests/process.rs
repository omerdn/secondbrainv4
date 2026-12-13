//! Process pages and entry notes on them (T2.5.5, PRD S1–S3, T3, V2) against a real Postgres 17.
//! Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine};
use chrono::{TimeZone, Utc};
use db::testing::TestDb;
use identity::Validate as _;
use identity::model::{ClientKind, RegisterRequest};
use identity::{EmailSettings, IdentityService};
use items::Validate as _;
use items::{CreateItemRequest, ItemsAccessContext, ItemsService};
use kernel::email::RecordingEmailSender;
use kernel::{AppError, FixedClock, PageRequest};
use notebooks::collab::Collab;
use notebooks::process::ProcessPages;
use notebooks::{NotebooksService, snapshots};
use rust_decimal::Decimal;
use tracking::{
    Aggregation, CreateEntryRequest, CreateTrackerRequest, Direction, EntryNoted, Period,
    TrackerEntries,
};
use uuid::Uuid;
use yrs::types::xml::{XmlFragment, XmlOut};
use yrs::updates::decoder::Decode;
use yrs::{GetString, ReadTxn, Text, Transact, Update};

fn clock() -> kernel::SharedClock {
    Arc::new(FixedClock::new(
        Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap(),
    ))
}

struct World {
    db: TestDb,
    identity: IdentityService,
    items: ItemsService,
    notebooks: NotebooksService,
    collab: Collab,
    process: ProcessPages,
    entries: TrackerEntries,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let pool = db.pool().clone();
        let identity = IdentityService::new(
            pool.clone(),
            clock(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "http://localhost:8081".into(),
            },
        );
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let items = ItemsService::new(pool.clone(), clock(), access.clone());
        let notebooks = NotebooksService::new(pool.clone(), clock(), access.clone(), items.clone());
        let collab = Collab::new(pool.clone(), clock());
        let process = ProcessPages::new(
            pool.clone(),
            notebooks.clone(),
            (items.clone(), identity.clone()),
            collab.clone(),
            &access,
        );
        let entries = TrackerEntries::new(
            pool,
            clock(),
            access.permissions(),
            items.clone(),
            identity.clone(),
        )
        .with_notes(Arc::new(process.clone()));
        Self {
            db,
            identity,
            items,
            notebooks,
            collab,
            process,
            entries,
        }
    }

    async fn user(&self, email: &str) -> Uuid {
        let request = RegisterRequest {
            email: email.into(),
            password: "correct horse".into(),
            username: None,
            display_name: Some("Ada".into()),
            client: ClientKind::Native,
            device: None,
            accepted_legal: identity::legal::current_acceptances(),
        }
        .validate()
        .unwrap();
        let (user, _) = self.identity.register(request).await.unwrap();
        user.id.as_uuid()
    }

    async fn tracker(&self, owner: Uuid) -> Uuid {
        self.entries
            .create_tracker(
                owner,
                CreateTrackerRequest {
                    team: None,
                    title: "Gitar".into(),
                    description: None,
                    unit: "dk".into(),
                    target_value: Decimal::from(30),
                    period: Period::Day,
                    aggregation: Aggregation::Sum,
                    direction: Direction::Increase,
                },
            )
            .await
            .unwrap()
            .item
            .id
    }

    async fn add(&self, user: Uuid, tracker: Uuid, note: Option<&str>) -> Uuid {
        self.entries
            .add(
                user,
                tracker,
                CreateEntryRequest {
                    value: Decimal::from(20),
                    occurred_at: None,
                    note: note.map(Into::into),
                },
            )
            .await
            .unwrap()
            .id
    }

    /// How many `tracking.entry_noted` events have been published.
    async fn noted(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM outbox WHERE event_type = 'tracking.entry_noted'")
            .fetch_one(self.db.pool())
            .await
            .unwrap()
    }

    /// Delivers the event the server published for a noted entry before T3 changed (T7.7.27),
    /// as one still waiting in the outbox at the deploy would be.
    async fn deliver_legacy(&self, user: Uuid, tracker: Uuid, entry: Uuid, note: &str) {
        let event = EntryNoted {
            entry_id: entry,
            item_id: tracker,
            user_id: user,
            local_date: chrono::NaiveDate::from_ymd_opt(2026, 11, 26).unwrap(),
            note: note.into(),
        };
        self.process.add_note(&event, &self.entries).await.unwrap();
    }

    async fn notes(&self, user: Uuid, tracker: Uuid) -> Vec<Option<String>> {
        let page = PageRequest::from_params(kernel::PageParams::default()).unwrap();
        self.entries
            .list(user, tracker, (None, None), &page)
            .await
            .unwrap()
            .items
            .into_iter()
            .map(|e| e.note)
            .collect()
    }
}

#[tokio::test]
async fn t3_an_entry_note_stays_on_the_entry_and_opens_no_page() {
    let w = World::new().await;
    let ada = w.user("ada@example.com").await;
    let tracker = w.tracker(ada).await;
    w.add(ada, tracker, None).await;
    w.add(ada, tracker, Some("Barre'da kaldım")).await;
    // T3, S1 (2026-12-06): no event, no page, no line; the note lives on the entry.
    assert_eq!(w.noted().await, 0);
    assert!(matches!(
        w.process.get(ada, tracker).await,
        Err(AppError::NotFound)
    ));
    let mut notes = w.notes(ada, tracker).await;
    notes.sort();
    assert_eq!(notes, vec![None, Some("Barre'da kaldım".into())]);
}

#[tokio::test]
async fn t3_a_note_left_in_the_outbox_still_lands_once() {
    let w = World::new().await;
    let ada = w.user("ada@example.com").await;
    let tracker = w.tracker(ada).await;
    let entry = w.add(ada, tracker, Some("Barre'da kaldım")).await;
    // Delivered twice (a retry): still one line, and the entry reads it from the page.
    w.deliver_legacy(ada, tracker, entry, "Barre'da kaldım")
        .await;
    w.deliver_legacy(ada, tracker, entry, "Barre'da kaldım")
        .await;
    let process = w.process.get(ada, tracker).await.unwrap();
    assert_eq!(process.page.process_of_item_id, Some(tracker));
    let doc = snapshots::load(w.db.pool(), process.page.item.id)
        .await
        .unwrap();
    assert_eq!(snapshots::plain_text(&doc), "26.11.2026 · Barre'da kaldım");
    assert_eq!(
        w.notes(ada, tracker).await,
        vec![Some("Barre'da kaldım".into())]
    );
}

#[tokio::test]
async fn t3_a_note_corrected_on_the_page_is_corrected_on_the_entry() {
    let w = World::new().await;
    let ada = w.user("ada@example.com").await;
    let tracker = w.tracker(ada).await;
    // An older note, already on the page before T3 changed: the page line stays its copy.
    let entry = w.add(ada, tracker, Some("Barre da kaldim")).await;
    w.deliver_legacy(ada, tracker, entry, "Barre da kaldim")
        .await;
    let page = w.process.get(ada, tracker).await.unwrap().page.item.id;

    // Someone fixes the line in the editor (here: the server applies the same change).
    w.collab
        .change(page, ada, |doc| {
            let scratch = snapshots::rebuild(Some(&snapshots::encode(doc)), &[]).unwrap();
            let before = scratch.transact().state_vector();
            let root = scratch.get_or_insert_xml_fragment("default");
            {
                let mut txn = scratch.transact_mut();
                let Some(XmlOut::Element(line)) = root.get(&txn, 0) else {
                    panic!("no line")
                };
                let Some(XmlOut::Text(text)) = line.get(&txn, 0) else {
                    panic!("no text")
                };
                let all = text.get_string(&txn);
                let len = u32::try_from(all.len()).unwrap();
                text.remove_range(&mut txn, 0, len);
                text.insert(&mut txn, 0, "26.11.2026 · Barre'da kaldım");
            }
            scratch.transact().encode_state_as_update_v1(&before)
        })
        .await
        .unwrap();
    assert_eq!(
        w.notes(ada, tracker).await,
        vec![Some("Barre'da kaldım".into())]
    );
    // Deleting the line deletes the note: the line is its only copy.
    w.collab
        .change(page, ada, |doc| {
            let scratch = snapshots::rebuild(Some(&snapshots::encode(doc)), &[]).unwrap();
            let before = scratch.transact().state_vector();
            let root = scratch.get_or_insert_xml_fragment("default");
            root.remove_range(&mut scratch.transact_mut(), 0, 1);
            scratch.transact().encode_state_as_update_v1(&before)
        })
        .await
        .unwrap();
    assert_eq!(w.notes(ada, tracker).await, vec![None]);
}

#[tokio::test]
async fn s1_writing_a_first_note_opens_the_page_once() {
    let w = World::new().await;
    let ada = w.user("ada@example.com").await;
    let task = w
        .items
        .create(
            ada,
            CreateItemRequest {
                kind: "task".into(),
                title: "Taşınma".into(),
                description: None,
            }
            .validate()
            .unwrap(),
        )
        .await
        .unwrap()
        .id;
    let opened = futures_util::future::join_all((0..3).map(|_| w.process.open(ada, task))).await;
    let pages: Vec<Uuid> = opened
        .into_iter()
        .map(|p| p.unwrap().page.item.id)
        .collect();
    assert!(pages.iter().all(|p| *p == pages[0]), "{pages:?}");
    let process = w.process.get(ada, task).await.unwrap();
    assert_eq!(process.latest, None);
    // A notebook cannot have a process page.
    let notebook = process.page.notebook_id;
    assert!(matches!(
        w.process.open(ada, notebook).await,
        Err(AppError::Conflict(_))
    ));
}

#[tokio::test]
async fn v2_the_page_follows_the_item_and_others_learn_nothing() {
    let w = World::new().await;
    let ada = w.user("ada@example.com").await;
    let bob = w.user("bob@example.com").await;
    let tracker = w.tracker(ada).await;
    let entry = w.add(ada, tracker, Some("gizli not")).await;
    w.deliver_legacy(ada, tracker, entry, "gizli not").await;
    let page = w.process.get(ada, tracker).await.unwrap().page.item.id;

    // Bob cannot see the item: no page, no latest line, no way to open one, not the page itself.
    assert!(matches!(
        w.process.get(bob, tracker).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.process.open(bob, tracker).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.notebooks.page(bob, page).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        w.process.get(bob, Uuid::now_v7()).await,
        Err(AppError::NotFound)
    ));
    // The page is linked to the item, so access to the item reaches it (V2).
    let links = w.items.links(ada, page).await.unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].item.id, tracker);
    let _ = Update::decode_v1(&w.collab.snapshot(page).await.unwrap()).unwrap();
}

#[tokio::test]
async fn s3_cards_get_latest_lines_only_for_what_the_caller_sees() {
    let w = World::new().await;
    let ada = w.user("ada@example.com").await;
    let bob = w.user("bob@example.com").await;
    let noted = w.tracker(ada).await;
    let silent = w.tracker(ada).await;
    let entry = w.add(ada, noted, Some("Barre'da kaldım")).await;
    w.deliver_legacy(ada, noted, entry, "Barre'da kaldım").await;

    let lines = w.process.latest_lines(ada, &[noted, silent]).await.unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].item_id, noted);
    assert_eq!(lines[0].line.text, "Barre'da kaldım");
    // Bob cannot see the item: nothing, as if it had no line.
    assert!(
        w.process
            .latest_lines(bob, &[noted, silent, Uuid::now_v7()])
            .await
            .unwrap()
            .is_empty()
    );
    // Once the page is unlinked from the item it no longer follows it (V2): only the owner of
    // the page still sees the line.
    let page = w.process.get(ada, noted).await.unwrap().page.item.id;
    w.items.unlink(ada, page, noted).await.unwrap();
    assert_eq!(
        w.process.latest_lines(ada, &[noted]).await.unwrap().len(),
        1
    );
    let too_many: Vec<Uuid> = (0..=notebooks::process::MAX_STATUS_LINE_ITEMS)
        .map(|_| Uuid::now_v7())
        .collect();
    assert!(matches!(
        w.process.latest_lines(ada, &too_many).await,
        Err(AppError::Validation(_))
    ));
}
