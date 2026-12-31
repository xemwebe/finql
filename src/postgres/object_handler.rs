//! Implementation of postgres object handler
use async_trait::async_trait;
use serde_json::Value;

use super::PostgresDB;
use crate::datatypes::{DataError, ObjectHandler};

/// Handler for globally available Asset data
#[async_trait]
impl ObjectHandler for PostgresDB {
    async fn store_object_json(&self, id: &str, object_json: Value) -> Result<(), DataError> {
        sqlx::query!(
            "INSERT INTO objects (id, object) VALUES ($1, $2)",
            id,
            object_json
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update_object_json(&self, id: &str, object_json: Value) -> Result<(), DataError> {
        sqlx::query!("UPDATE objects SET object=$1 WHERE id=$2", object_json, id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn get_object_json(&self, id: &str) -> Result<Value, DataError> {
        let row = sqlx::query!("SELECT object FROM objects WHERE id=$1", id)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.object)
    }
}
