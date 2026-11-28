//! Persistence operations for a sale. The caller owns business decisions and
//! invokes these methods in checkout order on one shared transaction.
use crate::error::AppResult;
use sqlx::{Pool, Row, Sqlite, Transaction};
use uuid::Uuid;

pub(crate) const NEXT_INVOICE_NUMBER_SQL: &str = "SELECT COALESCE(MAX(CAST(invoice_number AS INTEGER)),0)+1 FROM sales_invoices WHERE invoice_number <> '' AND invoice_number NOT GLOB '*[^0-9]*'";

pub(crate) async fn next_invoice_number(pool: &Pool<Sqlite>) -> AppResult<i64> {
    Ok(sqlx::query_scalar(NEXT_INVOICE_NUMBER_SQL)
        .fetch_one(pool)
        .await?)
}

pub(crate) struct SaleTransaction<'a> {
    tx: Transaction<'a, Sqlite>,
}

#[derive(Debug)]
pub(crate) struct BatchSaleData {
    pub unit_price: f64,
    pub wholesale_price: Option<f64>,
    pub pack_size: i64,
    pub sell_by_loose_unit: i64,
    pub controlled_substance: i64,
    pub cost_price_at_batch: f64,
    pub quantity_in_stock: i64,
    pub loose_open_remaining: i64,
    pub expired: i64,
    pub held: i64,
}

#[derive(Debug)]
pub(crate) struct CustomerSaleData {
    pub current_balance: f64,
    pub wholesale: bool,
}

#[derive(Debug)]
pub(crate) struct SourceDocumentData {
    pub customer_id: Option<String>,
    pub kind: String,
    pub due_date: Option<String>,
}

impl<'a> SaleTransaction<'a> {
    pub(crate) async fn begin(pool: &'a Pool<Sqlite>) -> AppResult<Self> {
        Ok(Self {
            tx: pool.begin().await?,
        })
    }

