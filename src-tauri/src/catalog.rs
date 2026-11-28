use super::dto::{BulkRequest, CatalogResult, ImportRequest, Preview};
use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use sqlx::{Pool, Sqlite};

async fn preview(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: ImportRequest,
) -> Result<Preview, String> {
    crate::catalog::service::preview(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}
async fn import(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: ImportRequest,
) -> Result<CatalogResult, String> {
    crate::catalog::service::import(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}
async fn bulk(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: BulkRequest,
) -> Result<CatalogResult, String> {
    crate::catalog::service::bulk(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[tauri::command]
#[tauri::command]
#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
