use super::{dto::PaymentRequest, service};
use sqlx::sqlite::SqlitePoolOptions;

#[tokio::test]
async fn payment_is_limited_to_received_goods_and_audited() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::database_api::initialize(&pool).await.unwrap();
    let actor = "00000000-0000-0000-0000-000000000001";
    sqlx::query("INSERT INTO suppliers (id, supplier_code, name, created_at, updated_at) VALUES ('sup', 'S1', 'Supplier', 'now', 'now')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO products (id, sku, name, unit_price, cost_price, created_at, updated_at) VALUES ('p', 'P1', 'Product', 10, 5, 'now', 'now')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO purchase_orders (id, po_number, supplier_id, order_date, status, total_amount, created_by, created_at, updated_at) VALUES ('po', 'PO1', 'sup', '2026-10-29', 'partial', 100, ?, 'now', 'now')")
        .bind(actor).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, quantity_ordered, quantity_received, unit_cost, line_total, created_at) VALUES ('line', 'po', 'p', 10, 5, 10, 100, 'now')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO cashier_shifts (id, cashier_id, opened_at, opening_cash_cents, status) VALUES ('drawer', ?, '2026-10-29', 10000, 'open')")
        .bind(actor).execute(&pool).await.unwrap();
    let request = |cents| PaymentRequest {
        bank_account_id: None,
        request_id: None,
        po_id: "po".into(),
        amount_cents: cents,
        method: "cash".into(),
        reference: None,
        notes: None,
    };
    assert!(service::record(&pool, actor, request(5001)).await.is_err());
    let receipt = service::record(&pool, actor, request(3000)).await.unwrap();
    assert_eq!(receipt.balance_cents, 2000);
    assert!(service::record(&pool, actor, request(2001)).await.is_err());
    let stored: i64 =
        sqlx::query_scalar("SELECT SUM(amount_cents) FROM supplier_payments WHERE po_id = 'po'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, 3000);
    let shift: String =
        sqlx::query_scalar("SELECT shift_id FROM supplier_payments WHERE po_id = 'po'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(shift, "drawer");
}

#[tokio::test]
async fn supplier_due_combines_old_receipts_with_actual_invoice_prices() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::database_api::initialize(&pool).await.unwrap();
    let actor = "00000000-0000-0000-0000-000000000001";
    sqlx::query("INSERT INTO suppliers (id, supplier_code, name, created_at, updated_at) VALUES ('sup', 'S1', 'Supplier', 'now', 'now')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO products (id, sku, name, unit_price, cost_price, created_at, updated_at) VALUES ('p', 'P1', 'Product', 10, 5, 'now', 'now')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO purchase_orders (id, po_number, supplier_id, order_date, status, total_amount, created_by, created_at, updated_at) VALUES ('po', 'PO1', 'sup', '2026-10-29', 'partial', 100, ?, 'now', 'now')")
        .bind(actor).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, quantity_ordered, quantity_received, unit_cost, line_total, created_at) VALUES ('line', 'po', 'p', 10, 5, 10, 100, 'now')")
        .execute(&pool).await.unwrap();
    let request = serde_json::from_value(serde_json::json!({
        "poId":"po", "invoiceNumber":"", "supplierBillNumber":"DIST-1", "paymentMethod":"credit", "paymentAmount":0,
        "userId":actor, "invoiceDiscountPercent":0,"invoiceDiscountFlat":4,"invoiceAdvanceTaxPercent":0,
        "items":[{"poItemId":"line","productId":"p","quantity":2,"bonusQuantity":1,"unitCost":20,"salePrice":25,
            "discountPercent":0,"advanceTaxPercent":0,"batchNumber":"DIST-B","expiryDate":"2099-12-31"}]
    })).unwrap();
    let receipt = crate::purchase_orders::service::receive_detailed(&pool, request)
        .await
        .unwrap();
    assert_eq!(receipt.net_payable, 36.0);
    let payment = |amount_cents| PaymentRequest {
        bank_account_id: None,
        request_id: None,
        po_id: "po".into(),
        amount_cents,
        method: "mobile".into(),
        reference: None,
        notes: None,
    };
    // Old received stock accrued 50; new invoice accrues 36, independent of quoted order cost.
    assert!(service::record(&pool, actor, payment(8601)).await.is_err());
    let paid = service::record(&pool, actor, payment(8600)).await.unwrap();
    assert_eq!(paid.balance_cents, 0);
    assert!(service::record(&pool, actor, payment(1)).await.is_err());
}
