-- Membership through goals (PRD D8, D9, ADR-0029, T7.7.23). Owned by the `access` crate.
--
-- A membership row carries its source: direct (`via_goal` is NULL, every row so far) or through
-- a goal (`via_goal` names it). One person may hold the same role from both sources, so the
-- primary key gives way to a unique index that counts NULL as a value. Only watchers come
-- through a goal.
--
-- `goal_shared` (item -> goal) marks an item linked to a goal under K1 or K3: the goal's members
-- watch it through the goal for as long as the link stands. It grants nothing by itself.
--
-- Expand only: older servers keep reading and writing direct rows.

ALTER TABLE access_relations ADD COLUMN via_goal uuid;

ALTER TABLE access_relations DROP CONSTRAINT access_relations_pkey;
CREATE UNIQUE INDEX access_relations_source_key
    ON access_relations (object_type, object_id, relation, subject_type, subject_id, via_goal)
    NULLS NOT DISTINCT;
-- The goal's side of the source, for leaving a goal or unlinking from it.
CREATE INDEX access_relations_via_goal_idx
    ON access_relations (via_goal) WHERE via_goal IS NOT NULL;

ALTER TABLE access_relations ADD CONSTRAINT access_relations_via_goal_check CHECK (
    via_goal IS NULL OR relation = 'watcher'
);

ALTER TABLE access_relations DROP CONSTRAINT access_relations_shape_check;
ALTER TABLE access_relations ADD CONSTRAINT access_relations_shape_check CHECK (
    CASE relation
        WHEN 'owner'       THEN object_type = 'item' AND subject_type = 'user'
        WHEN 'owned_by'    THEN object_type = 'item' AND subject_type = 'team'
        WHEN 'assignee'    THEN object_type = 'item' AND subject_type = 'user'
        WHEN 'watcher'     THEN object_type = 'item' AND subject_type = 'user'
        WHEN 'admin'       THEN object_type = 'team' AND subject_type = 'user'
        WHEN 'manager'     THEN object_type = 'team' AND subject_type = 'user'
        WHEN 'member'      THEN object_type = 'team' AND subject_type = 'user'
        WHEN 'guest'       THEN object_type = 'team' AND subject_type = 'user'
        WHEN 'in_notebook' THEN object_type = 'item' AND subject_type = 'item'
        WHEN 'editor'      THEN object_type = 'item' AND subject_type = 'user'
        WHEN 'viewer'      THEN object_type = 'item' AND subject_type = 'user'
        WHEN 'linked_to'   THEN object_type = 'item' AND subject_type = 'item'
        WHEN 'goal_shared' THEN object_type = 'item' AND subject_type = 'item'
        ELSE false
    END
);
