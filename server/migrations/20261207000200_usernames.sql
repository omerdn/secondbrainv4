-- Usernames (PRD AK6, T7.7.12). Expand step: `display_name` stays until a later contract step.
--
-- `username` is shown as written; `username_key` makes it unique regardless of letter case and
-- of the Turkish letters (ç ğ ı ö ş ü fold onto c g i o s u). The fold below must match
-- `identity::username::key`: translate the Turkish letters first, then lower-case what is left,
-- which is plain ASCII by then, so no collation can change the result.
ALTER TABLE users ADD COLUMN username text, ADD COLUMN username_key text;

-- Every existing account gets a name made from its display name: the allowed characters kept
-- (ASCII letters and digits, the Turkish letters, '.' and '_'), padded with '_' to 3, cut to 30;
-- 'user' when nothing is left. A name already taken gets a number (2, 3…), oldest account first.
DO $$
DECLARE
    account record;
    base text;
    suffix text;
    candidate text;
    attempt integer;
BEGIN
    FOR account IN SELECT id, display_name FROM users ORDER BY created_at, id LOOP
        base := left(regexp_replace(account.display_name, '[^A-Za-z0-9çğıöşüÇĞİÖŞÜ._]', '', 'g'), 30);
        IF base = '' THEN
            base := 'user';
        END IF;
        base := rpad(base, greatest(char_length(base), 3), '_');
        attempt := 1;
        LOOP
            IF attempt = 1 THEN
                candidate := base;
            ELSE
                suffix := attempt::text;
                candidate := left(base, 30 - char_length(suffix)) || suffix;
            END IF;
            EXIT WHEN NOT EXISTS (
                SELECT 1 FROM users
                WHERE username_key = lower(translate(candidate, 'çğıöşüÇĞİÖŞÜ', 'cgiosuCGIOSU'))
            );
            attempt := attempt + 1;
        END LOOP;
        UPDATE users
        SET username = candidate,
            username_key = lower(translate(candidate, 'çğıöşüÇĞİÖŞÜ', 'cgiosuCGIOSU'))
        WHERE id = account.id;
    END LOOP;
END
$$;

ALTER TABLE users
    ALTER COLUMN username SET NOT NULL,
    ALTER COLUMN username_key SET NOT NULL,
    ADD CONSTRAINT users_username_chars CHECK (
        username ~ '^[A-Za-z0-9çğıöşüÇĞİÖŞÜ._]{3,30}$'
    );

CREATE UNIQUE INDEX users_username_key_key ON users (username_key);
