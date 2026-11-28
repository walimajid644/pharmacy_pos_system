use crate::database_api::{require_matching_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::sales::{
    dto::{CheckoutReceipt, CheckoutRequest},
    service,
};
use sqlx::{Pool, Sqlite};
use tauri::State;
use tauri_plugin_sql::{DbInstances, DbPool};

const DATABASE_KEY: &str = "sqlite:pharmacy.db";

#[tauri::command]
pub async fn next_invoice_number(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
) -> AppResult<String> {
    let actor = crate::database_api::current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = crate::database_api::pool(&instances)
        .await
        .map_err(AppError::from_legacy)?;
    service::next_invoice_number(&pool, &actor).await
}

#[tauri::command]
pub async fn checkout_sale(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: CheckoutRequest,
) -> AppResult<CheckoutReceipt> {
    require_matching_actor(&session, &request.cashier_id)
        .await
        .map_err(AppError::from_legacy)?;
    let pool: Pool<Sqlite> = {
        let databases = instances.0.read().await;
        match databases.get(DATABASE_KEY) {
            Some(DbPool::Sqlite(pool)) => pool.clone(),
            _ => {
                return Err(AppError::Internal(
                    "The pharmacy database is not ready".into(),
                ))
            }
        }
    };
    service::checkout(&pool, request).await
}
