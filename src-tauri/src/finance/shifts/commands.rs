use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::finance::dto::{CloseShiftRequest, OpenShiftRequest, ShiftSummary};
use crate::finance::shifts::service;
use tauri::State;
use tauri_plugin_sql::DbInstances;

#[tauri::command]
pub async fn open_shift(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: OpenShiftRequest,
) -> AppResult<String> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::open(&pool, &actor, request.opening_cash_cents).await
}

#[tauri::command]
pub async fn close_shift(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: CloseShiftRequest,
) -> AppResult<ShiftSummary> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::close(&pool, &actor, request).await
}

#[tauri::command]
pub async fn current_shift(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
) -> AppResult<Option<ShiftSummary>> {
    current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    service::current_shift(&pool).await
}
