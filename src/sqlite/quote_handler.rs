//! Implementation for quote handler with Sqlite3 database as backend
use async_trait::async_trait;
use sqlx::Row;
use std::str::FromStr;
use std::sync::Arc;
use time::OffsetDateTime;

use crate::datatypes::{
    Asset, AssetHandler, Currency, CurrencyISOCode, DataError, Quote, QuoteHandler, Ticker,
};

use super::{datetime_from_sql, datetime_to_sql, SqliteDB};

/// SQLite implementation of quote handler
#[async_trait]
impl QuoteHandler for SqliteDB {
    fn into_arc_dispatch(self: Arc<Self>) -> Arc<dyn AssetHandler + Send + Sync> {
        self
    }

    // insert, get, update and delete for market data sources
    async fn insert_ticker(&self, ticker: &Ticker) -> Result<i32, DataError> {
        let cid = ticker.currency.id;
        let row = sqlx::query(
            "INSERT INTO ticker (name, asset_id, source, priority, currency_id, factor, tz, cal)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) RETURNING id",
        )
        .bind(&ticker.name)
        .bind(ticker.asset)
        .bind(&ticker.source)
        .bind(ticker.priority)
        .bind(cid)
        .bind(ticker.factor)
        .bind(&ticker.tz)
        .bind(&ticker.cal)
        .fetch_one(&self.pool)
        .await?;
        let id: i32 = row.try_get("id")?;
        Ok(id)
    }

    async fn get_ticker_id(&self, ticker: &str) -> Option<i32> {
        let row = sqlx::query("SELECT id FROM ticker WHERE name=?1")
            .bind(ticker)
            .fetch_one(&self.pool)
            .await;
        match row {
            Ok(row) => row.try_get::<i32, _>("id").ok(),
            _ => None,
        }
    }

    async fn insert_if_new_ticker(&self, ticker: &Ticker) -> Result<i32, DataError> {
        match self.get_ticker_id(&ticker.name).await {
            Some(id) => Ok(id),
            None => self.insert_ticker(ticker).await,
        }
    }

    async fn get_ticker_by_id(&self, id: i32) -> Result<Ticker, DataError> {
        let row = sqlx::query(
            "SELECT
                    t.name,
                    t.asset_id,
                    t.source,
                    t.priority,
                    t.factor,
                    t.tz,
                    t.cal,
                    c.id AS currency_id,
                    c.iso_code AS currency_iso_code,
                    c.rounding_digits AS currency_rounding_digits
                 FROM ticker t
                 JOIN currencies c ON c.id = t.currency_id
                 WHERE t.id = ?1",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        let name: String = row.try_get("name")?;
        let asset: i32 = row.try_get("asset_id")?;
        let source: String = row.try_get("source")?;
        let priority: i32 = row.try_get("priority")?;
        let factor: f64 = row.try_get("factor")?;
        let tz: Option<String> = row.try_get("tz")?;
        let cal: Option<String> = row.try_get("cal")?;
        let currency_id: i32 = row.try_get("currency_id")?;
        let currency_iso_code: String = row.try_get("currency_iso_code")?;
        let currency_rounding_digits: i32 = row.try_get("currency_rounding_digits")?;
        let currency = Currency::new(
            Some(currency_id),
            CurrencyISOCode::from_str(&currency_iso_code)?,
            Some(currency_rounding_digits),
        );

        Ok(Ticker {
            id: Some(id),
            name,
            asset,
            source,
            priority,
            currency,
            factor,
            tz,
            cal,
        })
    }

    async fn get_all_ticker(&self) -> Result<Vec<Ticker>, DataError> {
        let mut all_ticker = Vec::new();
        for row in sqlx::query(
            r#"SELECT
                   t.id,
                   t.name,
                   t.asset_id,
                   t.priority,
                   t.source,
                   t.factor,
                   t.tz,
                   t.cal,
                   c.id AS currency_id,
                   c.iso_code AS currency_iso_code,
                   c.rounding_digits AS currency_rounding_digits
                 FROM ticker t
                 JOIN currencies c ON c.id = t.currency_id"#,
        )
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let asset: i32 = row.try_get("asset_id")?;
            let priority: i32 = row.try_get("priority")?;
            let source: String = row.try_get("source")?;
            let factor: f64 = row.try_get("factor")?;
            let tz: Option<String> = row.try_get("tz")?;
            let cal: Option<String> = row.try_get("cal")?;
            let currency_id: i32 = row.try_get("currency_id")?;
            let currency_iso_code: String = row.try_get("currency_iso_code")?;
            let currency_rounding_digits: i32 = row.try_get("currency_rounding_digits")?;
            let currency = Currency::new(
                Some(currency_id),
                CurrencyISOCode::from_str(&currency_iso_code)?,
                Some(currency_rounding_digits),
            );
            all_ticker.push(Ticker {
                id: Some(id),
                name,
                asset,
                source,
                priority,
                currency,
                factor,
                tz,
                cal,
            });
        }
        Ok(all_ticker)
    }

