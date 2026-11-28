use crate::error::{AppError, AppResult};
use crate::finance::dto::{CloseShiftRequest, ShiftSummary};
use crate::finance::shifts::repository::{self, ShiftTransaction};
use sqlx::{Pool, Sqlite};
use uuid::Uuid;

fn require_cashier(role: Option<&str>) -> AppResult<()> {
    if !matches!(role, Some("admin" | "manager" | "cashier")) {
        return Err(AppError::Forbidden(
            "This account cannot open a cash drawer".into(),
        ));
    }
    Ok(())
}

pub(crate) async fn open(pool: &Pool<Sqlite>, actor: &str, cents: i64) -> AppResult<String> {
    if !(0..=10_000_000_000).contains(&cents) {
        return Err(AppError::Validation(
            "Enter a valid opening cash amount".into(),
        ));
    }
    require_cashier(repository::role_from_pool(pool, actor).await?.as_deref())?;
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    repository::insert_open_shift(pool, &id, actor, cents, &now)
        .await
        .map_err(|_| AppError::Conflict("Close the current shift before opening another".into()))?;
    Ok(id)
}

pub(crate) async fn close(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: CloseShiftRequest,
) -> AppResult<ShiftSummary> {
    if request.counted_cash_cents < 0 || request.counted_cash_cents > 10_000_000_000 {
        return Err(AppError::Validation(
            "Enter a valid counted cash amount".into(),
        ));
    }
    let mut tx = ShiftTransaction::begin(pool).await?;
    let shift = tx
        .open_shift_data(&request.shift_id)
        .await?
        .ok_or_else(|| AppError::Conflict("Shift is no longer open".into()))?;
    if shift.cashier_id != actor {
        let role = tx.role(actor).await?;
        if !matches!(role.as_deref(), Some("admin" | "manager")) {
            return Err(AppError::Forbidden(
                "Only the cashier or a manager can close this shift".into(),
            ));
        }
    }
    let (sales, refunds, supplier, accounts, banks, income) =
        tx.cash_totals(&request.shift_id).await?;
    let expected =
        shift.opening_cash_cents + sales - refunds - supplier + accounts + banks + income;
    let variance = request.counted_cash_cents - expected;
    let now = chrono::Utc::now().to_rfc3339();
    if !tx
        .close(
            &request.shift_id,
            actor,
            request.counted_cash_cents,
            expected,
            variance,
            request.notes.as_deref(),
            &now,
        )
        .await?
    {
        return Err(AppError::Conflict("Shift is no longer open".into()));
    }
    tx.commit().await?;
    repository::get_shift(pool, &request.shift_id).await
}

pub(crate) async fn get_shift(pool: &Pool<Sqlite>, id: &str) -> AppResult<ShiftSummary> {
    repository::get_shift(pool, id).await
}

pub(crate) async fn current_shift(pool: &Pool<Sqlite>) -> AppResult<Option<ShiftSummary>> {
    match repository::current_open_shift(pool).await? {
        Some(id) => Ok(Some(repository::get_shift(pool, &id).await?)),
        None => Ok(None),
    }
}
