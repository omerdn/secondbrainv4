-- Versioned routine completion mode (T7.7.7, PRD R5a). Owned by the `routines` crate. Additive
-- only (expand).
--
-- A mode change takes effect from the routine's today and past days keep the mode they had, as
-- plan versions do (R11). The modes live apart from `routine_schedules` because a plan version's
-- first day anchors its rules (DTSTART): splitting one to change the mode would move the days
-- of an "every N days" plan. Each routine starts with its current mode from its first day.
-- `routines.completion_mode` stays and keeps the mode in effect today.

CREATE TABLE routine_completion_modes (
    routine_id      uuid NOT NULL REFERENCES routines (item_id) ON DELETE CASCADE,
    valid_from      date NOT NULL,
    completion_mode text NOT NULL CHECK (completion_mode IN ('pool', 'individual')),
    PRIMARY KEY (routine_id, valid_from)
);

INSERT INTO routine_completion_modes (routine_id, valid_from, completion_mode)
SELECT item_id, start_date, completion_mode FROM routines;
