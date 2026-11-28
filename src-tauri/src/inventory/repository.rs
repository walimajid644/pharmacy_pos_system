//! SQL and transaction ownership for inventory submissions and approvals.
use crate::error::AppResult;
use sqlx::{Pool, Row, Sqlite, Transaction};

#[derive(Debug)]
pub(crate) struct BatchDetails {
    pub product_id: String,
    pub stock: i64,
    pub cost: f64,
}

#[derive(Debug)]
pub(crate) struct InvoiceDetails {
    pub net: f64,
    pub tax: f64,
    pub customer_id: Option<String>,
    pub payment_method: String,
}

#[derive(Debug)]
pub(crate) struct InvoiceLineDetails {
    pub product_id: String,
    pub batch_id: String,
    pub quantity: i64,
    pub line_total: f64,
}

#[derive(Debug)]
pub(crate) struct ReturnCreditDetails {
    pub method: String,
    pub amount: f64,
    pub customer_id: Option<String>,
}

pub(crate) struct InventoryTransaction<'a> {
    tx: Transaction<'a, Sqlite>,
}

impl<'a> InventoryTransaction<'a> {
    pub(crate) async fn begin(pool: &'a Pool<Sqlite>) -> AppResult<Self> {
        Ok(Self {
            tx: pool.begin().await?,
        })
    }

    pub(crate) async fn commit(self) -> AppResult<()> {
        self.tx.commit().await?;
        Ok(())
    }

