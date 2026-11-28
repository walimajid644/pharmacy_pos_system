//! Business rules and workflows for inventory adjustments, sales returns, approvals, and batches.
use crate::error::{AppError, AppResult};
use crate::inventory::dto::{AdjustmentRequest, DecisionRequest, NewBatchRequest, ReturnRequest};
use crate::inventory::repository::InventoryTransaction;
use sqlx::{Pool, Sqlite};
use std::collections::BTreeMap;
use uuid::Uuid;

async fn active_user(tx: &mut InventoryTransaction<'_>, id: &str) -> AppResult<()> {
    let role = tx
        .user_role(id)
        .await?
        .ok_or("User account is unavailable")?;
    if !matches!(role.as_str(), "admin" | "manager") {
        return Err(AppError::from_legacy(
            "This account cannot submit adjustments or returns".into(),
        ));
    }
    Ok(())
}

fn date(timestamp: &str) -> AppResult<&str> {
    let value = timestamp.get(..10).ok_or("Invalid submission date")?;
    if value.bytes().enumerate().all(|(index, byte)| {
        if index == 4 || index == 7 {
            byte == b'-'
        } else {
            byte.is_ascii_digit()
        }
    }) {
        Ok(value)
    } else {
        Err(AppError::from_legacy("Invalid submission date".into()))
    }
}

