-- Account date format preference (T7.7.10, PRD UX9). Owned by the `identity` crate. Additive
-- only (expand): every account starts with the default, day first.

ALTER TABLE users
    ADD COLUMN date_format text NOT NULL DEFAULT 'dd.mm.yyyy'
        CHECK (date_format IN ('dd.mm.yyyy', 'yyyy.mm.dd', 'mm/dd/yyyy', 'yyyy-mm-dd'));
