-- Usernames (PRD AK6, T7.7.46), first contract step: the server no longer writes
-- `display_name` (T7.7.47 stopped reading it), so new accounts leave it empty. The column and
-- the retired `goal_links` table are dropped in the next migration, once this one is live.
ALTER TABLE users ALTER COLUMN display_name DROP NOT NULL;
