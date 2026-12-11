use crate::error::{AppError, AppResult};
use crate::supplier_ledger::dto::{PaymentReceipt, PaymentRequest};
use crate::supplier_ledger::repository;
use sqlx::{Pool, Sqlite};
use uuid::Uuid;
pub(crate) async fn record(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: PaymentRequest,
) -> AppResult<PaymentReceipt> {
    if request.amount_cents <= 0 || request.amount_cents > 10_000_000_000 {
        return Err("Enter a valid payment amount".into());
    }
    if !matches!(request.method.as_str(), "cash" | "bank" | "mobile") {
        return Err("Select a valid payment method".into());
    }
    if request.reference.as_deref().unwrap_or("").len() > 100
        || request.notes.as_deref().unwrap_or("").len() > 500
    {
        return Err("Reference or notes are too long".into());
    }
    if request.bank_account_id.is_some() && request.method != "bank" {
        return Err("Only bank payments can be assigned to a bank account".into());
    }
    if let Some(id) = &request.request_id {
        Uuid::parse_str(id).map_err(|_| "Invalid payment request identifier")?;
    }
    let mut tx = repository::begin(pool).await?;
    let role = repository::user_role(&mut tx, actor).await?;
    if !matches!(role.as_deref(), Some("admin" | "manager" | "accountant")) {
        return Err("Only managers and accountants can record supplier payments".into());
    }
    if let Some(opening) = repository::opening_balance(&mut tx, &request.po_id).await? {
        let id = request
            .request_id
            .clone()
            .ok_or("Refresh before paying an opening balance")?;
        Uuid::parse_str(&id).map_err(|_| "Invalid payment request identifier")?;
        if let Some(prior) = repository::opening_payment(&mut tx, &id).await? {
            if prior.opening_id == request.po_id
                && prior.amount_cents == request.amount_cents
                && prior.method == request.method
                && prior.reference == request.reference
                && prior.notes == request.notes
                && prior.recorded_by == actor
                && prior.bank_account_id == request.bank_account_id
            {
                return Ok(PaymentReceipt {
                    id,
                    voucher_number: prior.voucher_number,
                    amount_cents: request.amount_cents,
                    balance_cents: opening.amount_cents - opening.paid_cents,
                });
            }
            return Err(
                "This payment request was already used. Refresh before trying again".into(),
            );
        }
        let due = opening.amount_cents - opening.paid_cents;
        if request.amount_cents > due || opening.is_active != 1 || opening.deleted {
            return Err("Payment exceeds the opening balance or supplier is inactive".into());
        }
        if let Some(bank) = &request.bank_account_id {
            crate::finance::banking::service::require_bank(
                &mut tx,
                bank,
                &chrono::Local::now().format("%Y-%m-%d").to_string(),
            )
            .await
            .map_err(AppError::from_legacy)?;
        }
        let shift: Option<String> = if request.method == "cash" {
            Some(
                repository::open_shift(&mut tx, false)
                    .await?
                    .ok_or("Open a cash drawer before paying a supplier in cash")?,
            )
        } else {
            None
        };
        let voucher = format!(
            "SP-{}",
            Uuid::new_v4().simple().to_string()[..12].to_uppercase()
        );
        repository::insert_opening_payment(
            &mut tx,
            &id,
            &voucher,
            &request.po_id,
            &opening.supplier_id,
            request.amount_cents,
            &request.method,
            request.reference.as_deref(),
            request.notes.as_deref(),
            &chrono::Utc::now().to_rfc3339(),
            actor,
            shift.as_deref(),
            request.bank_account_id.as_deref(),
            &chrono::Local::now().format("%Y-%m-%d").to_string(),
        )
        .await?;
        repository::commit(tx).await?;
        return Ok(PaymentReceipt {
            id,
            voucher_number: voucher,
            amount_cents: request.amount_cents,
            balance_cents: due - request.amount_cents,
        });
    }
    let po = repository::purchase_order(&mut tx, &request.po_id)
        .await?
        .ok_or("Purchase order was not found")?;
    if !matches!(po.status.as_str(), "partial" | "received") {
        return Err("Receive goods before paying this purchase order".into());
    }
    let lines = repository::order_lines(&mut tx, &request.po_id).await?;
    let ordered: f64 = lines.iter().map(|r| r.line_total).sum();
    let received: f64 = lines
        .iter()
        .map(|r| {
            let qty = r.quantity_ordered;
            if qty <= 0 {
                0.0
            } else {
                r.line_total * r.quantity_received as f64 / qty as f64
            }
        })
        .sum();
    let ratio = if ordered > 0.0 {
        (received / ordered).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let receipt_adjustment = repository::receipt_adjustment(&mut tx, &request.po_id).await?;
    let accrued_cents = ((po.total_amount * ratio + receipt_adjustment) * 100.0).round() as i64;
    let paid_cents = repository::paid_total(&mut tx, &request.po_id).await?;
    if let Some(id) = &request.request_id {
        if let Some(prior) = repository::supplier_payment(&mut tx, id).await? {
            if prior.po_id == request.po_id
                && prior.amount_cents == request.amount_cents
                && prior.method == request.method
                && prior.bank_account_id == request.bank_account_id
                && prior.reference
                    == request
                        .reference
                        .as_deref()
                        .map(str::trim)
                        .map(String::from)
                && prior.notes == request.notes.as_deref().map(str::trim).map(String::from)
                && prior.recorded_by == actor
            {
                return Ok(PaymentReceipt {
                    id: id.clone(),
                    voucher_number: prior.voucher_number,
                    amount_cents: request.amount_cents,
                    balance_cents: accrued_cents - paid_cents,
                });
            }
            return Err("This payment request was already used".into());
        }
    }
    if let Some(bank) = &request.bank_account_id {
        crate::finance::banking::service::require_bank(
            &mut tx,
            bank,
            &chrono::Local::now().format("%Y-%m-%d").to_string(),
        )
        .await
        .map_err(AppError::from_legacy)?;
    }
    if request.amount_cents > accrued_cents - paid_cents {
        return Err(format!("Payment of Rs {:.2} exceeds the outstanding received-goods balance of Rs {:.2}. Overpayment is not allowed. Reduce the amount or receive the remaining goods first.", request.amount_cents as f64 / 100.0, (accrued_cents - paid_cents).max(0) as f64 / 100.0).into());
    }
    let shift_id: Option<String> = if request.method == "cash" {
        Some(
            repository::open_shift(&mut tx, true)
                .await?
                .ok_or("Open a cash drawer before paying a supplier in cash")?,
        )
    } else {
        None
    };
    let id = request
        .request_id
        .clone()
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let voucher_number = format!(
        "SP-{}",
        Uuid::new_v4().simple().to_string()[..12].to_uppercase()
    );
    let now = chrono::Utc::now().to_rfc3339();
    repository::insert_payment(
        &mut tx,
        &id,
        &voucher_number,
        &po.supplier_id,
        &request.po_id,
        request.amount_cents,
        &request.method,
        request.reference.as_deref().map(str::trim),
        request.notes.as_deref().map(str::trim),
        &now,
        actor,
        shift_id.as_deref(),
        request.bank_account_id.as_deref(),
        &chrono::Local::now().format("%Y-%m-%d").to_string(),
    )
    .await?;
    repository::commit(tx).await?;
    Ok(PaymentReceipt {
        id,
        voucher_number,
        amount_cents: request.amount_cents,
        balance_cents: accrued_cents - paid_cents - request.amount_cents,
    })
}
