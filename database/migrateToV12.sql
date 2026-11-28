-- Migration to enforce referential integrity between `assets` and the tables
-- holding the asset class specific data (`currencies`, `stocks`).
--
-- Usage (psql is required because of the \ir meta command):
--   psql -v ON_ERROR_STOP=1 -f migrateToV12.sql <connection string>
--
-- The script runs in a single transaction and aborts without any change if the
-- existing data is inconsistent. Take a backup before running it.

BEGIN;

-- 1. Refuse to migrate inconsistent data and report the offending assets.
DO $$
DECLARE
    bad TEXT;
BEGIN
    SELECT string_agg(a.id || ' (' || a.asset_class || ')', ', ' ORDER BY a.id) INTO bad
    FROM assets a
        LEFT JOIN stocks s ON s.id = a.id
        LEFT JOIN currencies c ON c.id = a.id
    WHERE (a.asset_class = 'stock'    AND s.id IS NULL)
       OR (a.asset_class = 'currency' AND c.id IS NULL)
       OR (s.id IS NOT NULL AND c.id IS NOT NULL)
       OR a.asset_class NOT IN ('stock', 'currency');
    IF bad IS NOT NULL THEN
        RAISE EXCEPTION 'inconsistent assets found, fix them before migrating: %', bad;
    END IF;
END $$;

-- 2. Valid asset classes
CREATE TABLE IF NOT EXISTS asset_classes (
    asset_class VARCHAR(20) PRIMARY KEY
);
INSERT INTO asset_classes (asset_class)
    VALUES ('currency'), ('stock')
    ON CONFLICT DO NOTHING;

ALTER TABLE assets
    ADD CONSTRAINT assets_asset_class_fkey
        FOREIGN KEY (asset_class) REFERENCES asset_classes(asset_class);
-- target of the composite foreign keys of the subtype tables
ALTER TABLE assets
    ADD CONSTRAINT assets_id_asset_class_key UNIQUE (id, asset_class);

-- 3. Drop the old single column foreign keys from the subtype tables to assets
--    (whatever they are named) ...
DO $$
DECLARE
    fk RECORD;
BEGIN
    FOR fk IN
        SELECT con.conrelid::regclass AS tbl, con.conname
        FROM pg_constraint con
        WHERE con.contype = 'f'
          AND con.confrelid = 'assets'::regclass
          AND con.conrelid IN ('currencies'::regclass, 'stocks'::regclass)
          AND array_length(con.conkey, 1) = 1
    LOOP
        EXECUTE format('ALTER TABLE %s DROP CONSTRAINT %I', fk.tbl, fk.conname);
    END LOOP;
END $$;

-- 4. ... and replace them by composite ones including the asset class.
--    The default fills the new column for all existing rows.
ALTER TABLE currencies
    ADD COLUMN asset_class VARCHAR(20) NOT NULL DEFAULT 'currency'
        CHECK (asset_class = 'currency'),
    ADD CONSTRAINT currencies_asset_fkey FOREIGN KEY (id, asset_class)
        REFERENCES assets (id, asset_class) DEFERRABLE INITIALLY IMMEDIATE;

ALTER TABLE stocks
    ADD COLUMN asset_class VARCHAR(20) NOT NULL DEFAULT 'stock'
        CHECK (asset_class = 'stock'),
    ADD CONSTRAINT stocks_asset_fkey FOREIGN KEY (id, asset_class)
        REFERENCES assets (id, asset_class) DEFERRABLE INITIALLY IMMEDIATE;

-- 5. Triggers ensuring that every asset has a subtype row, and that deleting
--    a subtype row deletes its asset as well
\ir asset_integrity.sql

COMMIT;
