use crate::error::{AppError, AppResult};
use crate::finance::banking::repository;
use crate::finance::dto::{BankRequest, IncomeRequest, ReconcileRequest};
use serde_json::{json, Value};
use sqlx::{Pool, Sqlite, Transaction};
use uuid::Uuid;

async fn finance(pool: &Pool<Sqlite>, actor: &str) -> Result<(), String> {
    crate::credit::require_role(pool, actor, &["admin", "manager", "accountant"])
        .await
        .map(|_| ())
}
pub(crate) fn date(value: &str) -> Result<(), String> {
    let d =
        chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| "Enter a valid date")?;
    if d.to_string() != value || d > chrono::Local::now().date_naive() {
        return Err("Enter a date no later than today".into());
    }
    Ok(())
}
pub(crate) async fn period_open(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
    day: &str,
) -> Result<(), String> {
    let closed = repository::last_reconciled_date(tx, account)
        .await
        .map_err(|e| e.to_string())?;
    if closed.as_deref().is_some_and(|last| day <= last) {
        return Err(
            "This bank period is reconciled. Record a correction in the current period".into(),
        );
    }
    Ok(())
}
pub(crate) async fn require_bank(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
    day: &str,
) -> Result<(), String> {
    if !repository::active_account(tx, account)
        .await
        .map_err(|e| e.to_string())?
    {
        return Err("Choose an active bank account".into());
    }
    period_open(tx, account, day).await?;
    let opening = repository::opening_date(tx, account)
        .await
        .map_err(|e| e.to_string())?;
    if opening.as_deref().is_some_and(|start| day < start) {
        return Err("Bank entries cannot predate the opening balance".into());
    }
    Ok(())
}
fn details(cents: i64, reference: &str, notes: &str) -> Result<(), String> {
    if !(1..=10_000_000_000).contains(&cents)
        || reference.trim().is_empty()
        || reference.chars().count() > 100
        || notes.chars().count() > 500
        || reference.chars().any(char::is_control)
    {
        return Err("Enter a positive amount, a reference (up to 100 characters), and notes up to 500 characters".into());
    }
    Ok(())
}

pub(crate) async fn record_bank(
    pool: &Pool<Sqlite>,
    actor: &str,
    r: BankRequest,
) -> Result<String, String> {
    finance(pool, actor).await?;
    date(&r.entry_date)?;
    details(r.amount_cents, &r.reference, &r.notes)?;
    let request_uuid =
        Uuid::parse_str(&r.request_id).map_err(|_| "Invalid transaction request identifier")?;
    if !matches!(r.kind.as_str(), "deposit" | "withdrawal" | "transfer")
        || (r.kind == "transfer"
            && (r.to_account_id.is_none()
                || r.to_account_id.as_deref() == Some(&r.account_id)
                || r.cash_drawer))
        || (r.kind != "transfer" && r.to_account_id.is_some())
    {
        return Err("Choose valid accounts and a movement type".into());
    }
    let mut tx = repository::begin(pool).await.map_err(|e| e.to_string())?;
    if let Some(old) = repository::bank_prior(&mut tx, &r.request_id)
        .await
        .map_err(|e| e.to_string())?
    {
        if old.kind == r.kind
            && old.account_id == r.account_id
            && old.to_account_id == r.to_account_id
            && old.amount_cents == r.amount_cents
            && old.entry_date == r.entry_date
            && old.reference == r.reference.trim()
            && old.notes == r.notes.trim()
            && old.has_shift == r.cash_drawer
            && old.recorded_by == actor
            && old.status == "posted"
        {
            return Ok(old.number);
        }
        return Err("This bank request was already used. Refresh before trying again".into());
    }
    require_bank(&mut tx, &r.account_id, &r.entry_date).await?;
    if let Some(target) = &r.to_account_id {
        require_bank(&mut tx, target, &r.entry_date).await?;
    }
    let shift: Option<String> = if r.cash_drawer {
        Some(
            repository::open_shift(&mut tx)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("Open a cash drawer before moving drawer cash")?,
        )
    } else {
        None
    };
    let number = format!(
        "BT-{}",
        request_uuid.simple().to_string()[..12].to_uppercase()
    );
    repository::insert_bank(
        &mut tx,
        &r.request_id,
        &number,
        &r.kind,
        &r.account_id,
        r.to_account_id.as_deref(),
        r.amount_cents,
        &r.entry_date,
        r.reference.trim(),
        r.notes.trim(),
        shift.as_deref(),
        actor,
        &chrono::Utc::now().to_rfc3339(),
    )
    .await
    .map_err(|e| e.to_string())?;
    repository::commit(tx).await.map_err(|e| e.to_string())?;
    Ok(number)
}

