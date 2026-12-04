-- Tag strip order (T7.6.11, PRD E5a). Owned by the `items` crate. Additive only (expand).
--
-- Per person: which order the strip uses, and for each visible tag when they last used it and
-- where they placed it in their own order. A team tag's row belongs to one person and changes
-- nothing for teammates. No foreign key to users (owned by another module): the account deletion
-- hook removes a person's rows. Deleting a tag removes its rows.

CREATE TABLE tag_order_prefs (
    user_id    uuid        PRIMARY KEY,
    mode       text        NOT NULL CHECK (mode IN ('recent', 'custom')),
    updated_at timestamptz NOT NULL
);

CREATE TABLE tag_usage (
    user_id      uuid        NOT NULL,
    tag_id       uuid        NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    last_used_at timestamptz,
    position     integer     CHECK (position >= 0),
    PRIMARY KEY (user_id, tag_id)
);

CREATE INDEX tag_usage_tag_id_idx ON tag_usage (tag_id);
