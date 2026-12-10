-- R14 (T7.7.29): an entry written for a routine completion carries the completion's id (the
-- routine's own entry), so a repeated delivery writes it once and undoing the completion finds it.
ALTER TABLE tracker_entries ADD COLUMN source_entry_id uuid;

CREATE UNIQUE INDEX tracker_entries_source_idx
    ON tracker_entries (tracker_item_id, source_entry_id)
    WHERE source_entry_id IS NOT NULL;

CREATE INDEX tracker_entries_source_lookup_idx
    ON tracker_entries (source_entry_id)
    WHERE source_entry_id IS NOT NULL;
