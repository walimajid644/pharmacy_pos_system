use crate::error::AppResult;
use sqlx::{Pool, Row, Sqlite, Transaction};

pub(crate) struct VoidPrior {
    pub status: String,
    pub shift_id: Option<String>,
}
pub(crate) struct LedgerPeriod {
    pub account_id: String,
    pub entry_date: String,
}
pub(crate) struct ReconcilePrior {
    pub account_id: String,
    pub statement_date: String,
    pub balance: i64,
    pub reference: String,
    pub recorded_by: String,
}
pub(crate) struct ReconcileLedger {
    pub entry_key: String,
    pub amount_cents: i64,
    pub cleared: bool,
}

pub(crate) async fn begin(pool: &Pool<Sqlite>) -> AppResult<Transaction<'_, Sqlite>> {
    Ok(pool.begin().await?)
}
pub(crate) async fn commit(tx: Transaction<'_, Sqlite>) -> AppResult<()> {
    Ok(tx.commit().await?)
}

pub(crate) async fn void_prior(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    id: &str,
) -> AppResult<Option<VoidPrior>> {
    Ok(
        sqlx::query(&format!("SELECT status,shift_id FROM {table} WHERE id=?"))
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .map(|r| VoidPrior {
                status: r.get("status"),
                shift_id: r.get("shift_id"),
            }),
    )
}
pub(crate) async fn shift_is_open(tx: &mut Transaction<'_, Sqlite>, id: &str) -> AppResult<bool> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM cashier_shifts WHERE id=? AND status='open'",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?
        == 1)
}
pub(crate) async fn source_ledger_periods(
    tx: &mut Transaction<'_, Sqlite>,
    source: &str,
    id: &str,
) -> AppResult<Vec<LedgerPeriod>> {
    Ok(
        sqlx::query("SELECT account_id,entry_date FROM bank_ledger WHERE source=? AND source_id=?")
            .bind(source)
            .bind(id)
            .fetch_all(&mut **tx)
            .await?
            .into_iter()
            .map(|r| LedgerPeriod {
                account_id: r.get("account_id"),
                entry_date: r.get("entry_date"),
            })
            .collect(),
    )
}
pub(crate) async fn mark_void(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    id: &str,
    reason: &str,
    actor: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query(&format!("UPDATE {table} SET status='void',void_reason=?,voided_by=?,voided_at=? WHERE id=? AND status='posted'")).bind(reason).bind(actor).bind(now).bind(id).execute(&mut **tx).await?;
    Ok(())
}

