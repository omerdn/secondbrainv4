//! Process pages (PRD `S1`–`S3`, `T3`, T8.6.10): an object's own page in a notebook, made when the
//! first note is written, and its last line on the object's card and in its detail.
//!
//! The server makes the page on `POST /items/{id}/process-page` and puts it in the default
//! notebook of the object's owner, or of its team (`S2`). An entry note stays with its entry and
//! makes no page (`T3`); the lines older entries wrote keep their `blockId` and `date` in the editor.

use std::collections::HashMap;
use std::future::Future;

use chrono::NaiveDate;
use futures_util::future::select_all;
use uuid::Uuid;

use crate::contracts::notebooks::{ItemStatusLine, StatusLine};
use crate::i18n::Language;
use crate::key;
use crate::state::{Query, Store, Topic};

/// Objects one `/process-lines` request may ask about.
pub const MAX_IDS: usize = 100;

/// The kinds that have a process page; a notebook or a page is itself writing.
pub fn has_page(kind: &str) -> bool {
    matches!(kind, "task" | "routine" | "goal" | "tracker")
}

/// The ids to ask about together: sorted, each once, at most [`MAX_IDS`] at a time, so the same
/// cards ask the same thing.
pub fn batches(ids: &[Uuid]) -> Vec<Vec<Uuid>> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    ids.chunks(MAX_IDS).map(<[Uuid]>::to_vec).collect()
}

/// The last lines of `ids`; objects the user cannot see, or without a page, have none.
pub fn lines(ids: &[Uuid]) -> Query<Vec<ItemStatusLine>> {
    let joined: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    // A new page or link may add one.
    Query::new("/process-lines")
        .param("ids", joined.join(","))
        .about(written())
        .about(Topic::kind("page"))
        .about(Topic::Items)
}

/// What a page that was written on concerns: writing goes over the page's own channel and the
/// server says nothing of it, so the editor tells the store when it leaves a page.
pub fn written() -> Topic {
    Topic::kind("process-line")
}

/// The last lines of `ids`, for a list of cards: `put` gets every line known so far, now and after
/// each change, until it returns `false` or the store ends. The cards ask in [`batches`], so a long
/// list makes few requests.
pub fn follow_lines(
    store: &Store,
    ids: &[Uuid],
    put: impl Fn(HashMap<Uuid, StatusLine>) -> bool + 'static,
) -> impl Future<Output = ()> + 'static {
    let mut observers: Vec<_> = batches(ids)
        .iter()
        .map(|batch| store.observe(&lines(batch)))
        .collect();
    async move {
        loop {
            let mut found = HashMap::new();
            for observer in &mut observers {
                for line in observer
                    .snapshot()
                    .data
                    .iter()
                    .flat_map(|lines| lines.iter())
                {
                    found.insert(line.item_id, line.line.clone());
                }
            }
            if !put(found) || observers.is_empty() {
                return;
            }
            let changes = observers
                .iter_mut()
                .map(|observer| Box::pin(observer.changed()));
            let (alive, _, _) = select_all(changes).await;
            if !alive {
                return;
            }
        }
    }
}

/// "Barre'da kaldım · 3 gün önce" (`S3`): an entry's line says how long ago it was, a line
/// someone wrote says only itself.
pub fn line_text(line: &StatusLine, today: NaiveDate, language: Language) -> String {
    let Some(date) = line.date else {
        return line.text.clone();
    };
    let days = (today - date).num_days();
    let when = match days {
        ..=0 => language.text(key!("items.statusLine.today")).to_owned(),
        1 => language.text(key!("items.statusLine.yesterday")).to_owned(),
        _ => language.count(key!("items.statusLine.daysAgo"), days, &[]),
    };
    format!("{} · {when}", line.text)
}

#[cfg(test)]
mod tests;