    pub(crate) fn raw_mut(&mut self) -> &mut Transaction<'a, Sqlite> {
        &mut self.tx
    }

    pub(crate) async fn user_role(&mut self, id: &str) -> AppResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn batch_details(&mut self, id: &str) -> AppResult<Option<BatchDetails>> {
        let row = sqlx::query("SELECT pb.product_id, pb.quantity_in_stock, pb.cost_price_at_batch FROM product_batches pb JOIN products p ON p.id = pb.product_id WHERE pb.id = ? AND p.deleted_at IS NULL")
            .bind(id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| BatchDetails {
            product_id: row.get("product_id"),
            stock: row.get("quantity_in_stock"),
            cost: row.get("cost_price_at_batch"),
        }))
    }

    pub(crate) async fn insert_adjustment(
        &mut self,
        id: &str,
        number: &str,
        date: &str,
        kind: &str,
        reason: &str,
        notes: Option<&str>,
        total: f64,
        actor: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO stock_adjustments (id, adjustment_number, adjustment_date, adjustment_type, reason, reason_notes, total_value, status, created_by, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?, ?)")
            .bind(id).bind(number).bind(date).bind(kind).bind(reason).bind(notes).bind(total).bind(actor).bind(timestamp).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_adjustment_item(
        &mut self,
        id: &str,
        adjustment_id: &str,
        product_id: &str,
        batch_id: &str,
        quantity: i64,
        cost: f64,
        value: f64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO stock_adjustment_items (id, adjustment_id, product_id, batch_id, quantity_adjusted, unit_cost, line_value, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(id).bind(adjustment_id).bind(product_id).bind(batch_id).bind(quantity).bind(cost).bind(value).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn invoice_details(&mut self, id: &str) -> AppResult<Option<InvoiceDetails>> {
        let row = sqlx::query("SELECT net_amount, tax_amount, customer_id, payment_method FROM sales_invoices WHERE id = ? AND status = 'completed'")
            .bind(id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| InvoiceDetails {
            net: row.get("net_amount"),
            tax: row.get("tax_amount"),
            customer_id: row.get("customer_id"),
            payment_method: row.get("payment_method"),
        }))
    }

    pub(crate) async fn invoice_line_total(&mut self, id: &str) -> AppResult<f64> {
        Ok(sqlx::query_scalar(
            "SELECT COALESCE(SUM(line_total), 0) FROM sales_invoice_items WHERE invoice_id = ?",
        )
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn prior_return_subtotal(&mut self, invoice_id: &str) -> AppResult<f64> {
        Ok(sqlx::query_scalar("SELECT COALESCE(SUM(sii.line_total * sri.quantity_returned / sii.quantity), 0.0) FROM sales_return_items sri JOIN sales_returns sr ON sr.id = sri.return_id JOIN sales_invoice_items sii ON sii.id = sri.invoice_item_id WHERE sii.invoice_id = ? AND sr.status != 'rejected'")
            .bind(invoice_id).fetch_one(&mut *self.tx).await?)
    }

    pub(crate) async fn invoice_line(
        &mut self,
        line_id: &str,
        invoice_id: &str,
    ) -> AppResult<Option<InvoiceLineDetails>> {
        let row = sqlx::query("SELECT product_id, batch_id, quantity, line_total FROM sales_invoice_items WHERE id = ? AND invoice_id = ?")
            .bind(line_id).bind(invoice_id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| InvoiceLineDetails {
            product_id: row.get("product_id"),
            batch_id: row.get("batch_id"),
            quantity: row.get("quantity"),
            line_total: row.get("line_total"),
        }))
    }

    pub(crate) async fn returned_quantity(&mut self, line_id: &str) -> AppResult<i64> {
        Ok(sqlx::query_scalar("SELECT COALESCE(SUM(sri.quantity_returned), 0) FROM sales_return_items sri JOIN sales_returns sr ON sr.id = sri.return_id WHERE sri.invoice_item_id = ? AND sr.status != 'rejected'")
            .bind(line_id).fetch_one(&mut *self.tx).await?)
    }

    pub(crate) async fn insert_return(
        &mut self,
        id: &str,
        number: &str,
        invoice_id: &str,
        date: &str,
        reason: &str,
        notes: Option<&str>,
        subtotal: f64,
        tax: f64,
        refund: f64,
        method: &str,
        actor: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO sales_returns (id, return_number, original_invoice_id, return_date, return_reason, reason_notes, subtotal, tax_amount, refund_amount, refund_method, status, processed_by, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?, ?)")
            .bind(id).bind(number).bind(invoice_id).bind(date).bind(reason).bind(notes).bind(subtotal).bind(tax).bind(refund).bind(method).bind(actor).bind(timestamp).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_return_item(
        &mut self,
        id: &str,
        return_id: &str,
        invoice_item_id: &str,
        product_id: &str,
        batch_id: &str,
        quantity: i64,
        unit_price: f64,
        total: f64,
        restock: bool,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO sales_return_items (id, return_id, invoice_item_id, product_id, batch_id, quantity_returned, unit_price, line_total, restock, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(id).bind(return_id).bind(invoice_item_id).bind(product_id).bind(batch_id).bind(quantity).bind(unit_price).bind(total).bind(restock).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn update_adjustment_decision(
        &mut self,
        id: &str,
        action: &str,
        actor: &str,
        timestamp: &str,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE stock_adjustments SET status = ?, approved_by = ?, approved_at = ?, updated_at = ? WHERE id = ? AND status = 'pending'")
            .bind(action).bind(actor).bind(timestamp).bind(timestamp).bind(id).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn approved_return_method(&mut self, id: &str) -> AppResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT refund_method FROM sales_returns WHERE id = ? AND status = 'approved'",
        )
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?)
    }

    pub(crate) async fn open_shift(&mut self) -> AppResult<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT id FROM cashier_shifts WHERE status = 'open' LIMIT 1")
                .fetch_optional(&mut *self.tx)
                .await?,
        )
    }

    pub(crate) async fn update_return_status(
        &mut self,
        id: &str,
        action: &str,
        actor: &str,
        timestamp: &str,
        reference: &str,
        shift_id: Option<&str>,
        prior: &str,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE sales_returns SET status = ?, approved_by = COALESCE(approved_by, ?), approved_at = COALESCE(approved_at, ?), refunded_by = CASE WHEN ? = 'refunded' THEN ? ELSE refunded_by END, refund_reference = CASE WHEN ? = 'refunded' THEN ? ELSE refund_reference END, refund_shift_id = COALESCE(?, refund_shift_id), updated_at = ? WHERE id = ? AND status = ?")
            .bind(action).bind(actor).bind(timestamp).bind(action).bind(actor).bind(action).bind(reference).bind(shift_id).bind(timestamp).bind(id).bind(prior)
            .execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn return_credit_details(
        &mut self,
        id: &str,
    ) -> AppResult<ReturnCreditDetails> {
        let row = sqlx::query("SELECT r.refund_method,r.refund_amount,i.customer_id FROM sales_returns r JOIN sales_invoices i ON i.id=r.original_invoice_id WHERE r.id=?")
            .bind(id).fetch_one(&mut *self.tx).await?;
        Ok(ReturnCreditDetails {
            method: row.get("refund_method"),
            amount: row.get("refund_amount"),
            customer_id: row.get("customer_id"),
        })
    }

    pub(crate) async fn decrement_customer_balance(
        &mut self,
        id: &str,
        cents: i64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE customers SET current_balance=ROUND(current_balance-?/100.0,2),updated_at=? WHERE id=?")
            .bind(cents).bind(timestamp).bind(id).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn active_product_exists(&mut self, id: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM products WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await?
            == 1)
    }

    pub(crate) async fn insert_batch(
        &mut self,
        id: &str,
        product_id: &str,
        number: &str,
        expiry: &str,
        quantity: i64,
        cost: f64,
        received: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO product_batches (id, product_id, batch_number, expiry_date, quantity_in_stock, cost_price_at_batch, received_date, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(id).bind(product_id).bind(number).bind(expiry).bind(quantity).bind(cost).bind(received).bind(timestamp).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_purchase_movement(
        &mut self,
        id: &str,
        product_id: &str,
        batch_id: &str,
        quantity: i64,
        actor: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO stock_movements (id, product_id, batch_id, movement_type, quantity, reference_type, user_id, movement_date, created_at) VALUES (?, ?, ?, 'in', ?, 'purchase', ?, ?, ?)")
            .bind(id).bind(product_id).bind(batch_id).bind(quantity).bind(actor).bind(timestamp).bind(timestamp)
            .execute(&mut *self.tx).await?;
        Ok(())
    }
}
