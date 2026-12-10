-- Templates shared with chosen friends (T7.7.45, ŞB3). Owned by the `templates` crate.
-- Additive: the visibility check only widens ('selected' is new), and the chosen people get
-- their own table. No foreign key to users (owned by another module): the account deletion hook
-- removes a person's rows on both sides.

ALTER TABLE templates DROP CONSTRAINT templates_visibility_check;
ALTER TABLE templates ADD CONSTRAINT templates_visibility_check
    CHECK (visibility IN ('private', 'friends', 'selected', 'public'));

CREATE TABLE template_shares (
    template_id uuid NOT NULL REFERENCES templates (id) ON DELETE CASCADE,
    user_id     uuid NOT NULL,
    PRIMARY KEY (template_id, user_id)
);

CREATE INDEX template_shares_user ON template_shares (user_id);
