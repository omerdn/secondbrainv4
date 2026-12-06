-- D10 (T7.7.24): someone who joins a goal after an item was linked to it under K2, and cannot
-- see that item, waits for its owner's approval. Owned by the goals module (ADR-0007).
CREATE TABLE goal_access_requests (
    id           uuid        PRIMARY KEY CHECK (uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    goal_id      uuid        NOT NULL,
    item_id      uuid        NOT NULL,
    user_id      uuid        NOT NULL,
    requested_by uuid        NOT NULL,
    status       text        NOT NULL DEFAULT 'pending'
                             CHECK (status IN ('pending', 'accepted', 'declined')),
    created_at   timestamptz NOT NULL,
    answered_at  timestamptz
);

-- One open request per goal, item and person.
CREATE UNIQUE INDEX goal_access_requests_one_pending_idx
    ON goal_access_requests (goal_id, item_id, user_id) WHERE status = 'pending';
CREATE INDEX goal_access_requests_item_idx
    ON goal_access_requests (item_id) WHERE status = 'pending';
