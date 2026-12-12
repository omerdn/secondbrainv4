-- T7.8.22 (PRD D11): a goal can be marked done by hand. Additive: the running server ignores the
-- column. A goal's item carries its status like a task's does (20261127000700), so filters can
-- match it; from now on the goals module keeps it in sync, and this fills the existing goals.
ALTER TABLE goals ADD COLUMN completed_at timestamptz;

UPDATE items SET status = 'open' WHERE kind = 'goal' AND status IS NULL;