fn money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub(crate) async fn submit_adjustment(
    pool: &Pool<Sqlite>,
    request: AdjustmentRequest,
) -> AppResult<String> {
    let adjustment_date = date(&request.timestamp)?;
    if !matches!(request.adjustment_type.as_str(), "increase" | "decrease")
        || !matches!(
            request.reason.as_str(),
            "damaged"
                | "expired"
                | "stolen"
                | "lost"
                | "found"
                | "count_error"
                | "return_to_supplier"
                | "other"
        )
        || request.items.is_empty()
    {
        return Err(AppError::from_legacy("Invalid adjustment details".into()));
    }
    let mut quantities: BTreeMap<String, i64> = BTreeMap::new();
    for line in &request.items {
        if line.quantity <= 0 {
            return Err(AppError::from_legacy(
                "Adjustment quantities must be positive".into(),
            ));
        }
        let entry = quantities.entry(line.batch_id.clone()).or_default();
        *entry = entry
            .checked_add(line.quantity)
            .ok_or("Adjustment quantity is too large")?;
    }
    let mut tx = InventoryTransaction::begin(pool).await?;
    active_user(&mut tx, &request.user_id).await?;
    let mut priced = Vec::new();
    let mut total = 0.0;
    for (batch_id, quantity) in quantities {
        let batch = tx
            .batch_details(&batch_id)
            .await?
            .ok_or("Batch is unavailable")?;
        if request.adjustment_type == "decrease" && quantity > batch.stock {
            return Err(AppError::from_legacy(
                "An adjustment exceeds available batch stock".into(),
            ));
        }
        let cost = batch.cost;
        let line_value = money(quantity as f64 * cost);
        if !line_value.is_finite() || line_value < 0.0 {
            return Err(AppError::from_legacy("Invalid adjustment value".into()));
        }
        total += line_value;
        priced.push((batch_id, batch.product_id, quantity, cost, line_value));
    }
    if !total.is_finite() {
        return Err(AppError::from_legacy("Invalid adjustment total".into()));
    }
    let id = Uuid::new_v4().to_string();
    let number = format!("ADJ-{}", Uuid::new_v4().simple());
    tx.insert_adjustment(
        &id,
        &number,
        adjustment_date,
        &request.adjustment_type,
        &request.reason,
        request.notes.as_deref(),
        money(total),
        &request.user_id,
        &request.timestamp,
    )
    .await?;
    for (batch_id, product_id, quantity, cost, line_value) in priced {
        tx.insert_adjustment_item(
            &Uuid::new_v4().to_string(),
            &id,
            &product_id,
            &batch_id,
            quantity,
            cost,
            line_value,
            &request.timestamp,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

pub(crate) async fn submit_return(
    pool: &Pool<Sqlite>,
    request: ReturnRequest,
) -> AppResult<String> {
    let return_date = date(&request.timestamp)?;
    if !matches!(
        request.reason.as_str(),
        "defective"
            | "wrong_item"
            | "expired"
            | "customer_changed_mind"
            | "duplicate_purchase"
            | "other"
    ) || !matches!(
        request.refund_method.as_str(),
        "cash" | "card" | "credit_note"
    ) || request.items.is_empty()
    {
        return Err(AppError::from_legacy("Invalid return details".into()));
    }
    let mut tx = InventoryTransaction::begin(pool).await?;
    active_user(&mut tx, &request.user_id).await?;
    let invoice = tx
        .invoice_details(&request.invoice_id)
        .await?
        .ok_or("Completed invoice not found")?;
    if invoice.payment_method == "credit" && request.refund_method != "credit_note" {
        return Err(
            "Credit-sale returns must use a credit note to adjust the customer's account".into(),
        );
    }
    if request.refund_method == "credit_note" && invoice.customer_id.is_none() {
        return Err("A credit note requires a registered customer".into());
    }
    let invoice_line_total = tx.invoice_line_total(&request.invoice_id).await?;
    if !invoice_line_total.is_finite() || invoice_line_total <= 0.0 {
        return Err(AppError::from_legacy(
            "Invoice has no returnable value".into(),
        ));
    }
    let prior_subtotal = tx.prior_return_subtotal(&request.invoice_id).await?;
    let mut seen = std::collections::HashSet::new();
    let mut priced = Vec::new();
    let mut subtotal = 0.0;
    for line in &request.items {
        if line.quantity <= 0 || !seen.insert(&line.invoice_item_id) {
            return Err(AppError::from_legacy(
                "Invalid or duplicate return line".into(),
            ));
        }
        let original = tx
            .invoice_line(&line.invoice_item_id, &request.invoice_id)
            .await?
            .ok_or("Invoice line not found")?;
        let sold = original.quantity;
        let returned = tx.returned_quantity(&line.invoice_item_id).await?;
        if sold <= 0 || line.quantity > sold - returned {
            return Err(AppError::from_legacy(
                "Return quantity exceeds the remaining sold amount".into(),
            ));
        }
        let original_total = original.line_total;
        let unit_price = original_total / sold as f64;
        let line_total = original_total * line.quantity as f64 / sold as f64;
        if !unit_price.is_finite() || !line_total.is_finite() || line_total < 0.0 {
            return Err(AppError::from_legacy("Invalid invoice line value".into()));
        }
        subtotal += line_total;
        priced.push((
            line,
            original.product_id,
            original.batch_id,
            unit_price,
            line_total,
        ));
    }
    // Round cumulative allocations, then subtract what earlier non-rejected returns
    // reserved. This gives the final unit any rounding remainder from partial returns.
    let allocated = |amount: f64, through: f64| money(through * amount / invoice_line_total);
    let through = prior_subtotal + subtotal;
    let tax_amount = invoice.tax;
    let net_amount = invoice.net;
    let tax = allocated(tax_amount, through) - allocated(tax_amount, prior_subtotal);
    let refund = allocated(net_amount, through) - allocated(net_amount, prior_subtotal);
    if !subtotal.is_finite() || !tax.is_finite() || !refund.is_finite() || refund < 0.0 {
        return Err(AppError::from_legacy("Invalid refund value".into()));
    }
    let id = Uuid::new_v4().to_string();
    let number = format!("RET-{}", Uuid::new_v4().simple());
    tx.insert_return(
        &id,
        &number,
        &request.invoice_id,
        return_date,
        &request.reason,
        request.notes.as_deref(),
        money(subtotal),
        money(tax),
        money(refund),
        &request.refund_method,
        &request.user_id,
        &request.timestamp,
    )
    .await?;
    for (line, product_id, batch_id, unit_price, line_total) in priced {
        tx.insert_return_item(
            &Uuid::new_v4().to_string(),
            &id,
            &line.invoice_item_id,
            &product_id,
            &batch_id,
            line.quantity,
            unit_price,
            line_total,
            line.restock,
            &request.timestamp,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

async fn require_approver(tx: &mut InventoryTransaction<'_>, id: &str) -> AppResult<()> {
    let role = tx
        .user_role(id)
        .await?
        .ok_or("Approver account is unavailable")?;
    if !matches!(role.as_str(), "admin" | "manager") {
        return Err(AppError::from_legacy(
            "This account cannot approve adjustments or refunds".into(),
        ));
    }
    Ok(())
}

pub(crate) async fn decide_adjustment(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: DecisionRequest,
) -> AppResult<()> {
    if !matches!(request.action.as_str(), "approved" | "rejected") {
        return Err(AppError::from_legacy("Invalid adjustment decision".into()));
    }
    let mut tx = InventoryTransaction::begin(pool).await?;
    require_approver(&mut tx, actor).await?;
    if !tx
        .update_adjustment_decision(
            &request.record_id,
            &request.action,
            actor,
            &request.timestamp,
        )
        .await?
    {
        return Err(AppError::from_legacy(
            "Adjustment is no longer pending".into(),
        ));
    }
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn decide_return(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: DecisionRequest,
) -> AppResult<()> {
    let prior = match request.action.as_str() {
        "approved" | "rejected" => "pending",
        "refunded" => "approved",
        _ => return Err(AppError::from_legacy("Invalid return decision".into())),
    };
    let mut tx = InventoryTransaction::begin(pool).await?;
    require_approver(&mut tx, actor).await?;
    let refund_shift_id: Option<String> = if request.action == "refunded" {
        let method = tx
            .approved_return_method(&request.record_id)
            .await?
            .ok_or("Return is not approved")?;
        if method == "cash" {
            Some(
                tx.open_shift()
                    .await?
                    .ok_or("Open a cash drawer shift before paying a cash refund")?,
            )
        } else {
            None
        }
    } else {
        None
    };
    let refund_reference = format!("RF-{}", Uuid::new_v4().simple());
    if !tx
        .update_return_status(
            &request.record_id,
            &request.action,
            actor,
            &request.timestamp,
            &refund_reference,
            refund_shift_id.as_deref(),
            prior,
        )
        .await?
    {
        return Err(AppError::from_legacy("Return status has changed".into()));
    }
    if request.action == "refunded" {
        let r = tx.return_credit_details(&request.record_id).await?;
        if r.method == "credit_note" {
            let customer = r
                .customer_id
                .ok_or("Credit note requires a registered customer")?;
            let cents = (r.amount * 100.0).round() as i64;
            tx.decrement_customer_balance(&customer, cents, &request.timestamp)
                .await?;
            crate::credit::append(
                tx.raw_mut(),
                &customer,
                "credit_return",
                &request.record_id,
                -cents,
                actor,
                "Sales return credit note",
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn add_batch(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: NewBatchRequest,
) -> AppResult<String> {
    if request.batch_number.trim().is_empty()
        || request.quantity <= 0
        || !request.cost.is_finite()
        || request.cost < 0.0
        || request.expiry_date.len() != 10
        || request.received_date.len() != 10
    {
        return Err(AppError::from_legacy("Invalid batch details".into()));
    }
    let mut tx = InventoryTransaction::begin(pool).await?;
    require_approver(&mut tx, actor).await?;
    if !tx.active_product_exists(&request.product_id).await? {
        return Err(AppError::from_legacy("Product is unavailable".into()));
    }
    let id = Uuid::new_v4().to_string();
    tx.insert_batch(
        &id,
        &request.product_id,
        request.batch_number.trim(),
        &request.expiry_date,
        request.quantity,
        request.cost,
        &request.received_date,
        &request.timestamp,
    )
    .await?;
    tx.insert_purchase_movement(
        &Uuid::new_v4().to_string(),
        &request.product_id,
        &id,
        request.quantity,
        actor,
        &request.timestamp,
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}
