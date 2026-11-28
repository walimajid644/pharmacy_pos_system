pub(crate) use crate::finance::dto::{CloseShiftRequest, OpenShiftRequest, ShiftSummary};
use sqlx::{Pool, Sqlite};

pub(crate) async fn open(pool: &Pool<Sqlite>, actor: &str, cents: i64) -> Result<String, String> {
    crate::finance::shifts::service::open(pool, actor, cents)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn close(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: CloseShiftRequest,
) -> Result<ShiftSummary, String> {
    crate::finance::shifts::service::close(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

async fn get_shift(pool: &Pool<Sqlite>, id: &str) -> Result<ShiftSummary, String> {
    crate::finance::shifts::service::get_shift(pool, id)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn shift_count_is_blind_until_close_and_variance_is_recorded() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::database_api::initialize(&pool).await.unwrap();
        let actor = "00000000-0000-0000-0000-000000000001";
        let id = open(&pool, actor, 10_000).await.unwrap();
        assert!(open(&pool, actor, 0).await.is_err());
        let pending = get_shift(&pool, &id).await.unwrap();
        assert_eq!(pending.expected_cash_cents, None);
        sqlx::query("INSERT INTO sales_invoices (id, invoice_number, cashier_id, shift_id, invoice_date, total_amount, tax_amount, discount_amount, net_amount, payment_method, status, created_at, updated_at) VALUES ('sale', 'SHIFT-SALE', ?, ?, '2026-10-28T12:00:00Z', 15, 0, 0, 15, 'cash', 'completed', 'now', 'now')")
            .bind(actor).bind(&id).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO suppliers (id, supplier_code, name, created_at, updated_at) VALUES ('sup', 'S', 'Supplier', 'now', 'now')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO purchase_orders (id, po_number, supplier_id, order_date, status, total_amount, created_by, created_at, updated_at) VALUES ('po', 'PO', 'sup', '2026-10-28', 'received', 5, ?, 'now', 'now')")
            .bind(actor).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO supplier_payments (id, voucher_number, supplier_id, po_id, amount_cents, method, paid_at, recorded_by, shift_id) VALUES ('payment', 'SP-TEST', 'sup', 'po', 500, 'cash', 'now', ?, ?)")
            .bind(actor).bind(&id).execute(&pool).await.unwrap();
        let closed = close(
            &pool,
            actor,
            CloseShiftRequest {
                shift_id: id.clone(),
                counted_cash_cents: 11_000,
                notes: Some("handover".into()),
            },
        )
        .await
        .unwrap();
        assert_eq!(closed.expected_cash_cents, Some(11_000));
        assert_eq!(closed.variance_cents, Some(0));
        assert!(close(
            &pool,
            actor,
            CloseShiftRequest {
                shift_id: id,
                counted_cash_cents: 0,
                notes: None
            }
        )
        .await
        .is_err());
        assert!(open(&pool, actor, 0).await.is_ok());
    }
    #[tokio::test]
    async fn reconciliation_includes_customer_receipts_expenses_and_excludes_voids() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::database_api::initialize(&pool).await.unwrap();
        let actor = "00000000-0000-0000-0000-000000000001";
        let id = open(&pool, actor, 10_000).await.unwrap();
        sqlx::query("INSERT INTO customers(id,customer_code,first_name,last_name,customer_type,created_at,updated_at) VALUES('c','C','T','C','retail','now','now')").execute(&pool).await.unwrap();
        for (key, kind, cents, status) in [
            ("r", "receipt", 3000, "posted"),
            ("e", "expense", 1500, "posted"),
            ("v", "expense", 9999, "void"),
        ] {
            sqlx::query("INSERT INTO account_entries(id,number,kind,customer_id,category,description,amount_cents,method,entry_date,shift_id,recorded_by,created_at,status) VALUES(?,?,?,?,?,?,?,'cash','2020-01-01',?,?,'now',?)")
            .bind(key).bind(key).bind(kind).bind(if kind=="receipt"{Some("c")}else{None}).bind("General").bind("Test").bind(cents).bind(&id).bind(actor).bind(status).execute(&pool).await.unwrap();
        }
        let result = close(
            &pool,
            actor,
            CloseShiftRequest {
                shift_id: id,
                counted_cash_cents: 11500,
                notes: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(result.expected_cash_cents, Some(11500));
        assert_eq!(result.variance_cents, Some(0));
    }
}
