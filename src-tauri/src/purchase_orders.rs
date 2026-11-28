use super::dto::{OrderReceipt, ReceiveOrderRequest, SaveOrderRequest};
use crate::database_api::{current_actor, require_matching_actor, SessionState};
use crate::purchase_orders::repository::PurchaseTransaction;
use sqlx::{Pool, Sqlite};
use tauri::State;
use tauri_plugin_sql::{DbInstances, DbPool};

async fn database_pool(instances: &DbInstances) -> Result<Pool<Sqlite>, String> {
    let databases = instances.0.read().await;
    match databases.get("sqlite:pharmacy.db") {
        Some(DbPool::Sqlite(pool)) => Ok(pool.clone()),
        _ => Err("The pharmacy database is not ready".to_string()),
    }
}

pub(crate) async fn authorized_user(
    tx: &mut PurchaseTransaction<'_>,
    user_id: &str,
) -> Result<(), String> {
    crate::purchase_orders::service::authorized_user(tx, user_id)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn cancel_order(
    pool: &Pool<Sqlite>,
    actor: &str,
    po_id: &str,
) -> Result<(), String> {
    crate::purchase_orders::service::cancel_order(pool, actor, po_id)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn save_order(
    pool: &Pool<Sqlite>,
    request: SaveOrderRequest,
) -> Result<OrderReceipt, String> {
    crate::purchase_orders::service::save_order(pool, request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn receive_order(
    pool: &Pool<Sqlite>,
    request: ReceiveOrderRequest,
) -> Result<String, String> {
    crate::purchase_orders::service::receive_order(pool, request)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn receive_order_in_transaction(
    tx: &mut PurchaseTransaction<'_>,
    request: &ReceiveOrderRequest,
    details: Option<&[crate::models::enhanced_purchase_receipt::ReceiveItemDetail]>,
) -> Result<String, String> {
    crate::purchase_orders::service::receive_order_in_transaction(tx, request, details)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "purchase_orders/tests.rs"]
mod tests;
