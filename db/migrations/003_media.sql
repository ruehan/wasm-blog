BEGIN;
ALTER TABLE galpi.media ADD COLUMN display_name text NOT NULL DEFAULT '';
COMMIT;
