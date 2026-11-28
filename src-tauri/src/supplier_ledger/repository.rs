use crate::error::AppResult;
use sqlx::{Pool, Row, Sqlite, Transaction};

pub(crate) struct OpeningBalance {
    pub supplier_id: String,
    pub amount_cents: i64,
    pub paid_cents: i64,
    pub is_active: i64,
    pub deleted: bool,
}
pub(crate) struct OpeningPayment {
    pub opening_id: String,
    pub amount_cents: i64,
    pub method: String,
    pub reference: Option<String>,
    pub notes: Option<String>,
    pub recorded_by: String,
    pub bank_account_id: Option<String>,
    pub voucher_number: String,
}
pub(crate) struct PurchaseOrder {
    pub supplier_id: String,
    pub status: String,
    pub total_amount: f64,
}
pub(crate) struct OrderLine {
    pub quantity_ordered: i64,
    pub quantity_received: i64,
    pub line_total: f64,
}
pub(crate) struct SupplierPayment {
    pub po_id: String,
    pub amount_cents: i64,
    pub method: String,
    pub bank_account_id: Option<String>,
    pub reference: Option<String>,
    pub notes: Option<String>,
    pub recorded_by: String,
    pub voucher_number: String,
}

pub(crate) async fn begin(pool: &Pool<Sqlite>) -> AppResult<Transaction<'_, Sqlite>> {
    Ok(pool.begin().await?)
}
pub(crate) async fn commit(tx: Transaction<'_, Sqlite>) -> AppResult<()> {
    Ok(tx.commit().await?)
}
pub(crate) async fn user_role(
    tx: &mut Transaction<'_, Sqlite>,
    actor: &str,
) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
    )
    .bind(actor)
    .fetch_optional(&mut **tx)
    .await?)
}
pub(crate) async fn opening_balance(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<OpeningBalance>> {
    Ok(sqlx::query("SELECT o.*,s.is_active,s.deleted_at FROM supplier_opening_outstanding o JOIN suppliers s ON s.id=o.supplier_id WHERE o.id=?").bind(id).fetch_optional(&mut **tx).await?.map(|r| OpeningBalance {
        supplier_id:r.get("supplier_id"), amount_cents:r.get("amount_cents"), paid_cents:r.get("paid_cents"),
        is_active:r.get("is_active"), deleted:r.get::<Option<String>,_>("deleted_at").is_some(),
    }))
}
pub(crate) async fn opening_payment(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<OpeningPayment>> {
    Ok(
        sqlx::query("SELECT * FROM supplier_opening_payments WHERE id=?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .map(|r| OpeningPayment {
                opening_id: r.get("opening_id"),
                amount_cents: r.get("amount_cents"),
                method: r.get("method"),
                reference: r.get("reference"),
                notes: r.get("notes"),
                recorded_by: r.get("recorded_by"),
                bank_account_id: r.get("bank_account_id"),
                voucher_number: r.get("voucher_number"),
            }),
    )
}
pub(crate) async fn purchase_order(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<PurchaseOrder>> {
    Ok(
        sqlx::query("SELECT supplier_id, status, total_amount FROM purchase_orders WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .map(|r| PurchaseOrder {
                supplier_id: r.get("supplier_id"),
                status: r.get("status"),
                total_amount: r.get("total_amount"),
            }),
    )
}
pub(crate) async fn order_lines(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Vec<OrderLine>> {
    Ok(sqlx::query("SELECT quantity_ordered, quantity_received, line_total FROM purchase_order_items WHERE po_id = ?").bind(id).fetch_all(&mut **tx).await?.into_iter().map(|r| OrderLine { quantity_ordered:r.get("quantity_ordered"),quantity_received:r.get("quantity_received"),line_total:r.get("line_total") }).collect())
}
pub(crate) async fn receipt_adjustment(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<f64> {
    Ok(sqlx::query_scalar("SELECT COALESCE((SELECT SUM(pr.net_payable - COALESCE((SELECT SUM(ri.quantity * i.line_total / NULLIF(i.quantity_ordered, 0)) FROM purchase_receipt_items ri JOIN purchase_order_items i ON i.id = ri.po_item_id WHERE ri.receipt_id = pr.id), 0) * CASE WHEN (SELECT SUM(i.line_total) FROM purchase_order_items i WHERE i.po_id = po.id) > 0 THEN po.total_amount / (SELECT SUM(i.line_total) FROM purchase_order_items i WHERE i.po_id = po.id) ELSE 0 END) FROM purchase_receipts pr WHERE pr.po_id = po.id), 0.0) FROM purchase_orders po WHERE po.id = ?").bind(id).fetch_one(&mut **tx).await?)
}
pub(crate) async fn paid_total(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM supplier_payments WHERE po_id = ?",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}
pub(crate) async fn supplier_payment(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<SupplierPayment>> {
    Ok(sqlx::query("SELECT * FROM supplier_payments WHERE id=?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .map(|r| SupplierPayment {
            po_id: r.get("po_id"),
            amount_cents: r.get("amount_cents"),
            method: r.get("method"),
            bank_account_id: r.get("bank_account_id"),
            reference: r.get("reference"),
            notes: r.get("notes"),
            recorded_by: r.get("recorded_by"),
            voucher_number: r.get("voucher_number"),
        }))
}
pub(crate) async fn open_shift(
    tx: &mut Transaction<'_, Sqlite>,
    limit_one: bool,
) -> AppResult<Option<String>> {
    let query = if limit_one {
        "SELECT id FROM cashier_shifts WHERE status = 'open' LIMIT 1"
    } else {
        "SELECT id FROM cashier_shifts WHERE status='open'"
    };
    Ok(sqlx::query_scalar(query).fetch_optional(&mut **tx).await?)
}
pub(crate) async fn insert_opening_payment(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    voucher: &str,
    opening: &str,
    supplier: &str,
    amount: i64,
    method: &str,
    reference: Option<&str>,
    notes: Option<&str>,
    now: &str,
    actor: &str,
    shift: Option<&str>,
    bank: Option<&str>,
    bank_day: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO supplier_opening_payments(id,voucher_number,opening_id,supplier_id,amount_cents,method,reference,notes,paid_at,recorded_by,shift_id,bank_account_id,bank_entry_date) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)").bind(id).bind(voucher).bind(opening).bind(supplier).bind(amount).bind(method).bind(reference).bind(notes).bind(now).bind(actor).bind(shift).bind(bank).bind(bank_day).execute(&mut **tx).await?;
    Ok(())
}
pub(crate) async fn insert_payment(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    voucher: &str,
    supplier: &str,
    po: &str,
    amount: i64,
    method: &str,
    reference: Option<&str>,
    notes: Option<&str>,
    now: &str,
    actor: &str,
    shift: Option<&str>,
    bank: Option<&str>,
    bank_day: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO supplier_payments (id, voucher_number, supplier_id, po_id, amount_cents, method, reference, notes, paid_at, recorded_by, shift_id, bank_account_id, bank_entry_date) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)").bind(id).bind(voucher).bind(supplier).bind(po).bind(amount).bind(method).bind(reference).bind(notes).bind(now).bind(actor).bind(shift).bind(bank).bind(bank_day).execute(&mut **tx).await?;
    Ok(())
}
