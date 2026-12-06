-- A username someone gave up stays theirs for 30 days (PRD AK6, T7.7.14): nobody else may take
-- it in that time, so a link or a friend's memory does not land on a stranger. Owned by the
-- `identity` crate. Additive only. The releaser may take the name back.

CREATE TABLE released_usernames (
    username_key text        NOT NULL CHECK (username_key <> ''),
    released_by  uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    released_at  timestamptz NOT NULL
);

CREATE INDEX released_usernames_key_idx ON released_usernames (username_key, released_at DESC);
