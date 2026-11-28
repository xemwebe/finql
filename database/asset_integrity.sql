-- Referential integrity between the table `assets` and the tables holding the
-- asset class specific data (`currencies`, `stocks`, ...).
--
-- The composite foreign keys (id, asset_class) of the subtype tables make sure
-- that a subtype row belongs to an asset of exactly that class. The triggers
-- defined here cover what foreign keys cannot express:
--
--  * assets_require_subtype: an asset must have a row in the table of its
--    asset class. Checked at commit time (deferred), so that an asset and its
--    subtype row can be inserted in one transaction.
--  * <table>_delete_asset: deleting a subtype row (or truncating the subtype
--    table) deletes the corresponding asset(s) as well, so no orphaned asset
--    can be left behind. If an asset is still referenced, e.g. by a
--    transaction or ticker, the delete is rejected by the foreign keys of
--    those tables and the whole statement fails.
--  * <table>_keep_subtype: re-assigning the id of a subtype row must not leave
--    the former asset without a subtype row.
--
-- When a new asset class is added, extend the CASE expression in
-- check_asset_has_subtype() and add the three triggers for the new subtype
-- table.
--
-- This script is idempotent. It is used by PostgresDB::init() and by
-- migrateToV12.sql, and can be re-run on its own to update the triggers.

CREATE OR REPLACE FUNCTION check_asset_has_subtype() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    aid INTEGER;
    cls VARCHAR(20);
    has_subtype BOOLEAN;
BEGIN
    IF TG_OP = 'INSERT' THEN
        aid := NEW.id;
    ELSE
        aid := OLD.id;
    END IF;

    SELECT asset_class INTO cls FROM assets WHERE id = aid;
    IF NOT FOUND THEN
        -- the asset has been removed again within the same transaction
        RETURN NULL;
    END IF;

    has_subtype := CASE cls
        WHEN 'currency' THEN EXISTS (SELECT 1 FROM currencies WHERE id = aid)
        WHEN 'stock'    THEN EXISTS (SELECT 1 FROM stocks WHERE id = aid)
        ELSE FALSE
    END;
    IF NOT has_subtype THEN
        RAISE EXCEPTION 'asset % of class "%" has no matching row in its asset class table', aid, cls
            USING ERRCODE = 'foreign_key_violation';
    END IF;
    RETURN NULL;
END $$;

-- Generic: removes the asset belonging to a deleted subtype row. For TRUNCATE
-- the asset class is passed as trigger argument.
CREATE OR REPLACE FUNCTION delete_parent_asset() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        DELETE FROM assets WHERE asset_class = TG_ARGV[0];
    ELSE
        DELETE FROM assets WHERE id = OLD.id;
    END IF;
    RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS assets_require_subtype ON assets;
CREATE CONSTRAINT TRIGGER assets_require_subtype
    AFTER INSERT ON assets
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION check_asset_has_subtype();

-- currencies
DROP TRIGGER IF EXISTS currencies_keep_subtype ON currencies;
CREATE CONSTRAINT TRIGGER currencies_keep_subtype
    AFTER UPDATE OF id ON currencies
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION check_asset_has_subtype();

DROP TRIGGER IF EXISTS currencies_delete_asset ON currencies;
CREATE TRIGGER currencies_delete_asset
    AFTER DELETE ON currencies
    FOR EACH ROW EXECUTE FUNCTION delete_parent_asset();

DROP TRIGGER IF EXISTS currencies_truncate_asset ON currencies;
CREATE TRIGGER currencies_truncate_asset
    AFTER TRUNCATE ON currencies
    FOR EACH STATEMENT EXECUTE FUNCTION delete_parent_asset('currency');

-- stocks
DROP TRIGGER IF EXISTS stocks_keep_subtype ON stocks;
CREATE CONSTRAINT TRIGGER stocks_keep_subtype
    AFTER UPDATE OF id ON stocks
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION check_asset_has_subtype();

DROP TRIGGER IF EXISTS stocks_delete_asset ON stocks;
CREATE TRIGGER stocks_delete_asset
    AFTER DELETE ON stocks
    FOR EACH ROW EXECUTE FUNCTION delete_parent_asset();

DROP TRIGGER IF EXISTS stocks_truncate_asset ON stocks;
CREATE TRIGGER stocks_truncate_asset
    AFTER TRUNCATE ON stocks
    FOR EACH STATEMENT EXECUTE FUNCTION delete_parent_asset('stock');
