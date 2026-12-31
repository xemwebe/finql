use async_trait::async_trait;
use sqlx::Row;

use crate::datatypes::{
    Asset, AssetHandler, AssetSelector, AssetSelectorExtended, Currency, CurrencyISOCode,
    DataError, DataItem, Stock,
};

use super::SqliteDB;

/// Handler for globally available Asset data
#[async_trait]
impl AssetHandler for SqliteDB {
    async fn insert_asset(&self, asset: &Asset) -> Result<i32, DataError> {
        let asset = asset.to_owned();
        // All statements must run on the transaction, not on the pool, otherwise
        // a failing insert of the asset class data leaves an orphaned asset behind.
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("INSERT INTO assets (asset_class) VALUES (?1) RETURNING id")
            .bind(asset.class())
            .fetch_one(&mut *tx)
            .await?;
        let id: i32 = row.try_get("id")?;

        match asset {
            Asset::Currency(c) => {
                sqlx::query(
                    "INSERT INTO currencies (id, iso_code, rounding_digits) VALUES (?1, ?2, ?3)",
                )
                .bind(id)
                .bind(c.iso_code.to_string())
                .bind(c.rounding_digits)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(id)
            }
            Asset::Stock(s) => {
                sqlx::query(
                    "INSERT INTO stocks (id, name, isin, wkn, note) VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .bind(id)
                .bind(s.name)
                .bind(s.isin)
                .bind(s.wkn)
                .bind(s.note)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(id)
            }
        }
    }

    async fn get_asset_id(&self, asset: &Asset) -> Option<i32> {
        let row = match asset {
            Asset::Currency(c) => sqlx::query("SELECT id FROM currencies WHERE iso_code = ?1")
                .bind(c.iso_code.to_string())
                .fetch_one(&self.pool)
                .await
                .ok(),
            Asset::Stock(s) => {
                if let Some(wkn) = &s.wkn {
                    sqlx::query("SELECT id FROM stocks WHERE wkn = ?1")
                        .bind(wkn)
                        .fetch_one(&self.pool)
                        .await
                        .ok()
                } else if let Some(isin) = &s.isin {
                    sqlx::query("SELECT id FROM stocks WHERE isin = ?1")
                        .bind(isin)
                        .fetch_one(&self.pool)
                        .await
                        .ok()
                } else {
                    sqlx::query("SELECT id FROM stocks WHERE name = ?1")
                        .bind(&s.name)
                        .fetch_one(&self.pool)
                        .await
                        .ok()
                }
            }
        };

        match row {
            Some(row) => row.try_get::<i32, _>("id").ok(),
            None => None,
        }
    }

    async fn get_asset_by_id(&self, id: i32) -> Result<Asset, DataError> {
        let row = sqlx::query("SELECT asset_class FROM assets WHERE id = ?1")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        let asset_class: String = row.try_get("asset_class")?;

        match asset_class.as_str() {
            "currency" => {
                let row = sqlx::query(
                    "SELECT
                         id,
                         iso_code,
                         rounding_digits
                     FROM currencies
                     WHERE id = ?1",
                )
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
                let iso_code: String = row.try_get("iso_code")?;
                let rounding_digits: i32 = row.try_get("rounding_digits")?;

                Ok(Asset::Currency(Currency::new(
                    Some(id),
                    CurrencyISOCode::new(&iso_code)?,
                    Some(rounding_digits),
                )))
            }
            "stock" => {
                let row = sqlx::query(
                    "SELECT
                        id,
                        name,
                        isin,
                        wkn,
                        note
                     FROM stocks s
                     WHERE id = ?1",
                )
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
                let name: String = row.try_get("name")?;
                let isin: Option<String> = row.try_get("isin")?;
                let wkn: Option<String> = row.try_get("wkn")?;
                let note: Option<String> = row.try_get("note")?;

                Ok(Asset::Stock(Stock::new(Some(id), name, isin, wkn, note)))
            }
            _ => Err(DataError::InvalidAsset(asset_class)),
        }
    }

    async fn get_asset_by_isin(&self, isin: &str) -> Result<Asset, DataError> {
        let row = sqlx::query(
            "SELECT
                   id,
                   name,
                   isin,
                   wkn,
                   note
                 FROM stocks
                 WHERE isin = ?1",
        )
        .bind(isin)
        .fetch_one(&self.pool)
        .await?;
        let id: i32 = row.try_get("id")?;
        let name: String = row.try_get("name")?;
        let isin: Option<String> = row.try_get("isin")?;
        let wkn: Option<String> = row.try_get("wkn")?;
        let note: Option<String> = row.try_get("note")?;

        Ok(Asset::Stock(Stock::new(Some(id), name, isin, wkn, note)))
    }

    async fn get_all_assets(&self) -> Result<Vec<Asset>, DataError> {
        let mut assets = Vec::new();
        for row in sqlx::query("SELECT id FROM assets")
            .fetch_all(&self.pool)
            .await?
        {
            let id: i32 = row.try_get("id")?;
            assets.push(self.get_asset_by_id(id).await?);
        }
        Ok(assets)
    }

    /// Return AssetSelector for all assets
    async fn get_asset_list(&self) -> Result<Vec<AssetSelector>, DataError> {
        let mut assets = Vec::new();
        for row in sqlx::query(
            r#"SELECT
                a.id,
                a.asset_class,
                CASE
                    WHEN a.asset_class='currency' THEN c.iso_code
                    ELSE s.name
                END as name
            FROM
                assets a
                LEFT JOIN stocks s ON a.id = s.id
                LEFT JOIN currencies c ON a.id = c.id"#,
        )
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let class: String = row.try_get("asset_class")?;
            assets.push(AssetSelector { id, name, class });
        }
        Ok(assets)
    }

