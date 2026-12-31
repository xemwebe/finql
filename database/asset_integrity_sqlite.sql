-- Referential integrity between the table `assets` and the tables holding the
-- asset class specific data (`currencies`, `stocks`).
--
-- The composite foreign keys (id, asset_class) of the subtype tables make sure
-- that a subtype row belongs to an asset of exactly that class. The triggers
-- defined here cover what foreign keys cannot express:
--
--  * <table>_delete_asset: deleting a subtype row deletes the corresponding
--    asset as well, so no orphaned asset can be left behind. If the asset is
--    still referenced, e.g. by a transaction or a ticker, the delete is
--    rejected by the foreign keys of those tables and the whole statement
--    fails.
--  * <table>_keep_subtype: re-assigning the id of a subtype row must not leave
--    the former asset without a subtype row.
--
-- SQLite has no deferred constraint triggers, so there is no equivalent of the
-- PostgreSQL `assets_require_subtype` commit-time check that an asset has a
-- row in the table of its asset class. Instead, the data handlers insert an
-- asset and its subtype row within one transaction, which maintains the
-- invariant.
--
-- This script is idempotent. It is used by SqliteDB::init() and can be re-run
-- on its own to update the triggers.

-- currencies
CREATE TRIGGER IF NOT EXISTS currencies_delete_asset
    AFTER DELETE ON currencies
    FOR EACH ROW
BEGIN
    DELETE FROM assets WHERE id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS currencies_keep_subtype
    AFTER UPDATE OF id ON currencies
    FOR EACH ROW
    WHEN OLD.id <> NEW.id
BEGIN
    SELECT RAISE(ABORT, 'cannot change id of currency row: asset would be left without a subtype row')
    WHERE NOT EXISTS (SELECT 1 FROM stocks WHERE id = OLD.id);
END;

-- stocks
CREATE TRIGGER IF NOT EXISTS stocks_delete_asset
    AFTER DELETE ON stocks
    FOR EACH ROW
BEGIN
    DELETE FROM assets WHERE id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS stocks_keep_subtype
    AFTER UPDATE OF id ON stocks
    FOR EACH ROW
    WHEN OLD.id <> NEW.id
BEGIN
    SELECT RAISE(ABORT, 'cannot change id of stock row: asset would be left without a subtype row')
    WHERE NOT EXISTS (SELECT 1 FROM currencies WHERE id = OLD.id);
END;
