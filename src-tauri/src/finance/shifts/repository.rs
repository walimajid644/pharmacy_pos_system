use crate::error::AppResult;
use crate::finance::dto::ShiftSummary;
use sqlx::{Pool, Row, Sqlite, Transaction};

pub(crate) struct ShiftTransaction<'a> {
    tx: Transaction<'a, Sqlite>,
}

#[derive(Debug)]
pub(crate) struct OpenShiftData {
    pub cashier_id: String,
    pub opening_cash_cents: i64,
}

impl<'a> ShiftTransaction<'a> {
    pub(crate) async fn begin(pool: &'a Pool<Sqlite>) -> AppResult<Self> {
        Ok(Self {
            tx: pool.begin().await?,
        })
    }
    pub(crate) async fn commit(self) -> AppResult<()> {
        self.tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn role(&mut self, actor: &str) -> AppResult<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
        )
        .bind(actor)
        .fetch_optional(&mut *self.tx)
        .await?)
    }
    pub(crate) async fn open_shift_data(&mut self, id: &str) -> AppResult<Option<OpenShiftData>> {
        let row = sqlx::query("SELECT cashier_id, opening_cash_cents FROM cashier_shifts WHERE id = ? AND status = 'open'").bind(id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| OpenShiftData {
            cashier_id: row.get("cashier_id"),
            opening_cash_cents: row.get("opening_cash_cents"),
        }))
    }
    pub(crate) async fn cash_totals(
        &mut self,
        id: &str,
    ) -> AppResult<(i64, i64, i64, i64, i64, i64)> {
        let sales = sqlx::query_scalar("SELECT COALESCE(SUM(CAST(ROUND(net_amount * 100) AS INTEGER)), 0) FROM sales_invoices WHERE shift_id = ? AND status = 'completed' AND payment_method = 'cash'").bind(id).fetch_one(&mut *self.tx).await?;
        let refunds = sqlx::query_scalar("SELECT COALESCE(SUM(CAST(ROUND(refund_amount * 100) AS INTEGER)), 0) FROM sales_returns WHERE refund_shift_id = ? AND status = 'refunded' AND refund_method = 'cash'").bind(id).fetch_one(&mut *self.tx).await?;
        let suppliers = sqlx::query_scalar("SELECT COALESCE(SUM(amount_cents), 0) FROM (SELECT amount_cents,shift_id,method FROM supplier_payments UNION ALL SELECT amount_cents,shift_id,method FROM supplier_opening_payments) WHERE shift_id = ? AND method = 'cash'").bind(id).fetch_one(&mut *self.tx).await?;
        let accounts = sqlx::query_scalar("SELECT COALESCE(SUM(CASE WHEN kind='receipt' THEN amount_cents ELSE -amount_cents END),0) FROM account_entries WHERE shift_id=? AND method='cash' AND status='posted'").bind(id).fetch_one(&mut *self.tx).await?;
        let banks = sqlx::query_scalar("SELECT COALESCE(SUM(CASE WHEN kind='deposit' THEN -amount_cents ELSE amount_cents END),0) FROM bank_transactions WHERE shift_id=? AND status='posted'").bind(id).fetch_one(&mut *self.tx).await?;
        let income = sqlx::query_scalar("SELECT COALESCE(SUM(amount_cents),0) FROM income_entries WHERE shift_id=? AND method='cash' AND status='posted'").bind(id).fetch_one(&mut *self.tx).await?;
        Ok((sales, refunds, suppliers, accounts, banks, income))
    }
    pub(crate) async fn close(
        &mut self,
        id: &str,
        actor: &str,
        counted: i64,
        expected: i64,
        variance: i64,
        notes: Option<&str>,
        timestamp: &str,
    ) -> AppResult<bool> {
        let changed = sqlx::query("UPDATE cashier_shifts SET status = 'closed', closed_at = ?, closed_by = ?, counted_cash_cents = ?, expected_cash_cents = ?, variance_cents = ?, notes = ? WHERE id = ? AND status = 'open'")
            .bind(timestamp).bind(actor).bind(counted).bind(expected).bind(variance).bind(notes).bind(id).execute(&mut *self.tx).await?;
        Ok(changed.rows_affected() == 1)
    }
}

pub(crate) async fn insert_open_shift(
    pool: &Pool<Sqlite>,
    id: &str,
    actor: &str,
    cents: i64,
    timestamp: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO cashier_shifts (id, cashier_id, opened_at, opening_cash_cents, status) VALUES (?, ?, ?, ?, 'open')").bind(id).bind(actor).bind(timestamp).bind(cents).execute(pool).await?;
    Ok(())
}
pub(crate) async fn get_shift(pool: &Pool<Sqlite>, id: &str) -> AppResult<ShiftSummary> {
    let row = sqlx::query("SELECT sh.*, u.full_name AS cashier_name FROM cashier_shifts sh JOIN users u ON u.id = sh.cashier_id WHERE sh.id = ?").bind(id).fetch_one(pool).await?;
    Ok(ShiftSummary {
        id: row.get("id"),
        cashier_id: row.get("cashier_id"),
        cashier_name: row.get("cashier_name"),
        opened_at: row.get("opened_at"),
        opening_cash_cents: row.get("opening_cash_cents"),
        closed_at: row.get("closed_at"),
        counted_cash_cents: row.get("counted_cash_cents"),
        expected_cash_cents: row.get("expected_cash_cents"),
        variance_cents: row.get("variance_cents"),
        status: row.get("status"),
    })
}
pub(crate) async fn current_open_shift(pool: &Pool<Sqlite>) -> AppResult<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM cashier_shifts WHERE status = 'open' LIMIT 1")
            .fetch_optional(pool)
            .await?,
    )
}
pub(crate) async fn role_from_pool(pool: &Pool<Sqlite>, actor: &str) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT role FROM users WHERE id = ? AND is_active = 1 AND deleted_at IS NULL",
    )
    .bind(actor)
    .fetch_optional(pool)
    .await?)
}