    /// Return AssetSelectorExtended for all assets (includes stock WKN, ISIN, note)
    async fn get_asset_list_extended(&self) -> Result<Vec<AssetSelectorExtended>, DataError> {
        let mut assets = Vec::new();
        for row in sqlx::query(
            r#"SELECT
                a.id,
                a.asset_class,
                CASE
                    WHEN a.asset_class='currency' THEN c.iso_code
                    ELSE s.name
                END as name,
                s.wkn,
                s.isin,
                s.note
            FROM
                assets a
                LEFT JOIN stocks s ON a.id = s.id
                LEFT JOIN currencies c ON a.id = c.id"#,
        )
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let class: String = row.try_get("asset_class")?;
            let wkn: Option<String> = row.try_get("wkn")?;
            let isin: Option<String> = row.try_get("isin")?;
            let note: Option<String> = row.try_get("note")?;
            assets.push(AssetSelectorExtended {
                id,
                name,
                class,
                wkn,
                isin,
                note,
            });
        }
        Ok(assets)
    }

    async fn update_asset(&self, asset: &Asset) -> Result<(), DataError> {
        match asset {
            Asset::Currency(c) => {
                if let Some(id) = c.id {
                    sqlx::query(
                        "UPDATE currencies
                        SET
                            iso_code=?2,
                            rounding_digits=?3
                        WHERE id=?1;",
                    )
                    .bind(id)
                    .bind(c.iso_code.to_string())
                    .bind(c.rounding_digits)
                    .execute(&self.pool)
                    .await?;
                    Ok(())
                } else {
                    Err(DataError::NotFound(
                        "not yet stored to database".to_string(),
                    ))
                }
            }
            Asset::Stock(s) => {
                if let Some(id) = s.id {
                    sqlx::query(
                        "UPDATE stocks
                        SET
                            name=?2,
                            isin=?3,
                            wkn=?4,
                            note=?5
                        WHERE id=?1;",
                    )
                    .bind(id)
                    .bind(&s.name)
                    .bind(&s.isin)
                    .bind(&s.wkn)
                    .bind(&s.note)
                    .execute(&self.pool)
                    .await?;
                    Ok(())
                } else {
                    Err(DataError::NotFound(
                        "not yet stored to database".to_string(),
                    ))
                }
            }
        }
    }

    async fn delete_asset(&self, id: i32) -> Result<(), DataError> {
        let row = sqlx::query("SELECT asset_class FROM assets WHERE id=?1")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        let asset_class: String = row.try_get("asset_class")?;
        match asset_class.as_str() {
            "currency" => {
                let mut tx = self.pool.begin().await?;
                // The subtype row must be deleted first, because SQLite checks
                // the (immediate) foreign keys of the subtype table already
                // when the parent asset row is removed.
                sqlx::query("DELETE FROM currencies WHERE id=?1;")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM assets WHERE id=?1;")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                Ok(())
            }
            "stock" => {
                let mut tx = self.pool.begin().await?;
                sqlx::query("DELETE FROM stocks WHERE id=?1;")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("DELETE FROM assets WHERE id=?1;")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                Ok(())
            }
            _ => Err(DataError::InvalidAsset(
                "Could not delete unknown asset".to_string(),
            )),
        }
    }

    async fn get_all_currencies(&self) -> Result<Vec<Currency>, DataError> {
        let mut currencies = Vec::new();
        for row in sqlx::query(
            "SELECT
                id,
                iso_code,
                rounding_digits
            FROM currencies",
        )
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let iso_code: String = row.try_get("iso_code")?;
            let rounding_digits: i32 = row.try_get("rounding_digits")?;
            currencies.push(Currency::new(
                Some(id),
                CurrencyISOCode::new(&iso_code)?,
                Some(rounding_digits),
            ));
        }
        Ok(currencies)
    }

    async fn get_currency_list(&self) -> Result<Vec<AssetSelector>, DataError> {
        let mut currencies = Vec::new();
        for row in sqlx::query("SELECT id, iso_code FROM currencies")
            .fetch_all(&self.pool)
            .await?
        {
            let id: i32 = row.try_get("id")?;
            let iso_code: String = row.try_get("iso_code")?;
            currencies.push(AssetSelector {
                id,
                name: iso_code,
                class: "currency".to_string(),
            });
        }
        Ok(currencies)
    }

    async fn get_or_new_currency(&self, iso_code: CurrencyISOCode) -> Result<Currency, DataError> {
        self.get_or_new_currency_with_digits(iso_code, 2).await
    }

    async fn get_or_new_currency_with_digits(
        &self,
        iso_code: CurrencyISOCode,
        rounding_digits: i32,
    ) -> Result<Currency, DataError> {
        let row = sqlx::query(
            "SELECT
                id,
                rounding_digits
            FROM currencies
            WHERE iso_code=?1",
        )
        .bind(iso_code.to_string())
        .fetch_one(&self.pool)
        .await;

        if let Ok(row) = row {
            let id: i32 = row.try_get("id")?;
            let digits: i32 = row.try_get("rounding_digits")?;
            Ok(Currency::new(Some(id), iso_code, Some(digits)))
        } else {
            let mut currency = Currency::new(None, iso_code, Some(rounding_digits));
            let id = self.insert_asset(&Asset::Currency(currency)).await?;
            currency.set_id(id)?;
            Ok(currency)
        }
    }
}
