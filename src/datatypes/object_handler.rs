use async_trait::async_trait;
use serde::{de::DeserializeOwned, Serialize};

use super::DataError;

/// Handler general, serializable objects
/// This is ideal for storing objects for which a relational data model is not the best fit
/// or objects used very rarely, i.e. descriptions of complex assets or global settings which are loaded only once.
/// The ID is a string, which allows for naming object by naming convention, e.g. "EUR_cal" for
/// the standard EUR area calendar definition instead of just some arbitrary number.
///
/// The trait is dyn compatible: the JSON based methods `store_object_json`,
/// `update_object_json` and `get_object_json` can be called on a trait
/// object, while the generic methods `store_object`, `update_object` and
/// `get_object` are only available on concrete types (`where Self: Sized`).
#[async_trait]
pub trait ObjectHandler {
    /// Store a JSON serialized object under the given id
    async fn store_object_json(
        &self,
        id: &str,
        object_json: serde_json::Value,
    ) -> Result<(), DataError>;

    /// Update the JSON serialized object stored under the given id
    async fn update_object_json(
        &self,
        id: &str,
        object_json: serde_json::Value,
    ) -> Result<(), DataError>;

    /// Get the JSON serialization of the object stored under the given id
    async fn get_object_json(&self, id: &str) -> Result<serde_json::Value, DataError>;

    // insert, get, update and delete for assets
    /// Store a serializable object under the given id
    async fn store_object<T: Serialize + Sync>(
        &self,
        name: &str,
        object: &T,
    ) -> Result<(), DataError>
    where
        Self: Sized,
    {
        let object_json = serde_json::to_value(object)?;
        self.store_object_json(name, object_json).await
    }

    /// Update a serializable object stored under the given id
    async fn update_object<T: Serialize + Sync>(
        &self,
        id: &str,
        object: &T,
    ) -> Result<(), DataError>
    where
        Self: Sized,
    {
        let object_json = serde_json::to_value(object)?;
        self.update_object_json(id, object_json).await
    }

    /// Get a deserializable object stored under the given id
    async fn get_object<T: DeserializeOwned>(&self, id: &str) -> Result<T, DataError>
    where
        Self: Sized,
    {
        let object_json = self.get_object_json(id).await?;
        let object = serde_json::from_value(object_json)?;
        Ok(object)
    }
}
