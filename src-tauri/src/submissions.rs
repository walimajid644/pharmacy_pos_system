use crate::inventory::dto::{AdjustmentRequest, ReturnRequest};
use sqlx::{Pool, Sqlite};

#[tauri::command]
pub(crate) async fn submit_adjustment(
    pool: &Pool<Sqlite>,
    request: AdjustmentRequest,
) -> Result<String, String> {
    crate::inventory::service::submit_adjustment(pool, request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn submit_return(
    pool: &Pool<Sqlite>,
    request: ReturnRequest,
) -> Result<String, String> {
    crate::inventory::service::submit_return(pool, request)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
