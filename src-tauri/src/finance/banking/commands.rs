use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::finance::dto::{BankRequest, IncomeRequest, ReconcileRequest};
use serde_json::Value;
use tauri::State;
use tauri_plugin_sql::DbInstances;

#[tauri::command]
pub async fn record_bank_transaction(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: BankRequest,
) -> AppResult<String> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::finance::banking::service::record_bank(&pool, &actor, request)
        .await
        .map_err(AppError::from_legacy)
}

#[tauri::command]
pub async fn record_income_entry(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: IncomeRequest,
) -> AppResult<String> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::finance::banking::service::record_income(&pool, &actor, request)
        .await
        .map_err(AppError::from_legacy)
}

#[tauri::command]
pub async fn void_finance_posting(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    source: String,
    id: String,
    reason: String,
) -> AppResult<()> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::finance::banking::service::void_posting(&pool, &actor, &source, &id, &reason)
        .await
        .map_err(AppError::from_legacy)
}

#[tauri::command]
pub async fn bank_statement(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    account_id: String,
    from_date: String,
    to_date: String,
) -> AppResult<Value> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::finance::banking::service::statement(&pool, &actor, &account_id, &from_date, &to_date)
        .await
}

#[tauri::command]
pub async fn reconcile_bank_statement(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: ReconcileRequest,
) -> AppResult<()> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::finance::banking::service::reconcile(&pool, &actor, request)
        .await
        .map_err(AppError::from_legacy)
}

#[tauri::command]
pub async fn assign_bank_voucher(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    source: String,
    id: String,
    account_id: String,
) -> AppResult<()> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::finance::banking::service::assign(&pool, &actor, &source, &id, &account_id)
        .await
        .map_err(AppError::from_legacy)
}