    async fn get_all_ticker_for_source(&self, source: &str) -> Result<Vec<Ticker>, DataError> {
        let mut all_ticker = Vec::new();
        for row in sqlx::query(
            "SELECT
                   t.id,
                   t.name,
                   t.asset_id,
                   t.priority,
                   t.source,
                   t.factor,
                   t.tz,
                   t.cal,
                   c.id AS currency_id,
                   c.iso_code AS currency_iso_code,
                   c.rounding_digits AS currency_rounding_digits
                 FROM ticker t
                 JOIN currencies c ON c.id = t.currency_id
                 WHERE t.source = ?1",
        )
        .bind(source)
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let asset: i32 = row.try_get("asset_id")?;
            let priority: i32 = row.try_get("priority")?;
            let factor: f64 = row.try_get("factor")?;
            let tz: Option<String> = row.try_get("tz")?;
            let cal: Option<String> = row.try_get("cal")?;
            let currency_id: i32 = row.try_get("currency_id")?;
            let currency_iso_code: String = row.try_get("currency_iso_code")?;
            let currency_rounding_digits: i32 = row.try_get("currency_rounding_digits")?;
            let currency = Currency::new(
                Some(currency_id),
                CurrencyISOCode::from_str(&currency_iso_code)?,
                Some(currency_rounding_digits),
            );
            all_ticker.push(Ticker {
                id: Some(id),
                name,
                asset,
                source: source.to_string(),
                priority,
                currency,
                factor,
                tz,
                cal,
            });
        }
        Ok(all_ticker)
    }

    async fn get_all_ticker_for_asset(&self, asset_id: i32) -> Result<Vec<Ticker>, DataError> {
        let mut all_ticker = Vec::new();
        for row in sqlx::query(
            "SELECT
                   t.id,
                   t.name,
                   t.asset_id,
                   t.priority,
                   t.source,
                   t.factor,
                   t.tz,
                   t.cal,
                   c.id AS currency_id,
                   c.iso_code AS currency_iso_code,
                   c.rounding_digits AS currency_rounding_digits
                 FROM ticker t
                 JOIN currencies c ON c.id = t.currency_id
                 WHERE t.asset_id = ?1",
        )
        .bind(asset_id)
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let priority: i32 = row.try_get("priority")?;
            let source: String = row.try_get("source")?;
            let factor: f64 = row.try_get("factor")?;
            let tz: Option<String> = row.try_get("tz")?;
            let cal: Option<String> = row.try_get("cal")?;
            let currency_id: i32 = row.try_get("currency_id")?;
            let currency_iso_code: String = row.try_get("currency_iso_code")?;
            let currency_rounding_digits: i32 = row.try_get("currency_rounding_digits")?;
            let currency = Currency::new(
                Some(currency_id),
                CurrencyISOCode::from_str(&currency_iso_code)?,
                Some(currency_rounding_digits),
            );
            all_ticker.push(Ticker {
                id: Some(id),
                name,
                asset: asset_id,
                source,
                priority,
                currency,
                factor,
                tz,
                cal,
            });
        }
        Ok(all_ticker)
    }

    async fn update_ticker(&self, ticker: &Ticker) -> Result<(), DataError> {
        if ticker.id.is_none() {
            return Err(DataError::NotFound(
                "not yet stored to database".to_string(),
            ));
        }
        let id = ticker.id.unwrap();
        let cid = ticker.currency.id.expect("currency asset_id required");
        sqlx::query(
            "UPDATE ticker SET name = ?2, asset_id = ?3, source = ?4, priority = ?5, currency_id = ?6, factor = ?7, tz = ?8, cal = ?9
                WHERE id = ?1",
        )
        .bind(id)
        .bind(&ticker.name)
        .bind(ticker.asset)
        .bind(&ticker.source)
        .bind(ticker.priority)
        .bind(cid)
        .bind(ticker.factor)
        .bind(&ticker.tz)
        .bind(&ticker.cal)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_ticker(&self, id: i32) -> Result<(), DataError> {
        sqlx::query("DELETE FROM ticker WHERE id=?1;")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // insert, get, update and delete for market data sources
    async fn insert_quote(&self, quote: &Quote) -> Result<i32, DataError> {
        let row = sqlx::query(
            "INSERT INTO quotes (ticker_id, price, time, volume)
                VALUES (?1, ?2, ?3, ?4) RETURNING id",
        )
        .bind(quote.ticker)
        .bind(quote.price)
        .bind(datetime_to_sql(quote.time))
        .bind(&quote.volume)
        .fetch_one(&self.pool)
        .await?;
        let id: i32 = row.try_get("id")?;
        Ok(id)
    }

    async fn get_last_fx_quote_before(
        &self,
        curr: &CurrencyISOCode,
        time: OffsetDateTime,
    ) -> Result<(Quote, Currency), DataError> {
        let row = sqlx::query(
            "SELECT
                   q.id,
                   q.ticker_id,
                   q.price,
                   q.time,
                   q.volume,
                   qc.id AS currency_id,
                   qc.iso_code,
                   qc.rounding_digits,
                   t.priority
                FROM quotes q
                JOIN ticker t ON t.id = q.ticker_id
                JOIN currencies c ON c.id = t.asset_id
                JOIN currencies qc ON qc.id = t.currency_id
                WHERE
                    c.iso_code = ?1
                    AND q.time <= ?2
                ORDER BY q.time DESC, t.priority ASC
                LIMIT 1",
        )
        .bind(curr.to_string())
        .bind(datetime_to_sql(time))
        .fetch_one(&self.pool)
        .await?;
        let id: i32 = row.try_get("id")?;
        let ticker: i32 = row.try_get("ticker_id")?;
        let price: f64 = row.try_get("price")?;
        let time: String = row.try_get("time")?;
        let volume: Option<f64> = row.try_get("volume")?;
        let currency_id: i32 = row.try_get("currency_id")?;
        let iso_code: String = row.try_get("iso_code")?;
        let rounding_digits: i32 = row.try_get("rounding_digits")?;
        let c = Currency::new(
            Some(currency_id),
            CurrencyISOCode::new(&iso_code)?,
            Some(rounding_digits),
        );
        Ok((
            Quote {
                id: Some(id),
                ticker,
                price,
                time: datetime_from_sql(&time)?,
                volume,
            },
            c,
        ))
    }

    async fn get_last_quote_before_by_id(
        &self,
        asset_id: i32,
        time: OffsetDateTime,
    ) -> Result<(Quote, Currency), DataError> {
        let row = sqlx::query(
            "SELECT q.id, q.ticker_id, q.price, q.time, q.volume, t.currency_id, t.priority
                FROM quotes q
                JOIN ticker t ON t.id = q.ticker_id
                WHERE t.asset_id = ?1 AND q.time <= ?2
                ORDER BY q.time DESC, t.priority ASC
                LIMIT 1",
        )
        .bind(asset_id)
        .bind(datetime_to_sql(time))
        .fetch_one(&self.pool)
        .await?;

        let id: i32 = row.try_get("id")?;
        let ticker: i32 = row.try_get("ticker_id")?;
        let price: f64 = row.try_get("price")?;
        let time: String = row.try_get("time")?;
        let volume: Option<f64> = row.try_get("volume")?;
        let currency_id: i32 = row.try_get("currency_id")?;

        if let Ok(Asset::Currency(ca)) = self.get_asset_by_id(currency_id).await {
            Ok((
                Quote {
                    id: Some(id),
                    ticker,
                    price,
                    time: datetime_from_sql(&time)?,
                    volume,
                },
                ca,
            ))
        } else {
            Err(DataError::InvalidAsset(format!(
                "Couldn't find currency with id={}",
                currency_id
            )))
        }
    }

    async fn get_quotes_in_range_by_id(
        &self,
        asset_id: i32,
        start: OffsetDateTime,
        end: OffsetDateTime,
    ) -> Result<Vec<(Quote, i32)>, DataError> {
        let mut quotes = Vec::new();
        for row in sqlx::query(
            "SELECT q.id, q.ticker_id, q.price, q.time, q.volume, t.currency_id, t.priority
                FROM quotes q
                JOIN ticker t ON t.id = q.ticker_id
                WHERE t.asset_id = ?1 AND q.time >= ?2 AND q.time <= ?3
                ORDER BY q.time DESC, t.priority ASC",
        )
        .bind(asset_id)
        .bind(datetime_to_sql(start))
        .bind(datetime_to_sql(end))
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let ticker: i32 = row.try_get("ticker_id")?;
            let price: f64 = row.try_get("price")?;
            let time: String = row.try_get("time")?;
            let volume: Option<f64> = row.try_get("volume")?;
            let currency_id: i32 = row.try_get("currency_id")?;
            quotes.push((
                Quote {
                    id: Some(id),
                    ticker,
                    price,
                    time: datetime_from_sql(&time)?,
                    volume,
                },
                currency_id,
            ));
        }
        Ok(quotes)
    }

    async fn get_all_quotes_for_ticker(&self, ticker_id: i32) -> Result<Vec<Quote>, DataError> {
        let mut quotes = Vec::new();
        for row in sqlx::query(
            "SELECT id, price, time, volume FROM quotes
                WHERE ticker_id=?1 ORDER BY time ASC;",
        )
        .bind(ticker_id)
        .fetch_all(&self.pool)
        .await?
        {
            let id: i32 = row.try_get("id")?;
            let price: f64 = row.try_get("price")?;
            let time: String = row.try_get("time")?;
            let volume: Option<f64> = row.try_get("volume")?;
            quotes.push(Quote {
                id: Some(id),
                ticker: ticker_id,
                price,
                time: datetime_from_sql(&time)?,
                volume,
            });
        }
        Ok(quotes)
    }

    async fn get_latest_quote_date_for_ticker(
        &self,
        ticker_id: i32,
    ) -> Result<Option<OffsetDateTime>, DataError> {
        let row =
            sqlx::query("SELECT time FROM quotes WHERE ticker_id=?1 ORDER BY time DESC LIMIT 1")
                .bind(ticker_id)
                .fetch_optional(&self.pool)
                .await?;

        match row {
            Some(row) => {
                let time: String = row.try_get("time")?;
                Ok(Some(datetime_from_sql(&time)?))
            }
            None => Ok(None),
        }
    }

    async fn update_quote(&self, quote: &Quote) -> Result<(), DataError> {
        if quote.id.is_none() {
            return Err(DataError::NotFound(
                "not yet stored to database".to_string(),
            ));
        }
        let id = quote.id.unwrap();
        sqlx::query(
            "UPDATE quotes SET ticker_id=?2, price=?3, time=?4, volume=?5
                WHERE id=?1",
        )
        .bind(id)
        .bind(quote.ticker)
        .bind(quote.price)
        .bind(datetime_to_sql(quote.time))
        .bind(&quote.volume)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_quote(&self, id: i32) -> Result<(), DataError> {
        sqlx::query("DELETE FROM quotes WHERE id=?1;")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete_quotes_for_ticker_id_in_range(
        &self,
        ticker_id: i32,
        start: OffsetDateTime,
        end: OffsetDateTime,
    ) -> Result<(), DataError> {
        sqlx::query("DELETE FROM quotes WHERE ticker_id=?1 AND time > ?2 AND time <= ?3;")
            .bind(ticker_id)
            .bind(datetime_to_sql(start))
            .bind(datetime_to_sql(end))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn remove_duplicates(&self) -> Result<(), DataError> {
        // Unlike the PostgreSQL variant, this statement does not use an alias
        // for the table in the outer DELETE, since SQLite does not support a
        // bare alias there.
        sqlx::query(
            "
            delete from quotes
            where id in
            (select q2.id
            from
                quotes q1,
                quotes q2
            where
                q1.id < q2.id
            and q1.ticker_id = q2.ticker_id
            and q1.time = q2.time
            and q1.price = q2.price)
            ",
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
