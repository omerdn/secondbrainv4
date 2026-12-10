-- Where a page shared with someone shows among their own notebooks (PRD Y7, Y8, T7.7.35). A
-- placement is personal: it gives no access and does not change who owns the page (Y5). A
-- shared page with no placement shows in the person's default notebook. New table only, so the
-- running version is unaffected (ADR-0022).
CREATE TABLE page_placements (
    user_id     uuid        NOT NULL,
    page_id     uuid        NOT NULL REFERENCES pages (item_id) ON DELETE CASCADE,
    notebook_id uuid        NOT NULL REFERENCES notebooks (item_id) ON DELETE CASCADE,
    updated_at  timestamptz NOT NULL,
    PRIMARY KEY (user_id, page_id)
);

CREATE INDEX page_placements_notebook_idx ON page_placements (notebook_id);
