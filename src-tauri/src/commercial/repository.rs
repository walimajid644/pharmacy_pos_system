use crate::commercial::dto::{DocumentLine, DocumentRequest, EntryRequest};
use sqlx::{Sqlite, Transaction, Pool};

pub(crate) async fn user_role(pool: &Pool<Sqlite>, actor: &str) -> Result<String, String> {
    sqlx::query_scalar("SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL")
        .bind(actor).fetch_one(pool).await.map_err(|_| "Account is unavailable".into())
}

pub(crate) async fn prior_entry(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<Option<sqlx::sqlite::SqliteRow>, String> {
    sqlx::query("SELECT * FROM account_entries WHERE id=?").bind(id).fetch_optional(&mut **tx).await.map_err(|e| e.to_string())
}
pub(crate) async fn active_expense_head(tx: &mut Transaction<'_, Sqlite>, category: &str) -> Result<i64, String> {
    sqlx::query_scalar("SELECT COUNT(*) FROM expense_heads WHERE name=trim(?) COLLATE NOCASE AND is_active=1 AND deleted_at IS NULL").bind(category).fetch_one(&mut **tx).await.map_err(|e|e.to_string())
}
pub(crate) async fn open_shift(tx: &mut Transaction<'_, Sqlite>) -> Result<Option<String>, String> {
    sqlx::query_scalar("SELECT id FROM cashier_shifts WHERE status='open' LIMIT 1").fetch_optional(&mut **tx).await.map_err(|e|e.to_string())
}
pub(crate) async fn collect_customer_balance(tx: &mut Transaction<'_, Sqlite>, customer: &str, cents: i64) -> Result<u64, String> {
    Ok(sqlx::query("UPDATE customers SET current_balance = ROUND(current_balance - ? / 100.0, 2), updated_at = datetime('now') WHERE id=? AND deleted_at IS NULL AND CAST(ROUND(current_balance*100) AS INTEGER)>=?").bind(cents).bind(customer).bind(cents).execute(&mut **tx).await.map_err(|e|e.to_string())?.rows_affected())
}
pub(crate) async fn insert_entry(tx: &mut Transaction<'_, Sqlite>, r: &EntryRequest, number: &str, shift: Option<&str>, actor: &str) -> Result<(), String> {
    sqlx::query("INSERT INTO account_entries (id,number,kind,customer_id,category,description,amount_cents,method,reference,entry_date,shift_id,recorded_by,created_at,bank_account_id) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(&r.request_id).bind(number).bind(&r.kind).bind(&r.customer_id).bind(r.category.trim()).bind(r.description.trim()).bind(r.amount_cents).bind(&r.method).bind(r.reference.trim()).bind(&r.entry_date).bind(shift).bind(actor).bind(chrono::Utc::now().to_rfc3339()).bind(&r.bank_account_id).execute(&mut **tx).await.map_err(|e|e.to_string())?;
    Ok(())
}
pub(crate) async fn posted_entry(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<Option<sqlx::sqlite::SqliteRow>, String> {
    sqlx::query("SELECT * FROM account_entries WHERE id=? AND status='posted'").bind(id).fetch_optional(&mut **tx).await.map_err(|e|e.to_string())
}
pub(crate) async fn shift_is_open(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<i64, String> {
    sqlx::query_scalar("SELECT COUNT(*) FROM cashier_shifts WHERE id=? AND status='open'").bind(id).fetch_one(&mut **tx).await.map_err(|e|e.to_string())
}
pub(crate) async fn refund_customer_balance(tx: &mut Transaction<'_, Sqlite>, cents: i64, customer: &str) -> Result<(), String> {
    sqlx::query("UPDATE customers SET current_balance=ROUND(current_balance+?/100.0,2),updated_at=datetime('now') WHERE id=?").bind(cents).bind(customer).execute(&mut **tx).await.map_err(|e|e.to_string())?; Ok(())
}
pub(crate) async fn mark_entry_void(tx: &mut Transaction<'_, Sqlite>, id: &str, reason: &str, actor: &str) -> Result<(), String> {
    sqlx::query("UPDATE account_entries SET status='void',void_reason=?,voided_by=?,voided_at=? WHERE id=? AND status='posted'").bind(reason.trim()).bind(actor).bind(chrono::Utc::now().to_rfc3339()).bind(id).execute(&mut **tx).await.map_err(|e|e.to_string())?; Ok(())
}
pub(crate) async fn active_customer(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<i64, String> {
    sqlx::query_scalar("SELECT COUNT(*) FROM customers WHERE id=? AND is_active=1 AND deleted_at IS NULL").bind(id).fetch_one(&mut **tx).await.map_err(|e|e.to_string())
}
pub(crate) async fn active_product(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<Option<sqlx::sqlite::SqliteRow>, String> {
    sqlx::query("SELECT pack_size,sell_by_loose_unit FROM products WHERE id=? AND is_active=1 AND deleted_at IS NULL").bind(id).fetch_optional(&mut **tx).await.map_err(|e|e.to_string())
}
pub(crate) async fn update_document(tx: &mut Transaction<'_, Sqlite>, id: &str, r: &DocumentRequest, total: i64, now: &str) -> Result<u64, String> {
    Ok(sqlx::query("UPDATE commercial_documents SET customer_id=?,customer_name=?,document_date=?,due_date=?,notes=?,subtotal_cents=?,updated_at=? WHERE id=? AND kind=? AND status='open'").bind(&r.customer_id).bind(r.customer_name.trim()).bind(&r.document_date).bind(&r.due_date).bind(r.notes.trim()).bind(total).bind(now).bind(id).bind(&r.kind).execute(&mut **tx).await.map_err(|e|e.to_string())?.rows_affected())
}
pub(crate) async fn delete_document_lines(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<(), String> {
    sqlx::query("DELETE FROM commercial_document_items WHERE document_id=?").bind(id).execute(&mut **tx).await.map_err(|e|e.to_string())?; Ok(())
}
pub(crate) async fn insert_document(tx: &mut Transaction<'_, Sqlite>, id: &str, no: &str, r: &DocumentRequest, total: i64, actor: &str, now: &str) -> Result<(), String> {
    sqlx::query("INSERT INTO commercial_documents (id,number,kind,customer_id,customer_name,document_date,due_date,notes,subtotal_cents,created_by,created_at,updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)").bind(id).bind(no).bind(&r.kind).bind(&r.customer_id).bind(r.customer_name.trim()).bind(&r.document_date).bind(&r.due_date).bind(r.notes.trim()).bind(total).bind(actor).bind(now).bind(now).execute(&mut **tx).await.map_err(|e|e.to_string())?; Ok(())
}
pub(crate) async fn insert_document_line(tx: &mut Transaction<'_, Sqlite>, id: &str, document_id: &str, line: &DocumentLine) -> Result<(), String> {
    sqlx::query("INSERT INTO commercial_document_items (id,document_id,product_id,quantity,unit_price_cents) VALUES (?,?,?,?,?)").bind(id).bind(document_id).bind(&line.product_id).bind(line.quantity).bind(line.unit_price_cents).execute(&mut **tx).await.map_err(|e|e.to_string())?; Ok(())
}
pub(crate) async fn cancel_document(pool: &sqlx::Pool<Sqlite>, id: &str, actor: &str) -> Result<u64, String> {
    Ok(sqlx::query("UPDATE commercial_documents SET status='cancelled',updated_at=?,notes=notes || ? WHERE id=? AND status='open'").bind(chrono::Utc::now().to_rfc3339()).bind(format!("\nCancelled by {}",actor)).bind(id).execute(pool).await.map_err(|e|e.to_string())?.rows_affected())
}