    pub(crate) async fn open_shift(&mut self, cashier_id: &str) -> AppResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM cashier_shifts WHERE cashier_id = ? AND status = 'open'",
        )
        .bind(cashier_id)
        .fetch_optional(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn cashier_role(&mut self, cashier_id: &str) -> AppResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(cashier_id)
        .fetch_optional(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn customer(&mut self, id: &str) -> AppResult<Option<CustomerSaleData>> {
        let row = sqlx::query("SELECT current_balance, customer_type FROM customers WHERE id = ? AND is_active = 1 AND deleted_at IS NULL")
            .bind(id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| CustomerSaleData {
            current_balance: row.get("current_balance"),
            wholesale: row.get::<String, _>("customer_type") == "wholesale",
        }))
    }

    pub(crate) async fn ensure_unallocated_batch(
        &mut self,
        batch_id: &str,
        product_id: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO product_batches (id,product_id,batch_number,expiry_date,quantity_in_stock,cost_price_at_batch,received_date,created_at,updated_at) SELECT ?,id,'Unallocated stock','',0,cost_price,'',?,? FROM products WHERE id=? AND is_active=1 AND deleted_at IS NULL ON CONFLICT(id) DO NOTHING")
            .bind(batch_id).bind(timestamp).bind(timestamp).bind(product_id)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn batch_sale_data(
        &mut self,
        product_id: &str,
        batch_id: &str,
    ) -> AppResult<Option<BatchSaleData>> {
        let row = sqlx::query("SELECT p.unit_price, p.wholesale_price, p.pack_size, p.sell_by_loose_unit, p.controlled_substance, b.cost_price_at_batch, b.quantity_in_stock, b.loose_open_remaining, CASE WHEN b.id='unallocated-stock:'||p.id THEN 0 ELSE b.expiry_date < date('now', 'localtime') END AS expired, (SELECT COALESCE(SUM(h.quantity),0) FROM batch_holds h WHERE h.batch_id=b.id AND h.status='held') AS held FROM products p JOIN product_batches b ON b.product_id = p.id WHERE p.id = ? AND b.id = ? AND p.is_active = 1 AND p.deleted_at IS NULL")
            .bind(product_id).bind(batch_id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| BatchSaleData {
            unit_price: row.get("unit_price"),
            wholesale_price: row.get("wholesale_price"),
            pack_size: row.get("pack_size"),
            sell_by_loose_unit: row.get("sell_by_loose_unit"),
            controlled_substance: row.get("controlled_substance"),
            cost_price_at_batch: row.get("cost_price_at_batch"),
            quantity_in_stock: row.get("quantity_in_stock"),
            loose_open_remaining: row.get("loose_open_remaining"),
            expired: row.get("expired"),
            held: row.get("held"),
        }))
    }

    pub(crate) async fn first_available_batches(
        &mut self,
        product_id: &str,
    ) -> AppResult<Vec<(String, i64)>> {
        Ok(sqlx::query_as("SELECT id, quantity_in_stock FROM product_batches WHERE product_id = ? AND quantity_in_stock > 0 AND expiry_date >= date('now', 'localtime') ORDER BY expiry_date, id")
            .bind(product_id).fetch_all(&mut *self.tx).await?)
    }

    pub(crate) async fn tax_rate(&mut self) -> AppResult<f64> {
        let row = sqlx::query("SELECT tax_rate FROM app_settings LIMIT 1")
            .fetch_optional(&mut *self.tx)
            .await?;
        Ok(row.map(|row| row.get("tax_rate")).unwrap_or(0.0))
    }

    pub(crate) async fn next_invoice_number(&mut self) -> AppResult<i64> {
        Ok(sqlx::query_scalar(NEXT_INVOICE_NUMBER_SQL)
            .fetch_one(&mut *self.tx)
            .await?)
    }

    pub(crate) async fn add_customer_credit(
        &mut self,
        customer_id: &str,
        net_amount: f64,
        timestamp: &str,
        cents: i64,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE customers SET current_balance=ROUND(current_balance+?,2),updated_at=? WHERE id=? AND is_active=1 AND deleted_at IS NULL AND CAST(ROUND(current_balance*100) AS INTEGER)+?<=CAST(ROUND(credit_limit*100) AS INTEGER)")
            .bind(net_amount).bind(timestamp).bind(customer_id).bind(cents)
            .execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn insert_customer_ledger(
        &mut self,
        customer_id: &str,
        invoice_id: &str,
        cents: i64,
        cashier_id: &str,
        invoice_number: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO customer_ledger(id,customer_id,kind,source_id,amount_cents,occurred_at,recorded_by,description) VALUES(?,?,'credit_sale',?,?,?, ?,?)")
            .bind(Uuid::new_v4().to_string()).bind(customer_id).bind(invoice_id).bind(cents)
            .bind(chrono::Utc::now().to_rfc3339()).bind(cashier_id).bind(invoice_number)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_invoice(
        &mut self,
        invoice_id: &str,
        invoice_number: &str,
        customer_id: Option<&str>,
        cashier_id: &str,
        shift_id: &str,
        patient_name: Option<&str>,
        doctor_name: Option<&str>,
        prescription_note: Option<&str>,
        timestamp: &str,
        subtotal: f64,
        tax: f64,
        discount: f64,
        net: f64,
        payment_method: &str,
        notes: Option<&str>,
        received: f64,
        change: f64,
        previous_balance: f64,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO sales_invoices (id, invoice_number, customer_id, cashier_id, shift_id, patient_name, doctor_name, prescription_note, invoice_date, total_amount, tax_amount, discount_amount, net_amount, payment_method, notes, received_amount, change_amount, previous_balance, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'completed', ?, ?)")
            .bind(invoice_id).bind(invoice_number).bind(customer_id).bind(cashier_id).bind(shift_id)
            .bind(patient_name).bind(doctor_name).bind(prescription_note).bind(timestamp).bind(subtotal)
            .bind(tax).bind(discount).bind(net).bind(payment_method).bind(notes).bind(received).bind(change)
            .bind(previous_balance).bind(timestamp).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn source_document(
        &mut self,
        id: &str,
    ) -> AppResult<Option<SourceDocumentData>> {
        let row = sqlx::query("SELECT customer_id,kind,due_date FROM commercial_documents WHERE id=? AND status='open'")
            .bind(id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| SourceDocumentData {
            customer_id: row.get("customer_id"),
            kind: row.get("kind"),
            due_date: row.get("due_date"),
        }))
    }

    pub(crate) async fn source_lines(&mut self, id: &str) -> AppResult<Vec<(String, i64)>> {
        Ok(sqlx::query_as(
            "SELECT product_id,quantity FROM commercial_document_items WHERE document_id=?",
        )
        .bind(id)
        .fetch_all(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn convert_source(
        &mut self,
        id: &str,
        invoice_id: &str,
        timestamp: &str,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE commercial_documents SET status='converted',invoice_id=?,updated_at=? WHERE id=? AND status='open'")
            .bind(invoice_id).bind(timestamp).bind(id).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn update_stock(
        &mut self,
        batch_id: &str,
        units: i64,
        loose_remaining: i64,
        timestamp: &str,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE product_batches SET quantity_in_stock = quantity_in_stock - ?, loose_open_remaining = ?, updated_at = ? WHERE id = ? AND (expiry_date >= date('now', 'localtime') OR id='unallocated-stock:'||product_id)")
            .bind(units).bind(loose_remaining).bind(timestamp).bind(batch_id).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn insert_loose_break(
        &mut self,
        invoice_id: &str,
        product_id: &str,
        batch_id: &str,
        cashier_id: &str,
        strips: i64,
        pack_size: i64,
        units: i64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO loose_break_events (id, invoice_id, product_id, batch_id, cashier_id, strips_opened, pack_size, units_requested, recorded_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(invoice_id).bind(product_id).bind(batch_id).bind(cashier_id)
            .bind(strips).bind(pack_size).bind(units).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_sale_item(
        &mut self,
        invoice_id: &str,
        item: &super::dto::PricedItem,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO sales_invoice_items (id, invoice_id, product_id, batch_id, quantity, sale_quantity, is_loose_sale, unit_price, discount_percent, line_total, bonus_quantity, bonus_units, cost_price, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(invoice_id).bind(&item.product_id).bind(&item.batch_id)
            .bind(item.units).bind(item.sale_quantity).bind(if item.is_loose_sale { 1 } else { 0 })
            .bind(item.unit_price).bind(item.discount_percent).bind(item.line_total).bind(item.bonus_quantity)
            .bind(item.bonus_units).bind(item.cost_price).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_stock_movement(
        &mut self,
        invoice_id: &str,
        item: &super::dto::PricedItem,
        cashier_id: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO stock_movements (id, product_id, batch_id, movement_type, quantity, reference_type, reference_id, user_id, movement_date, created_at) VALUES (?, ?, ?, 'out', ?, 'sale', ?, ?, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(&item.product_id).bind(&item.batch_id).bind(-item.units)
            .bind(invoice_id).bind(cashier_id).bind(timestamp).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn update_invoice_snapshots(&mut self, invoice_id: &str) -> AppResult<()> {
        sqlx::query("UPDATE sales_invoices SET customer_name_snapshot=COALESCE((SELECT first_name||' '||last_name FROM customers WHERE id=customer_id),'Walk-in'),customer_phone_snapshot=(SELECT phone_number FROM customers WHERE id=customer_id),cashier_name_snapshot=(SELECT full_name FROM users WHERE id=cashier_id) WHERE id=?")
            .bind(invoice_id).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn update_item_snapshots(&mut self, invoice_id: &str) -> AppResult<()> {
        sqlx::query("UPDATE sales_invoice_items SET product_name_snapshot=(SELECT name FROM products WHERE id=product_id),batch_number_snapshot=(SELECT batch_number FROM product_batches WHERE id=batch_id),controlled_snapshot=COALESCE((SELECT controlled_substance FROM products WHERE id=product_id),0),drap_snapshot=(SELECT drap_registration_number FROM products WHERE id=product_id),regulatory_snapshot=1 WHERE invoice_id=?")
            .bind(invoice_id).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn controlled_item_count(&mut self, invoice_id: &str) -> AppResult<i64> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(*) FROM sales_invoice_items WHERE invoice_id=? AND controlled_snapshot=1",
        )
        .bind(invoice_id)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn insert_controlled_sale_audit(
        &mut self,
        invoice_id: &str,
        cashier_id: &str,
        timestamp: &str,
        invoice_number: &str,
        count: i64,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO audit_events(id,event_type,actor_id,occurred_at,entity_type,entity_id,reference,details) VALUES(?,'controlled_sale',?,?,'sales_invoice',?,?,?)")
            .bind(Uuid::new_v4().to_string()).bind(cashier_id).bind(timestamp).bind(invoice_id).bind(invoice_number)
            .bind(format!("{count} controlled sale lines; prescription evidence saved on invoice"))
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn commit(self) -> AppResult<()> {
        self.tx.commit().await?;
        Ok(())
    }
}
