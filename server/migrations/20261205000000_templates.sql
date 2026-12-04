-- Templates (T7.3.3, ADR-0026). Owned by the `templates` crate. Additive only.
--
-- A template is the reusable structure of an object (`body`, JSON by kind); it keeps no
-- personal data. System templates live in code, not here, so every row has an owner; no foreign
-- key to users (owned by another module): the account deletion hook removes a person's rows.
-- `visibility` 'public' is reserved for the catalog; people cannot choose it yet. `package_key`
-- is a placeholder for the package a template may belong to later (T7.1.x).

CREATE TABLE templates (
    id          uuid        PRIMARY KEY CHECK (uuid_extract_version(id) IS NOT DISTINCT FROM 7),
    owner_id    uuid        NOT NULL,
    kind        text        NOT NULL CHECK (kind IN ('task', 'routine', 'goal', 'tracker', 'notebook')),
    title       text        NOT NULL,
    description text,
    body        jsonb       NOT NULL,
    visibility  text        NOT NULL CHECK (visibility IN ('private', 'friends', 'public')),
    package_key text,
    created_at  timestamptz NOT NULL,
    updated_at  timestamptz NOT NULL
);

CREATE INDEX templates_owner ON templates (owner_id, updated_at DESC);
