//! Thin Tauri adapters for inventory adjustments, returns, approvals, and batches.
use crate::database_api::{current_actor, require_matching_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::inventory::dto::{AdjustmentRequest, DecisionRequest, NewBatchRequest, ReturnRequest};
use crate::inventory::service;
use tauri::State;
use tauri_plugin_sql::DbInstances;

#[tauri::command]
pub async fn submit_stock_adjustment(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: AdjustmentRequest,
) -> AppResult<String> {
    require_matching_actor(&session, &request.user_id)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    service::submit_adjustment(&pool, request).await
}

#[tauri::command]
pub async fn submit_sales_return(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: ReturnRequest,
) -> AppResult<String> {
    require_matching_actor(&session, &request.user_id)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    service::submit_return(&pool, request).await
}

#[tauri::command]
pub async fn decide_stock_adjustment(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: DecisionRequest,
) -> AppResult<()> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::decide_adjustment(&pool, &actor, request).await
}

#[tauri::command]
pub async fn decide_sales_return(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: DecisionRequest,
) -> AppResult<()> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::decide_return(&pool, &actor, request).await
}

#[tauri::command]
pub async fn add_product_batch(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: NewBatchRequest,
) -> AppResult<String> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::add_batch(&pool, &actor, request).await
}
