pub(crate) use crate::inventory::dto::DecisionRequest;
use crate::inventory::dto::NewBatchRequest;
use sqlx::{Pool, Sqlite};

#[tauri::command]
pub(crate) async fn decide_adjustment(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: DecisionRequest,
) -> Result<(), String> {
    crate::inventory::service::decide_adjustment(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn decide_return(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: DecisionRequest,
) -> Result<(), String> {
    crate::inventory::service::decide_return(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn add_batch(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: NewBatchRequest,
) -> Result<String, String> {
    crate::inventory::service::add_batch(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    const ADMIN: &str = "00000000-0000-0000-0000-000000000001";
    const CASHIER: &str = "cashier-test";

    async fn fixture() -> Pool<Sqlite> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/001_initial_schema.sql"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/004_phase5_inventory.sql"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/007_desktop_operations.sql"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO cashier_shifts (id, cashier_id, opened_at, opening_cash_cents, status) VALUES ('test-shift', ?, '2026-10-25T09:00:00Z', 10000, 'open')")
            .bind(ADMIN).execute(&pool).await.unwrap();
        sqlx::query("ALTER TABLE sales_returns ADD COLUMN refunded_by TEXT")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/005_approval_guards.sql"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, username, password_hash, full_name, role, created_at, updated_at) VALUES (?, 'cashier-test', 'hash', 'Cashier', 'cashier', 'now', 'now')")
            .bind(CASHIER).execute(&pool).await.unwrap();
        pool
    }

    fn request(record_id: &str, action: &str) -> DecisionRequest {
        DecisionRequest {
            record_id: record_id.into(),
            timestamp: "2026-10-25T12:00:00Z".into(),
            action: action.into(),
        }
    }

    #[tokio::test]
    async fn adjustment_rejects_cashier_and_direct_sql_bypass() {
        let pool = fixture().await;
        sqlx::query("INSERT INTO stock_adjustments (id, adjustment_number, adjustment_date, adjustment_type, reason, total_value, status, created_by, created_at, updated_at) VALUES ('adj', 'ADJ-TEST', '2026-10-25', 'increase', 'found', 5, 'pending', ?, 'now', 'now')")
            .bind(ADMIN).execute(&pool).await.unwrap();
        assert!(
            decide_adjustment(&pool, CASHIER, request("adj", "approved"))
                .await
                .is_err()
        );
        assert!(sqlx::query("UPDATE stock_adjustments SET status = 'approved', approved_by = ?, approved_at = 'now' WHERE id = 'adj'")
            .bind(CASHIER).execute(&pool).await.is_err());
        assert!(sqlx::query("UPDATE stock_adjustments SET status = 'rejected', approved_by = ?, approved_at = 'now' WHERE id = 'adj'")
            .bind(ADMIN).execute(&pool).await.is_ok());
        assert!(decide_adjustment(&pool, ADMIN, request("adj", "approved"))
            .await
            .is_err());
    }

    #[tokio::test]
    async fn return_requires_approval_before_refund_and_privileged_user() {
        let pool = fixture().await;
        sqlx::query("INSERT INTO sales_invoices (id, invoice_number, cashier_id, invoice_date, total_amount, tax_amount, discount_amount, net_amount, payment_method, status, created_at, updated_at) VALUES ('invoice', 'INV-TEST', ?, '2026-10-25', 10, 0, 0, 10, 'cash', 'completed', 'now', 'now')")
            .bind(ADMIN).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO sales_returns (id, return_number, original_invoice_id, return_date, return_reason, subtotal, tax_amount, refund_amount, refund_method, status, processed_by, created_at, updated_at) VALUES ('ret', 'RET-TEST', 'invoice', '2026-10-25', 'defective', 5, 0, 5, 'cash', 'pending', ?, 'now', 'now')")
            .bind(ADMIN).execute(&pool).await.unwrap();
        assert!(decide_return(&pool, ADMIN, request("ret", "refunded"))
            .await
            .is_err());
        assert!(decide_return(&pool, CASHIER, request("ret", "approved"))
            .await
            .is_err());
        assert!(sqlx::query("UPDATE sales_returns SET status = 'refunded', approved_by = ?, approved_at = 'now' WHERE id = 'ret'")
            .bind(ADMIN).execute(&pool).await.is_err());
        assert!(sqlx::query("UPDATE sales_returns SET status = 'approved', approved_by = ?, approved_at = 'now' WHERE id = 'ret'")
            .bind(CASHIER).execute(&pool).await.is_err());
        decide_return(&pool, ADMIN, request("ret", "approved"))
            .await
            .unwrap();
        let pending_reference: Option<String> =
            sqlx::query_scalar("SELECT refund_reference FROM sales_returns WHERE id = 'ret'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(pending_reference, None);
        decide_return(&pool, ADMIN, request("ret", "refunded"))
            .await
            .unwrap();
        let refund_reference: String =
            sqlx::query_scalar("SELECT refund_reference FROM sales_returns WHERE id = 'ret'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(refund_reference.starts_with("RF-"));
        assert!(decide_return(&pool, ADMIN, request("ret", "refunded"))
            .await
            .is_err());
        let unchanged: String =
            sqlx::query_scalar("SELECT refund_reference FROM sales_returns WHERE id = 'ret'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(refund_reference, unchanged);
        assert!(
            sqlx::query("UPDATE sales_returns SET status = 'rejected' WHERE id = 'ret'")
                .execute(&pool)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn batch_creation_requires_manager_and_rolls_back_without_movement() {
        let pool = fixture().await;
        sqlx::query("INSERT INTO products (id, sku, name, unit_price, cost_price, created_at, updated_at) VALUES ('p1', 'P1', 'Test', 10, 5, 'now', 'now')")
            .execute(&pool).await.unwrap();
        let request = || NewBatchRequest {
            product_id: "p1".into(),
            batch_number: "B1".into(),
            expiry_date: "2099-12-31".into(),
            quantity: 5,
            cost: 5.0,
            received_date: "2026-10-25".into(),
            timestamp: "2026-10-25T12:00:00Z".into(),
        };
        assert!(add_batch(&pool, CASHIER, request()).await.is_err());
        sqlx::raw_sql("CREATE TRIGGER fail_movement BEFORE INSERT ON stock_movements BEGIN SELECT RAISE(ABORT, 'test failure'); END;")
            .execute(&pool).await.unwrap();
        assert!(add_batch(&pool, ADMIN, request()).await.is_err());
        let batches: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM product_batches")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(batches, 0);
        sqlx::query("DROP TRIGGER fail_movement")
            .execute(&pool)
            .await
            .unwrap();
        assert!(add_batch(&pool, ADMIN, request()).await.is_ok());
        let movements: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM stock_movements")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(movements, 1);
    }
}
