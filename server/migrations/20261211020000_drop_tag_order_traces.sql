-- Contract step of T7.6.17 (T7.6.18, PRD E5a). Owned by the `items` crate.
-- "Recently used first" was dropped on 2026-12-05; the strip follows only the person's own order.
-- Its traces go: the per-person mode table and the last-use time. No released client reads
-- them (desktop and mobile packages are not distributed yet; the web client never did).

DROP TABLE tag_order_prefs;
ALTER TABLE tag_usage DROP COLUMN last_used_at;
