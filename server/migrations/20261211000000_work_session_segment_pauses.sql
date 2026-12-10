-- W4 (T7.7.41): when a segment was paused and resumed, so the log shows the times. A pause
-- with no resume lasted until the segment ended. Owned by the sessions crate (ADR-0007).
CREATE TABLE work_session_segment_pauses (
    segment_id uuid        NOT NULL REFERENCES work_session_segments (id) ON DELETE CASCADE,
    paused_at  timestamptz NOT NULL,
    resumed_at timestamptz,
    PRIMARY KEY (segment_id, paused_at),
    CHECK (resumed_at IS NULL OR resumed_at >= paused_at)
);
