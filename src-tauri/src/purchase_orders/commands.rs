//! Thin Tauri adapters for purchase order and receipt workflows.
use crate::database_api::{current_actor, require_matching_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::purchase_orders::dto::{
    OrderReceipt, ProductSearchResult, PurchaseReceiptResponse, ReceiveOrderRequest,
    ReceivePurchaseRequest, SaveOrderRequest,
};
use crate::purchase_orders::repository::PurchaseTransaction;
use crate::purchase_orders::service;
use sqlx::{Pool, Sqlite};
use tauri::State;
use tauri_plugin_sql::{DbInstances, DbPool};

async fn database_pool(instances: &DbInstances) -> AppResult<Pool<Sqlite>> {
    let databases = instances.0.read().await;
    match databases.get("sqlite:pharmacy.db") {
        Some(DbPool::Sqlite(pool)) => Ok(pool.clone()),
        _ => Err(AppError::Internal(
            "The pharmacy database is not ready".into(),
        )),
    }
}

#[tauri::command]
pub async fn cancel_purchase_order(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    po_id: String,
) -> AppResult<()> {
    let pool = database_pool(&instances).await?;
    let actor = current_actor(&session)
        .await
        .map_err(AppError::from_legacy)?;
    service::cancel_order(&pool, &actor, &po_id).await
}

#[tauri::command]
pub async fn save_purchase_order(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: SaveOrderRequest,
) -> AppResult<OrderReceipt> {
    require_matching_actor(&session, &request.user_id)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = database_pool(&instances).await?;
    service::save_order(&pool, request).await
}

#[tauri::command]
pub async fn receive_purchase_order(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: ReceiveOrderRequest,
) -> AppResult<String> {
    require_matching_actor(&session, &request.user_id)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = database_pool(&instances).await?;
    service::receive_order(&pool, request).await
}

#[tauri::command]
pub async fn receive_purchase_with_details(
    request: ReceivePurchaseRequest,
    db: State<'_, DbInstances>,
    session: State<'_, SessionState>,
) -> AppResult<PurchaseReceiptResponse> {
    require_matching_actor(&session, &request.user_id)
        .await
        .map_err(AppError::from_legacy)?;
    let pool = database_pool(&db).await?;
    service::receive_detailed(&pool, request).await
}

#[tauri::command]
pub async fn get_next_purchase_invoice_number(db: State<'_, DbInstances>) -> AppResult<String> {
    let pool = database_pool(&db).await?;
    let next = PurchaseTransaction::next_receipt_sequence_from_pool(&pool).await?;
    Ok(format!("PI-{:06}", next))
}

#[tauri::command]
pub async fn search_products_for_purchase(
    query: String,
    db: State<'_, DbInstances>,
) -> AppResult<Vec<ProductSearchResult>> {
    let pool = database_pool(&db).await?;
    let search_term = format!("%{}%", query);
    PurchaseTransaction::search_products(&pool, &search_term).await
}
