-- A personal kanban column may have a color (PRD G6a, T7.7.16). Columns belong to one user, so
-- the color is that user's. Owned by the `tasks` crate. Additive only.

ALTER TABLE user_board_columns
    ADD COLUMN color text CHECK (color ~ '^#[0-9a-f]{6}$');
