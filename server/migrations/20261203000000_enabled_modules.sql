-- Add-on modules turned on for a person or a team (PRD M1, ARCHITECTURE §13, T6.1.1). Owned by
-- the `items` crate, because a module's objects are items (`kind = 'module:<key>'` or
-- `'module:<key>-<name>'`) and `items` tells `access` which of them are switched off. A module
-- without a row is off. No foreign keys to users or teams (owned by other modules).

CREATE TABLE enabled_modules (
    module_key text        NOT NULL CHECK (module_key ~ '^[a-z0-9_]{1,30}$'),
    user_id    uuid,
    team_id    uuid,
    enabled_by uuid        NOT NULL,
    enabled_at timestamptz NOT NULL,
    -- Exactly one owner, a person or a team.
    CONSTRAINT enabled_modules_owner_check CHECK ((user_id IS NULL) <> (team_id IS NULL))
);

CREATE UNIQUE INDEX enabled_modules_user_idx ON enabled_modules (user_id, module_key)
    WHERE user_id IS NOT NULL;
CREATE UNIQUE INDEX enabled_modules_team_idx ON enabled_modules (team_id, module_key)
    WHERE team_id IS NOT NULL;
