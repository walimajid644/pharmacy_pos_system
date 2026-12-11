use crate::database_api::{current_actor, SessionState};
#[path = "commercial/dto.rs"]
pub mod dto;
#[path = "commercial/repository.rs"]
mod repository;
#[path = "commercial/service.rs"]
mod service;
pub(crate) use dto::{DocumentLine, DocumentRequest, EntryRequest};
use sqlx::{Pool, Row, Sqlite};
use tauri::State;
use tauri_plugin_sql::DbInstances;
use uuid::Uuid;

fn number(prefix: &str) -> String { service::number(prefix) }
fn date(value: &str) -> Result<(), String> {
    service::validate_date(value)
}
async fn role(pool: &Pool<Sqlite>, actor: &str, finance: bool) -> Result<(), String> {
    service::authorize(pool, actor, finance).await
}

pub(crate) async fn record_entry(
    pool: &Pool<Sqlite>,
    actor: &str,
    r: EntryRequest,
) -> Result<String, String> {
    role(pool, actor, true).await?;
    date(&r.entry_date)?;
    Uuid::parse_str(&r.request_id).map_err(|_| "Invalid payment request identifier")?;
    if !matches!(r.kind.as_str(), "receipt" | "expense")
        || !matches!(r.method.as_str(), "cash" | "bank" | "mobile")
        || r.amount_cents <= 0
        || r.amount_cents > 10_000_000_000
        || r.description.trim().is_empty()
        || r.description.len() > 500
        || r.category.trim().is_empty()
        || r.category.len() > 80
        || r.reference.len() > 100
    {
        return Err("Enter a description, category, valid amount and payment method".into());
    }
    if r.entry_date > chrono::Local::now().format("%Y-%m-%d").to_string() {
        return Err("Payments and expenses cannot be future dated".into());
    }
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    if let Some(prior) = repository::prior_entry(&mut tx, &r.request_id).await? {
        if prior.get::<String, _>("recorded_by") == actor
            && prior.get::<String, _>("kind") == r.kind
            && prior.get::<Option<String>, _>("customer_id") == r.customer_id
            && prior.get::<i64, _>("amount_cents") == r.amount_cents
            && prior.get::<Option<String>, _>("bank_account_id") == r.bank_account_id
            && prior.get::<String, _>("method") == r.method
            && prior.get::<String, _>("category") == r.category.trim()
            && prior.get::<String, _>("description") == r.description.trim()
            && prior.get::<String, _>("reference") == r.reference.trim()
            && prior.get::<String, _>("entry_date") == r.entry_date
            && prior.get::<String, _>("status") == "posted"
        {
            return Ok(prior.get("number"));
        }
        return Err("Payment request was already used; refresh before trying again".into());
    }
    if r.kind == "expense" {
        let valid = repository::active_expense_head(&mut tx, &r.category).await?;
        if valid != 1 {
            return Err("Choose an active expense head".into());
        }
    }
    if let Some(bank) = &r.bank_account_id {
        if r.method != "bank" {
            return Err("Only bank payments can be assigned to a bank account".into());
        }
        crate::finance::banking::service::require_bank(&mut tx, bank, &r.entry_date).await?;
    }
    let shift: Option<String> = if r.method == "cash" {
        Some(repository::open_shift(&mut tx).await?.ok_or("Open a cash drawer before recording cash movements")?)
    } else {
        None
    };
    if r.kind == "receipt" {
        let customer = r.customer_id.as_deref().ok_or("Select a customer")?;
        let changed = repository::collect_customer_balance(&mut tx, customer, r.amount_cents).await?;
        if changed != 1 {
            return Err(
                "Receipt exceeds the customer's outstanding balance or the customer is unavailable"
                    .into(),
            );
        }
    } else if r.customer_id.is_some() {
        return Err("Expenses cannot be linked to a customer".into());
    }
    let n = number(if r.kind == "receipt" { "CR" } else { "EX" });
    repository::insert_entry(&mut tx, &r, &n, shift.as_deref(), actor).await?;
    if r.kind == "receipt" {
        crate::credit::append(
            &mut tx,
            r.customer_id.as_deref().ok_or("Select customer")?,
            "payment",
            &r.request_id,
            -r.amount_cents,
            actor,
            &n,
        )
        .await?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(n)
}

#[tauri::command]
pub async fn record_account_entry(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: EntryRequest,
) -> Result<String, String> {
    record_entry(
        &crate::database_api::pool(&instances).await?,
        &current_actor(&session).await?,
        request,
    )
    .await
}

pub(crate) async fn void_entry(
    pool: &Pool<Sqlite>,
    actor: &str,
    id: &str,
    reason: &str,
) -> Result<(), String> {
    role(pool, actor, true).await?;
    if reason.trim().is_empty() || reason.len() > 500 {
        return Err("Enter a reason for voiding this entry".into());
    }
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    let r = repository::posted_entry(&mut tx, id).await?
        .ok_or("Entry is already void or unavailable")?;
    if let Some(bank) = r.get::<Option<String>, _>("bank_account_id") {
        crate::finance::banking::service::period_open(&mut tx, &bank, &r.get::<String, _>("entry_date")).await?;
    }
    if let Some(shift) = r.get::<Option<String>, _>("shift_id") {
        let open = repository::shift_is_open(&mut tx, &shift).await?;
        if open != 1 {
            return Err("Cannot void this cash voucher because its drawer is closed. Keep the voucher and ask a manager or accountant to reconcile a correction in the current period.".into());
        }
    }
    if r.get::<String, _>("kind") == "receipt" {
        repository::refund_customer_balance(&mut tx, r.get::<i64,_>("amount_cents"), &r.get::<String,_>("customer_id")).await?;
    }
    if r.get::<String, _>("kind") == "receipt" {
        crate::credit::append(
            &mut tx,
            &r.get::<String, _>("customer_id"),
            "void_payment",
            id,
            r.get::<i64, _>("amount_cents"),
            actor,
            reason,
        )
        .await?;
    }
    repository::mark_entry_void(&mut tx, id, reason, actor).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
pub async fn void_account_entry(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    id: String,
    reason: String,
) -> Result<(), String> {
    void_entry(
        &crate::database_api::pool(&instances).await?,
        &current_actor(&session).await?,
        &id,
        &reason,
    )
    .await
}

async fn save_document(
    pool: &Pool<Sqlite>,
    actor: &str,
    r: DocumentRequest,
) -> Result<String, String> {
    role(pool, actor, false).await?;
    date(&r.document_date)?;
    if let Some(d) = &r.due_date {
        date(d)?;
        if d < &r.document_date {
            return Err("Due / validity date cannot precede the document date".into());
        }
    }
    if !matches!(r.kind.as_str(), "estimate" | "preorder")
        || r.customer_name.trim().is_empty()
        || r.customer_name.len() > 150
        || r.notes.len() > 1000
        || r.items.is_empty()
        || r.items.len() > 100
    {
        return Err("Select items and enter a customer name (maximum 100 lines)".into());
    }
    if r.kind == "preorder" && r.customer_id.is_none() {
        return Err("Select a registered customer for a pre-order".into());
    }
    let mut total = 0i64;
    let mut ids = std::collections::HashSet::new();
    for l in &r.items {
        if l.quantity < 1
            || l.quantity > 1_000_000
            || l.unit_price_cents < 0
            || l.unit_price_cents > 100_000_000
            || !ids.insert(l.product_id.clone())
        {
            return Err("Check quantities, prices and duplicate products".into());
        }
        total = total
            .checked_add(
                l.quantity
                    .checked_mul(l.unit_price_cents)
                    .ok_or("Amount is too large")?,
            )
            .ok_or("Amount is too large")?;
    }
    if total > 10_000_000_000 {
        return Err("Document total is too large".into());
    }
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    if let Some(id) = &r.customer_id {
        let n = repository::active_customer(&mut tx, id).await?;
        if n != 1 {
            return Err("Customer is unavailable".into());
        }
    }
    for l in &r.items {
        let p = repository::active_product(&mut tx, &l.product_id).await?.ok_or("A selected product is unavailable")?;
        let pack = p.get::<i64, _>("pack_size");
        if pack < 1 || (p.get::<i64, _>("sell_by_loose_unit") == 0 && l.quantity % pack != 0) {
            return Err(
                "For products not sold loose, enter a whole multiple of the pack size".into(),
            );
        }
    }
    let id = r.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
    let now = chrono::Utc::now().to_rfc3339();
    if r.id.is_some() {
        let changed = repository::update_document(&mut tx, &id, &r, total, &now).await?;
        if changed != 1 {
            return Err("Document is no longer open for editing".into());
        }
        repository::delete_document_lines(&mut tx, &id).await?;
    } else {
        repository::insert_document(&mut tx, &id, &number(if r.kind == "estimate" {"EST"} else {"PRE"}), &r, total, actor, &now).await?;
    }
    for l in &r.items {
        repository::insert_document_line(&mut tx, &Uuid::new_v4().to_string(), &id, l).await?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}
#[tauri::command]
pub async fn save_commercial_document(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    request: DocumentRequest,
) -> Result<String, String> {
    save_document(
        &crate::database_api::pool(&instances).await?,
        &current_actor(&session).await?,
        request,
    )
    .await
}
#[tauri::command]
pub async fn cancel_commercial_document(
    instances: State<'_, DbInstances>,
    session: State<'_, SessionState>,
    id: String,
) -> Result<(), String> {
    let pool = crate::database_api::pool(&instances).await?;
    let actor = current_actor(&session).await?;
    role(&pool, &actor, false).await?;
    let changed = repository::cancel_document(&pool, &id, &actor).await?;
    if changed != 1 {
        return Err("Document is no longer open".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests;