pub(crate) async fn reconcile_prior(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<ReconcilePrior>> {
    Ok(sqlx::query("SELECT account_id,statement_date,statement_balance_cents,reference,recorded_by FROM bank_reconciliations WHERE id=?").bind(id).fetch_optional(&mut **tx).await?.map(|r| ReconcilePrior { account_id:r.get("account_id"), statement_date:r.get("statement_date"), balance:r.get("statement_balance_cents"), reference:r.get("reference"), recorded_by:r.get("recorded_by") }))
}
pub(crate) async fn reconciliation_keys(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT entry_key FROM bank_clearances WHERE reconciliation_id=? ORDER BY entry_key",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?)
}
pub(crate) async fn reconciliation_ledger(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
    day: &str,
) -> AppResult<Vec<ReconcileLedger>> {
    Ok(sqlx::query("SELECT l.entry_key,l.amount_cents,CASE WHEN l.source='opening' OR c.entry_key IS NOT NULL THEN 1 ELSE 0 END AS cleared FROM bank_ledger l LEFT JOIN bank_clearances c ON c.entry_key=l.entry_key WHERE l.account_id=? AND l.entry_date<=?").bind(account).bind(day).fetch_all(&mut **tx).await?.into_iter().map(|r| ReconcileLedger { entry_key:r.get("entry_key"), amount_cents:r.get("amount_cents"), cleared:r.get::<i64,_>("cleared")==1 }).collect())
}
pub(crate) async fn insert_reconciliation(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    account: &str,
    day: &str,
    balance: i64,
    book: i64,
    reference: &str,
    actor: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO bank_reconciliations(id,account_id,statement_date,statement_balance_cents,book_balance_cents,reference,recorded_by,created_at) VALUES(?,?,?,?,?,?,?,?)").bind(id).bind(account).bind(day).bind(balance).bind(book).bind(reference).bind(actor).bind(now).execute(&mut **tx).await?;
    Ok(())
}
pub(crate) async fn insert_clearance(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
    reconciliation: &str,
    account: &str,
    amount: i64,
) -> AppResult<()> {
    sqlx::query("INSERT INTO bank_clearances(entry_key,reconciliation_id,account_id,amount_cents) VALUES(?,?,?,?)").bind(key).bind(reconciliation).bind(account).bind(amount).execute(&mut **tx).await?;
    Ok(())
}
pub(crate) async fn insert_reconcile_audit(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    actor: &str,
    now: &str,
    account: &str,
    reference: &str,
    detail: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO audit_events VALUES(?,'bank_reconciled',?,?,'bank_account',?,?,?,0)")
        .bind(id)
        .bind(actor)
        .bind(now)
        .bind(account)
        .bind(reference)
        .bind(detail)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(crate) async fn unassigned_day(
    tx: &mut Transaction<'_, Sqlite>,
    source: &str,
    id: &str,
) -> AppResult<Option<String>> {
    Ok(
        sqlx::query_scalar(
            "SELECT entry_date FROM unassigned_bank_entries WHERE source=? AND id=?",
        )
        .bind(source)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?,
    )
}
pub(crate) async fn assigned_account(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    id: &str,
) -> AppResult<Option<String>> {
    Ok(
        sqlx::query_scalar(&format!("SELECT bank_account_id FROM {table} WHERE id=?"))
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .flatten(),
    )
}
pub(crate) async fn assign_voucher(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    account: &str,
    id: &str,
) -> AppResult<()> {
    sqlx::query(&format!("UPDATE {table} SET bank_account_id=? WHERE id=? AND bank_account_id IS NULL AND method='bank'")).bind(account).bind(id).execute(&mut **tx).await?;
    Ok(())
}
pub(crate) async fn insert_assignment_audit(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    actor: &str,
    now: &str,
    account: &str,
    voucher: &str,
    source: &str,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO audit_events VALUES(?,'bank_voucher_assigned',?,?,'bank_account',?,?,?,0)",
    )
    .bind(id)
    .bind(actor)
    .bind(now)
    .bind(account)
    .bind(voucher)
    .bind(source)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(crate) struct BankPrior {
    pub kind: String,
    pub account_id: String,
    pub to_account_id: Option<String>,
    pub amount_cents: i64,
    pub entry_date: String,
    pub reference: String,
    pub notes: String,
    pub has_shift: bool,
    pub recorded_by: String,
    pub status: String,
    pub number: String,
}

pub(crate) struct IncomePrior {
    pub head_id: String,
    pub description: String,
    pub amount_cents: i64,
    pub method: String,
    pub bank_account_id: Option<String>,
    pub entry_date: String,
    pub reference: String,
    pub recorded_by: String,
    pub status: String,
    pub number: String,
}

pub(crate) async fn bank_prior(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<BankPrior>> {
    Ok(sqlx::query("SELECT * FROM bank_transactions WHERE id=?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .map(|row| BankPrior {
            kind: row.get("kind"),
            account_id: row.get("account_id"),
            to_account_id: row.get("to_account_id"),
            amount_cents: row.get("amount_cents"),
            entry_date: row.get("entry_date"),
            reference: row.get("reference"),
            notes: row.get("notes"),
            has_shift: row.get::<Option<String>, _>("shift_id").is_some(),
            recorded_by: row.get("recorded_by"),
            status: row.get("status"),
            number: row.get("number"),
        }))
}

pub(crate) async fn insert_bank(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    number: &str,
    kind: &str,
    account: &str,
    target: Option<&str>,
    amount: i64,
    day: &str,
    reference: &str,
    notes: &str,
    shift: Option<&str>,
    actor: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO bank_transactions(id,number,kind,account_id,to_account_id,amount_cents,entry_date,reference,notes,shift_id,recorded_by,created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(id).bind(number).bind(kind).bind(account).bind(target).bind(amount).bind(day).bind(reference).bind(notes).bind(shift).bind(actor).bind(now).execute(&mut **tx).await?;
    Ok(())
}

pub(crate) async fn income_prior(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<IncomePrior>> {
    Ok(sqlx::query("SELECT * FROM income_entries WHERE id=?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .map(|row| IncomePrior {
            head_id: row.get("head_id"),
            description: row.get("description"),
            amount_cents: row.get("amount_cents"),
            method: row.get("method"),
            bank_account_id: row.get("bank_account_id"),
            entry_date: row.get("entry_date"),
            reference: row.get("reference"),
            recorded_by: row.get("recorded_by"),
            status: row.get("status"),
            number: row.get("number"),
        }))
}

pub(crate) async fn income_head(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT name FROM income_heads WHERE id=? AND is_active=1 AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?)
}

pub(crate) async fn open_shift(tx: &mut Transaction<'_, Sqlite>) -> AppResult<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM cashier_shifts WHERE status='open'")
            .fetch_optional(&mut **tx)
            .await?,
    )
}

pub(crate) async fn insert_income(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    number: &str,
    head_id: &str,
    head_name: &str,
    description: &str,
    amount: i64,
    method: &str,
    bank: Option<&str>,
    day: &str,
    reference: &str,
    shift: Option<&str>,
    actor: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO income_entries(id,number,head_id,head_name,description,amount_cents,method,bank_account_id,entry_date,reference,shift_id,recorded_by,created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(id).bind(number).bind(head_id).bind(head_name).bind(description).bind(amount).bind(method).bind(bank).bind(day).bind(reference).bind(shift).bind(actor).bind(now).execute(&mut **tx).await?;
    Ok(())
}

pub(crate) struct StatementData {
    pub accounts: Vec<serde_json::Map<String, serde_json::Value>>,
    pub entries: Vec<serde_json::Map<String, serde_json::Value>>,
    pub before_cents: i64,
    pub closing_cents: i64,
    pub cleared_cents: i64,
    pub unassigned: Vec<serde_json::Map<String, serde_json::Value>>,
    pub reconciliations: Vec<serde_json::Map<String, serde_json::Value>>,
}

pub(crate) async fn last_reconciled_date(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT MAX(statement_date) FROM bank_reconciliations WHERE account_id=?",
    )
    .bind(account)
    .fetch_one(&mut **tx)
    .await?)
}

