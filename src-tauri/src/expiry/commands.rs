use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::expiry::{dto::HoldRequest, service};
use tauri::State;
use tauri_plugin_sql::DbInstances;

#[tauri::command]
pub async fn hold_batch(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: HoldRequest,
) -> AppResult<String> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::hold(&pool, &actor, request).await
}

#[tauri::command]
pub async fn resolve_batch_hold(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    id: String,
    action: String,
    notes: String,
) -> AppResult<()> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::resolve(&pool, &actor, &id, &action, &notes).await
}
