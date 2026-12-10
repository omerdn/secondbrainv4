-- Usernames and equal goal weights (PRD AK6, D3, T7.7.46), last contract step. Nothing reads
-- or writes these since the previous migration's release: others see the username (T7.7.47) and
-- every linked item weighs the same (T7.7.20).
ALTER TABLE users DROP COLUMN display_name;
DROP TABLE goal_links;
