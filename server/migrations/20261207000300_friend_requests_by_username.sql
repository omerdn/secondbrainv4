-- Friend requests are addressed by username, not e-mail (PRD AK6, T7.7.13). Additive: older
-- requests keep `to_email`; new ones carry the name as the sender typed it (`to_name`) and its
-- folded key (`to_key`, the same fold as `users.username_key`). As before, `to_user` is set only
-- when the name belongs to someone, and the sender cannot tell (AK2).

ALTER TABLE friend_requests
    ADD COLUMN to_name text,
    ADD COLUMN to_key  text,
    ALTER COLUMN to_email DROP NOT NULL,
    ADD CONSTRAINT friend_requests_addressed
        CHECK (to_email IS NOT NULL OR (to_name IS NOT NULL AND to_key IS NOT NULL AND to_key <> ''));

-- One open request from a sender to a name.
CREATE UNIQUE INDEX friend_requests_pending_name_key ON friend_requests (from_user, to_key)
    WHERE status = 'pending' AND to_key IS NOT NULL;
