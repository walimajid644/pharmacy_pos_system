use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::supplier_ledger::dto::{PaymentReceipt, PaymentRequest};
use tauri::State;
use tauri_plugin_sql::DbInstances;

#[tauri::command]
pub async fn record_supplier_payment(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: PaymentRequest,
) -> AppResult<PaymentReceipt> {
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    crate::supplier_ledger::service::record(&pool, &actor, request).await
}
