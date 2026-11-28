use crate::error::{AppError, AppResult};
use crate::expiry::dto::HoldRequest;
use crate::expiry::repository::ExpiryTransaction;
use sqlx::{Pool, Sqlite};
use uuid::Uuid;

pub(crate) async fn hold(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: HoldRequest,
) -> AppResult<String> {
    crate::credit::require_role(pool, actor, &["admin", "manager"])
        .await
        .map_err(AppError::from_legacy)?;
    Uuid::parse_str(&request.request_id)
        .map_err(|_| AppError::Validation("Invalid request identifier".into()))?;
    if request.quantity <= 0 || request.reason.trim().is_empty() || request.reason.len() > 500 {
        return Err(AppError::Validation(
            "Enter a positive whole-unit quantity and quarantine reason".into(),
        ));
    }
    let mut tx = ExpiryTransaction::begin(pool).await?;
    if let Some((batch_id, quantity, reason)) = tx.prior_hold(&request.request_id).await? {
        if batch_id == request.batch_id
            && quantity == request.quantity
            && reason == request.reason.trim()
        {
            return Ok(request.request_id);
        }
        return Err(AppError::Conflict(
            "Request was already used; refresh the batch list".into(),
        ));
    }
    let (total, open) = tx
        .batch_stock(&request.batch_id)
        .await?
        .ok_or("Batch not found")?;
    let held_open = (request.quantity - (total - open)).max(0);
    let stock_timestamp = chrono::Utc::now().to_rfc3339();
    if !tx
        .subtract_stock(
            &request.batch_id,
            request.quantity,
            held_open,
            &stock_timestamp,
        )
        .await?
    {
        return Err(AppError::Conflict(
            "Quarantine quantity exceeds current available stock. Refresh the batch list.".into(),
        ));
    }
    let created_at = chrono::Utc::now().to_rfc3339();
    tx.insert_hold(
        &request.request_id,
        &request.batch_id,
        request.quantity,
        held_open,
        request.reason.trim(),
        actor,
        &created_at,
    )
    .await?;
    tx.movement(
        &request.batch_id,
        -request.quantity,
        &request.request_id,
        actor,
        "Quarantine: units excluded from sale",
    )
    .await?;
    tx.commit().await?;
    Ok(request.request_id)
}

pub(crate) async fn resolve(
    pool: &Pool<Sqlite>,
    actor: &str,
    id: &str,
    action: &str,
    notes: &str,
) -> AppResult<()> {
    crate::credit::require_role(pool, actor, &["admin", "manager"])
        .await
        .map_err(AppError::from_legacy)?;
    if !matches!(action, "released" | "written_off" | "returned")
        || notes.trim().is_empty()
        || notes.len() > 500
    {
        return Err(AppError::Validation(
            "Choose a resolution and enter its reason or supplier-return reference".into(),
        ));
    }
    let mut tx = ExpiryTransaction::begin(pool).await?;
    let row = tx
        .held_snapshot(id)
        .await?
        .ok_or("This quarantine has already been resolved")?;
    if action == "released" {
        if row.expired || !row.active || row.deleted {
            return Err(AppError::Conflict("Expired or inactive products cannot be released for sale. Write off or return these held units instead.".into()));
        }
        let timestamp = chrono::Utc::now().to_rfc3339();
        tx.restore_stock(&row.batch_id, row.quantity, row.open_units, &timestamp)
            .await?;
        tx.movement(
            &row.batch_id,
            row.quantity,
            id,
            actor,
            "Released from quarantine",
        )
        .await?;
    }
    let resolved_at = chrono::Utc::now().to_rfc3339();
    if !tx
        .resolve_hold(id, action, actor, &resolved_at, notes.trim())
        .await?
    {
        return Err(AppError::Conflict("Quarantine already resolved".into()));
    }
    tx.commit().await?;
    Ok(())
}