pub(crate) async fn record_income(
    pool: &Pool<Sqlite>,
    actor: &str,
    r: IncomeRequest,
) -> Result<String, String> {
    finance(pool, actor).await?;
    date(&r.entry_date)?;
    details(r.amount_cents, &r.reference, &r.description)?;
    let request_uuid =
        Uuid::parse_str(&r.request_id).map_err(|_| "Invalid income request identifier")?;
    if r.description.trim().is_empty()
        || !matches!(r.method.as_str(), "cash" | "bank" | "mobile")
        || (r.method == "bank") != r.bank_account_id.is_some()
    {
        return Err(
            "Enter an income description, method and the bank account for bank income".into(),
        );
    }
    let mut tx = repository::begin(pool).await.map_err(|e| e.to_string())?;
    if let Some(old) = repository::income_prior(&mut tx, &r.request_id)
        .await
        .map_err(|e| e.to_string())?
    {
        if old.head_id == r.head_id
            && old.description == r.description.trim()
            && old.amount_cents == r.amount_cents
            && old.method == r.method
            && old.bank_account_id == r.bank_account_id
            && old.entry_date == r.entry_date
            && old.reference == r.reference.trim()
            && old.recorded_by == actor
            && old.status == "posted"
        {
            return Ok(old.number);
        }
        return Err("This income request was already used. Refresh before trying again".into());
    }
    let head: String = repository::income_head(&mut tx, &r.head_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Choose an active income head")?;
    if let Some(bank) = &r.bank_account_id {
        require_bank(&mut tx, bank, &r.entry_date).await?;
    }
    let shift: Option<String> = if r.method == "cash" {
        Some(
            repository::open_shift(&mut tx)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("Open a cash drawer before recording cash income")?,
        )
    } else {
        None
    };
    let number = format!(
        "IN-{}",
        request_uuid.simple().to_string()[..12].to_uppercase()
    );
    repository::insert_income(
        &mut tx,
        &r.request_id,
        &number,
        &r.head_id,
        &head,
        r.description.trim(),
        r.amount_cents,
        &r.method,
        r.bank_account_id.as_deref(),
        &r.entry_date,
        r.reference.trim(),
        shift.as_deref(),
        actor,
        &chrono::Utc::now().to_rfc3339(),
    )
    .await
    .map_err(|e| e.to_string())?;
    repository::commit(tx).await.map_err(|e| e.to_string())?;
    Ok(number)
}
pub(crate) async fn void_posting(
    pool: &Pool<Sqlite>,
    actor: &str,
    source: &str,
    id: &str,
    reason: &str,
) -> Result<(), String> {
    finance(pool, actor).await?;
    if reason.trim().is_empty() || reason.chars().count() > 500 {
        return Err("Enter a void reason up to 500 characters".into());
    }
    let table = match source {
        "bank" => "bank_transactions",
        "income" => "income_entries",
        _ => return Err("Open the original voucher to void this entry".into()),
    };
    let mut tx = repository::begin(pool).await.map_err(|e| e.to_string())?;
    let old = repository::void_prior(&mut tx, table, id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("Entry was not found")?;
    if old.status == "void" {
        return Ok(());
    }
    if let Some(shift) = old.shift_id {
        if !repository::shift_is_open(&mut tx, &shift)
            .await
            .map_err(|e| e.to_string())?
        {
            return Err("The drawer is closed. Record a correction in the current period".into());
        }
    }
    let banks = repository::source_ledger_periods(&mut tx, source, id)
        .await
        .map_err(|e| e.to_string())?;
    for row in banks {
        period_open(&mut tx, &row.account_id, &row.entry_date).await?;
    }
    repository::mark_void(
        &mut tx,
        table,
        id,
        reason.trim(),
        actor,
        &chrono::Utc::now().to_rfc3339(),
    )
    .await
    .map_err(|_| "Reconciled entries cannot be voided")?;
    repository::commit(tx).await.map_err(|e| e.to_string())?;
    Ok(())
}
pub(crate) async fn statement(
    pool: &Pool<Sqlite>,
    actor: &str,
    account: &str,
    from: &str,
    to: &str,
) -> AppResult<Value> {
    finance(pool, actor).await.map_err(AppError::from_legacy)?;
    date(to).map_err(AppError::Validation)?;
    if !from.is_empty() {
        date(from).map_err(AppError::Validation)?;
        if from > to {
            return Err(AppError::Validation(
                "From date must be no later than to date".into(),
            ));
        }
    }
    let data = repository::statement_data(pool, account, from, to).await?;
    Ok(
        json!({"accounts":data.accounts,"entries":data.entries.iter().take(2000).collect::<Vec<_>>(),"truncated":data.entries.len()>2000,"beforeCents":data.before_cents,"closingCents":data.closing_cents,"clearedCents":data.cleared_cents,"unassigned":data.unassigned.iter().take(200).collect::<Vec<_>>(),"unassignedTruncated":data.unassigned.len()>200,"reconciliations":data.reconciliations}),
    )
}

pub(crate) async fn reconcile(
    pool: &Pool<Sqlite>,
    actor: &str,
    r: ReconcileRequest,
) -> Result<(), String> {
    finance(pool, actor).await?;
    date(&r.statement_date)?;
    Uuid::parse_str(&r.request_id).map_err(|_| "Invalid reconciliation request identifier")?;
    if r.reference.trim().is_empty()
        || r.reference.chars().count() > 100
        || r.entry_keys.len() > 5000
        || !(-1_000_000_000_000..=1_000_000_000_000).contains(&r.statement_balance_cents)
    {
        return Err("Check statement reference, balance and selected entries".into());
    }
    let mut keys = r.entry_keys.clone();
    keys.sort();
    keys.dedup();
    if keys.len() != r.entry_keys.len() {
        return Err("An entry was selected more than once".into());
    }
    let mut tx = repository::begin(pool).await.map_err(|e| e.to_string())?;
    if let Some(old) = repository::reconcile_prior(&mut tx, &r.request_id)
        .await
        .map_err(|e| e.to_string())?
    {
        let saved = repository::reconciliation_keys(&mut tx, &r.request_id)
            .await
            .map_err(|e| e.to_string())?;
        if old.account_id == r.account_id
            && old.statement_date == r.statement_date
            && old.balance == r.statement_balance_cents
            && old.reference == r.reference.trim()
            && old.recorded_by == actor
            && saved == keys
        {
            return Ok(());
        }
        return Err("This reconciliation request was already used".into());
    }
    require_bank(&mut tx, &r.account_id, &r.statement_date).await?;
    let rows = repository::reconciliation_ledger(&mut tx, &r.account_id, &r.statement_date)
        .await
        .map_err(|e| e.to_string())?;
    let mut cleared = 0i64;
    let mut book = 0i64;
    let mut found = 0usize;
    for row in &rows {
        let amount = row.amount_cents;
        book += amount;
        let is_cleared = row.cleared;
        let selected = keys.binary_search(&row.entry_key).is_ok();
        if selected {
            if is_cleared {
                return Err("An entry is already cleared. Refresh the statement".into());
            }
            found += 1;
        }
        if is_cleared || selected {
            cleared += amount;
        }
    }
    if found != keys.len() {
        return Err("A selected entry changed or is outside this account/date. Refresh".into());
    }
    if cleared != r.statement_balance_cents {
        return Err(format!(
            "Statement difference is Rs {:.2}. Check the balance and cleared entries",
            (r.statement_balance_cents - cleared) as f64 / 100.0
        ));
    }
    let now = chrono::Utc::now().to_rfc3339();
    repository::insert_reconciliation(
        &mut tx,
        &r.request_id,
        &r.account_id,
        &r.statement_date,
        r.statement_balance_cents,
        book,
        r.reference.trim(),
        actor,
        &now,
    )
    .await
    .map_err(|e| e.to_string())?;
    for row in rows {
        let key = row.entry_key;
        if keys.binary_search(&key).is_ok() {
            repository::insert_clearance(
                &mut tx,
                &key,
                &r.request_id,
                &r.account_id,
                row.amount_cents,
            )
            .await
            .map_err(|e| e.to_string())?;
        }
    }
    repository::insert_reconcile_audit(
        &mut tx,
        &Uuid::new_v4().to_string(),
        actor,
        &now,
        &r.account_id,
        r.reference.trim(),
        &format!(
            "As of {}; statement cents={}; book cents={book}",
            r.statement_date, r.statement_balance_cents
        ),
    )
    .await
    .map_err(|e| e.to_string())?;
    repository::commit(tx).await.map_err(|e| e.to_string())?;
    Ok(())
}
pub(crate) async fn assign(
    pool: &Pool<Sqlite>,
    actor: &str,
    source: &str,
    id: &str,
    account: &str,
) -> Result<(), String> {
    finance(pool, actor).await?;
    let table = match source {
        "account" => "account_entries",
        "supplier" => "supplier_payments",
        "supplier_opening" => "supplier_opening_payments",
        _ => return Err("Invalid bank voucher source".into()),
    };
    let mut tx = repository::begin(pool).await.map_err(|e| e.to_string())?;
    let day = repository::unassigned_day(&mut tx, source, id)
        .await
        .map_err(|e| e.to_string())?;
    let Some(day) = day else {
        let assigned = repository::assigned_account(&mut tx, table, id)
            .await
            .map_err(|e| e.to_string())?;
        if assigned.as_deref() == Some(account) {
            return Ok(());
        }
        return Err("This voucher is already assigned or unavailable".into());
    };
    require_bank(&mut tx, account, &day).await?;
    repository::assign_voucher(&mut tx, table, account, id)
        .await
        .map_err(|e| e.to_string())?;
    repository::insert_assignment_audit(
        &mut tx,
        &Uuid::new_v4().to_string(),
        actor,
        &chrono::Utc::now().to_rfc3339(),
        account,
        id,
        source,
    )
    .await
    .map_err(|e| e.to_string())?;
    repository::commit(tx).await.map_err(|e| e.to_string())?;
    Ok(())
}
