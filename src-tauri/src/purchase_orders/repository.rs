//! SQL and transaction ownership for purchase orders and purchase receipts.
use crate::{
    error::AppResult,
    purchase_orders::dto::{OrderLine, ProductSearchResult, ReceiveItemDetail},
};
use sqlx::{Pool, Row, Sqlite, Transaction};
use uuid::Uuid;

pub(crate) struct PurchaseTransaction<'a> {
    tx: Transaction<'a, Sqlite>,
}

#[derive(Debug)]
pub(crate) struct OrderItemData {
    pub product_id: String,
    pub quantity_ordered: i64,
    pub quantity_received: i64,
    pub unit_cost: f64,
}

impl<'a> PurchaseTransaction<'a> {
    pub(crate) async fn begin(pool: &'a Pool<Sqlite>) -> AppResult<Self> {
        Ok(Self {
            tx: pool.begin().await?,
        })
    }

    pub(crate) async fn commit(self) -> AppResult<()> {
        self.tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn user_role(&mut self, user_id: &str) -> AppResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(user_id)
        .fetch_optional(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn supplier_is_active(&mut self, supplier_id: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, String>(
            "SELECT id FROM suppliers WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(supplier_id)
        .fetch_optional(&mut *self.tx)
        .await?
        .is_some())
    }

    pub(crate) async fn product_is_active(&mut self, product_id: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, String>(
            "SELECT id FROM products WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(product_id)
        .fetch_optional(&mut *self.tx)
        .await?
        .is_some())
    }

    pub(crate) async fn cancel_order(&mut self, po_id: &str) -> AppResult<bool> {
        let result = sqlx::query("UPDATE purchase_orders SET status = 'cancelled', updated_at = datetime('now') WHERE id = ? AND status IN ('draft', 'sent') AND NOT EXISTS (SELECT 1 FROM purchase_order_items WHERE po_id = ? AND quantity_received > 0)")
            .bind(po_id).bind(po_id).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn order_for_edit(&mut self, id: &str) -> AppResult<Option<(String, String)>> {
        let row = sqlx::query("SELECT po_number, status FROM purchase_orders WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *self.tx)
            .await?;
        Ok(row.map(|row| (row.get("po_number"), row.get("status"))))
    }

    pub(crate) async fn received_quantity(&mut self, id: &str) -> AppResult<i64> {
        Ok(sqlx::query_scalar(
            "SELECT COALESCE(SUM(quantity_received), 0) FROM purchase_order_items WHERE po_id = ?",
        )
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn update_order(
        &mut self,
        id: &str,
        supplier_id: &str,
        order_date: &str,
        expected_delivery_date: Option<&str>,
        status: &str,
        subtotal: f64,
        tax_amount: f64,
        discount: f64,
        shipping: f64,
        total: f64,
        notes: Option<&str>,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE purchase_orders SET supplier_id = ?, order_date = ?, expected_delivery_date = ?, status = ?, subtotal = ?, tax_amount = ?, discount_amount = ?, shipping_cost = ?, total_amount = ?, notes = ?, updated_at = ? WHERE id = ?")
            .bind(supplier_id).bind(order_date).bind(expected_delivery_date).bind(status)
            .bind(subtotal).bind(tax_amount).bind(discount).bind(shipping).bind(total)
            .bind(notes).bind(timestamp).bind(id).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn delete_order_items(&mut self, id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM purchase_order_items WHERE po_id = ?")
            .bind(id)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub(crate) async fn insert_order(
        &mut self,
        id: &str,
        po_number: &str,
        supplier_id: &str,
        order_date: &str,
        expected_delivery_date: Option<&str>,
        status: &str,
        subtotal: f64,
        tax_amount: f64,
        discount: f64,
        shipping: f64,
        total: f64,
        notes: Option<&str>,
        user_id: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO purchase_orders (id, po_number, supplier_id, order_date, expected_delivery_date, status, subtotal, tax_amount, discount_amount, shipping_cost, total_amount, notes, created_by, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(id).bind(po_number).bind(supplier_id).bind(order_date).bind(expected_delivery_date)
            .bind(status).bind(subtotal).bind(tax_amount).bind(discount).bind(shipping).bind(total)
            .bind(notes).bind(user_id).bind(timestamp).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_order_item(
        &mut self,
        item_id: &str,
        po_id: &str,
        line: &OrderLine,
        line_total: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, quantity_ordered, quantity_received, unit_cost, tax_rate, discount_percent, line_total, created_at) VALUES (?, ?, ?, ?, 0, ?, ?, ?, ?, ?)")
            .bind(item_id).bind(po_id).bind(&line.product_id).bind(line.quantity_ordered)
            .bind(line.unit_cost).bind(line.tax_rate).bind(line.discount_percent).bind(line_total)
            .bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn receiving_order_status(
        &mut self,
        po_id: &str,
    ) -> AppResult<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT status FROM purchase_orders WHERE id = ?")
                .bind(po_id)
                .fetch_optional(&mut *self.tx)
                .await?,
        )
    }

    pub(crate) async fn expiry_is_future(&mut self, expiry: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, i64>(
            "SELECT CASE WHEN date(?) IS NOT NULL AND date(?) > date('now') THEN 1 ELSE 0 END",
        )
        .bind(expiry)
        .bind(expiry)
        .fetch_one(&mut *self.tx)
        .await?
            != 0)
    }

    pub(crate) async fn order_item(
        &mut self,
        item_id: &str,
        po_id: &str,
    ) -> AppResult<Option<OrderItemData>> {
        let row = sqlx::query("SELECT product_id, quantity_ordered, quantity_received, unit_cost FROM purchase_order_items WHERE id = ? AND po_id = ?")
            .bind(item_id).bind(po_id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| OrderItemData {
            product_id: row.get("product_id"),
            quantity_ordered: row.get("quantity_ordered"),
            quantity_received: row.get("quantity_received"),
            unit_cost: row.get("unit_cost"),
        }))
    }

    pub(crate) async fn batch_by_number(
        &mut self,
        product_id: &str,
        batch_number: &str,
    ) -> AppResult<Option<(String, String)>> {
        let row = sqlx::query(
            "SELECT id, expiry_date FROM product_batches WHERE product_id = ? AND batch_number = ?",
        )
        .bind(product_id)
        .bind(batch_number)
        .fetch_optional(&mut *self.tx)
        .await?;
        Ok(row.map(|row| (row.get("id"), row.get("expiry_date"))))
    }

    pub(crate) async fn add_batch_stock(
        &mut self,
        batch_id: &str,
        quantity: i64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE product_batches SET quantity_in_stock = quantity_in_stock + ?, updated_at = ? WHERE id = ?")
            .bind(quantity).bind(timestamp).bind(batch_id).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_batch(
        &mut self,
        id: &str,
        product_id: &str,
        batch_number: &str,
        expiry: &str,
        quantity: i64,
        unit_cost: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO product_batches (id, product_id, batch_number, expiry_date, quantity_in_stock, cost_price_at_batch, received_date, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, date('now'), ?, ?)")
            .bind(id).bind(product_id).bind(batch_number).bind(expiry).bind(quantity).bind(unit_cost)
            .bind(timestamp).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn update_product_prices(
        &mut self,
        product_id: &str,
        sale_price: f64,
        cost_price: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE products SET unit_price = ?, cost_price = ?, updated_at = ? WHERE id = ?",
        )
        .bind(sale_price)
        .bind(cost_price)
        .bind(timestamp)
        .bind(product_id)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    pub(crate) async fn receive_order_line(
        &mut self,
        item_id: &str,
        po_id: &str,
        quantity: i64,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE purchase_order_items SET quantity_received = quantity_received + ? WHERE id = ? AND po_id = ? AND quantity_received + ? <= quantity_ordered")
            .bind(quantity).bind(item_id).bind(po_id).bind(quantity).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn insert_stock_movement(
        &mut self,
        product_id: &str,
        batch_id: &str,
        quantity: i64,
        po_id: &str,
        user_id: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO stock_movements (id, product_id, batch_id, movement_type, quantity, reference_type, reference_id, user_id, movement_date, created_at) VALUES (?, ?, ?, 'in', ?, 'purchase_order', ?, ?, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(product_id).bind(batch_id).bind(quantity)
            .bind(po_id).bind(user_id).bind(timestamp).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn order_receiving_totals(&mut self, po_id: &str) -> AppResult<(i64, i64)> {
        let row = sqlx::query("SELECT COALESCE(SUM(quantity_ordered), 0) AS ordered, COALESCE(SUM(quantity_received), 0) AS received FROM purchase_order_items WHERE po_id = ?")
            .bind(po_id).fetch_one(&mut *self.tx).await?;
        Ok((row.get("ordered"), row.get("received")))
    }

    pub(crate) async fn set_order_receiving_status(
        &mut self,
        po_id: &str,
        status: &str,
        user_id: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE purchase_orders SET status = ?, received_date = CASE WHEN ? = 'received' THEN date('now') ELSE received_date END, received_by = ?, updated_at = ? WHERE id = ?")
            .bind(status).bind(status).bind(user_id).bind(timestamp).bind(po_id)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn receipt_date_is_valid(&mut self, date: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, i64>("SELECT CASE WHEN length(?) = 10 AND date(?) = ? AND date(?) <= date('now', 'localtime') THEN 1 ELSE 0 END")
            .bind(date).bind(date).bind(date).bind(date).fetch_one(&mut *self.tx).await? == 1)
    }

    pub(crate) async fn order_id_exists(&mut self, id: &str) -> AppResult<bool> {
        Ok(
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM purchase_orders WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *self.tx)
                .await?
                != 0,
        )
    }

    pub(crate) async fn insert_direct_order(
        &mut self,
        id: &str,
        reference: &str,
        supplier_id: &str,
        received_date: &str,
        subtotal: f64,
        tax: f64,
        discount: f64,
        net: f64,
        user_id: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO purchase_orders (id, po_number, supplier_id, order_date, status, subtotal, tax_amount, discount_amount, shipping_cost, total_amount, notes, created_by, created_at, updated_at) VALUES (?, ?, ?, ?, 'sent', ?, ?, ?, 0, ?, 'Direct distributor invoice', ?, ?, ?)")
            .bind(id).bind(reference).bind(supplier_id).bind(received_date).bind(subtotal).bind(tax)
            .bind(discount).bind(net).bind(user_id).bind(timestamp).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_direct_order_item(
        &mut self,
        item_id: &str,
        po_id: &str,
        item: &ReceiveItemDetail,
        line_total: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO purchase_order_items (id, po_id, product_id, quantity_ordered, quantity_received, unit_cost, tax_rate, discount_percent, line_total, created_at) VALUES (?, ?, ?, ?, 0, ?, ?, ?, ?, ?)")
            .bind(item_id).bind(po_id).bind(&item.product_id).bind(item.quantity).bind(item.unit_cost)
            .bind(item.advance_tax_percent).bind(item.discount_percent).bind(line_total).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn next_receipt_sequence(&mut self) -> AppResult<i64> {
        Ok(sqlx::query_scalar("SELECT COALESCE(MAX(CAST(SUBSTR(invoice_number, 4) AS INTEGER)), 0) + 1 FROM purchase_receipts WHERE invoice_number LIKE 'PI-%'")
            .fetch_one(&mut *self.tx).await?)
    }

    pub(crate) async fn next_receipt_sequence_from_pool(pool: &Pool<Sqlite>) -> AppResult<i64> {
        Ok(sqlx::query_scalar("SELECT COALESCE(MAX(CAST(SUBSTR(invoice_number, 4) AS INTEGER)), 0) + 1 FROM purchase_receipts WHERE invoice_number LIKE 'PI-%'")
            .fetch_one(pool).await?)
    }

    pub(crate) async fn rename_direct_order(
        &mut self,
        po_id: &str,
        invoice_number: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE purchase_orders SET po_number = ? WHERE id = ?")
            .bind(invoice_number)
            .bind(po_id)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub(crate) async fn insert_receipt(
        &mut self,
        id: &str,
        po_id: &str,
        user_id: &str,
        received_date: &str,
        bill_number: &str,
        invoice_number: &str,
        discount_percent: f64,
        discount: f64,
        tax_percent: f64,
        tax: f64,
        net: f64,
        subtotal: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO purchase_receipts (id, po_id, received_by, received_date, supplier_bill_number, invoice_number, payment_method, invoice_discount_percent, invoice_discount_amount, invoice_advance_tax_percent, invoice_advance_tax_amount, payment_amount, balance, net_payable, total_amount, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, 'credit', ?, ?, ?, ?, 0, ?, ?, ?, ?, ?)")
            .bind(id).bind(po_id).bind(user_id).bind(received_date).bind(bill_number).bind(invoice_number)
            .bind(discount_percent).bind(discount).bind(tax_percent).bind(tax).bind(net).bind(net)
            .bind(subtotal).bind(timestamp).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_receipt_item(
        &mut self,
        receipt_id: &str,
        item: &ReceiveItemDetail,
        discount: f64,
        tax: f64,
        total: f64,
        margin: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO purchase_receipt_items (id, receipt_id, po_item_id, product_id, quantity, bonus_quantity, unit_cost, discount_percent, discount_amount, advance_tax_percent, advance_tax_amount, sale_price, margin_percent, line_total, batch_number, expiry_date, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(receipt_id).bind(&item.po_item_id).bind(&item.product_id)
            .bind(item.quantity).bind(item.bonus_quantity).bind(item.unit_cost).bind(item.discount_percent)
            .bind(discount).bind(item.advance_tax_percent).bind(tax).bind(item.sale_price).bind(margin).bind(total)
            .bind(item.batch_number.trim()).bind(&item.expiry_date).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn search_products(
        pool: &Pool<Sqlite>,
        search_term: &str,
    ) -> AppResult<Vec<ProductSearchResult>> {
        let rows = sqlx::query("SELECT p.id, p.name, p.generic_name, m.name AS manufacturer, p.unit_price AS sale_price, COALESCE(SUM(i.quantity_in_stock), 0) as current_stock, (SELECT pri.unit_cost FROM purchase_receipt_items pri JOIN purchase_receipts pr ON pri.receipt_id = pr.id WHERE pri.product_id = p.id ORDER BY pr.received_date DESC LIMIT 1) as last_purchase_price FROM products p LEFT JOIN product_batches i ON p.id = i.product_id LEFT JOIN manufacturers m ON p.manufacturer_id = m.id WHERE p.is_active = 1 AND p.deleted_at IS NULL AND (p.name LIKE ? OR p.generic_name LIKE ? OR p.barcode LIKE ?) GROUP BY p.id ORDER BY p.name LIMIT 50")
            .bind(search_term).bind(search_term).bind(search_term).fetch_all(pool).await?;
        Ok(rows
            .into_iter()
            .map(|row| ProductSearchResult {
                id: row.get("id"),
                name: row.get("name"),
                generic_name: row.get("generic_name"),
                manufacturer: row.get("manufacturer"),
                current_stock: row.get("current_stock"),
                sale_price: row.get("sale_price"),
                last_purchase_price: row.get("last_purchase_price"),
            })
            .collect())
    }
}
