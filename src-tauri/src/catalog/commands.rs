//! Thin Tauri adapters for catalog import and bulk update workflows.
use crate::catalog::dto::{BulkRequest, CatalogResult, ImportRequest, Preview};
use crate::catalog::service;
use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use tauri::State;
use tauri_plugin_sql::DbInstances;

#[tauri::command]
pub async fn preview_catalog_import(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: ImportRequest,
) -> AppResult<Preview> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::preview(&pool, &actor, request).await
}

#[tauri::command]
pub async fn import_catalog(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: ImportRequest,
) -> AppResult<CatalogResult> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::import(&pool, &actor, request).await
}

#[tauri::command]
pub async fn bulk_update_catalog(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: BulkRequest,
) -> AppResult<CatalogResult> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::bulk(&pool, &actor, request).await
}