pub(crate) async fn active_account(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
) -> AppResult<bool> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM bank_accounts WHERE id=? AND is_active=1 AND deleted_at IS NULL",
    )
    .bind(account)
    .fetch_one(&mut **tx)
    .await?
        == 1)
}

pub(crate) async fn opening_date(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT entry_date FROM opening_balances WHERE kind='bank' AND entity_id=?",
    )
    .bind(account)
    .fetch_optional(&mut **tx)
    .await?)
}

pub(crate) async fn statement_data(
    pool: &Pool<Sqlite>,
    account: &str,
    from: &str,
    to: &str,
) -> AppResult<StatementData> {
    let mut tx = pool.begin().await?;
    let accounts = crate::database_api::json_rows(sqlx::query("SELECT id,name,is_active FROM bank_accounts WHERE deleted_at IS NULL ORDER BY name COLLATE NOCASE").fetch_all(&mut *tx).await?).map_err(|e| crate::error::AppError::from_legacy(e))?;
    let entries = crate::database_api::json_rows(sqlx::query("SELECT l.*,CASE WHEN l.source='opening' OR c.entry_key IS NOT NULL THEN 1 ELSE 0 END AS cleared FROM bank_ledger l LEFT JOIN bank_clearances c ON c.entry_key=l.entry_key WHERE l.account_id=? AND l.entry_date>=? AND l.entry_date<=? ORDER BY l.entry_date,CASE WHEN l.source='opening' THEN 0 ELSE 1 END,l.entry_key LIMIT 2001").bind(account).bind(from).bind(to).fetch_all(&mut *tx).await?).map_err(|e| crate::error::AppError::from_legacy(e))?;
    let totals=sqlx::query("SELECT COALESCE(SUM(CASE WHEN entry_date<? THEN amount_cents ELSE 0 END),0) AS before_cents,COALESCE(SUM(amount_cents),0) AS closing_cents,COALESCE(SUM(CASE WHEN source='opening' OR EXISTS(SELECT 1 FROM bank_clearances c WHERE c.entry_key=l.entry_key) THEN amount_cents ELSE 0 END),0) AS cleared_cents FROM bank_ledger l WHERE l.account_id=? AND l.entry_date<=?").bind(from).bind(account).bind(to).fetch_one(&mut *tx).await?;
    let unassigned=crate::database_api::json_rows(sqlx::query("SELECT * FROM unassigned_bank_entries WHERE entry_date<=? ORDER BY entry_date,id LIMIT 201").bind(to).fetch_all(&mut *tx).await?).map_err(|e| crate::error::AppError::from_legacy(e))?;
    let reconciliations=crate::database_api::json_rows(sqlx::query("SELECT * FROM bank_reconciliations WHERE account_id=? ORDER BY statement_date DESC LIMIT 30").bind(account).fetch_all(&mut *tx).await?).map_err(|e| crate::error::AppError::from_legacy(e))?;
    let data = StatementData {
        accounts,
        entries,
        before_cents: totals.get("before_cents"),
        closing_cents: totals.get("closing_cents"),
        cleared_cents: totals.get("cleared_cents"),
        unassigned,
        reconciliations,
    };
    tx.commit().await?;
    Ok(data)
}
