//! Compatibility exports for banking callers outside the finance feature module.
use crate::error::AppResult;
pub(crate) use crate::finance::dto::{BankRequest, IncomeRequest, ReconcileRequest};
use serde_json::Value;
use sqlx::{Pool, Sqlite, Transaction};

pub(crate) fn date(value: &str) -> Result<(), String> {
    crate::finance::banking::service::date(value)
}

pub(crate) async fn period_open(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
    day: &str,
) -> Result<(), String> {
    crate::finance::banking::service::period_open(tx, account, day).await
}

pub(crate) async fn require_bank(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
    day: &str,
) -> Result<(), String> {
    crate::finance::banking::service::require_bank(tx, account, day).await
}

pub(crate) async fn record_bank(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: BankRequest,
) -> Result<String, String> {
    crate::finance::banking::service::record_bank(pool, actor, request).await
}

pub(crate) async fn record_income(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: IncomeRequest,
) -> Result<String, String> {
    crate::finance::banking::service::record_income(pool, actor, request).await
}

pub(crate) async fn void_posting(
    pool: &Pool<Sqlite>,
    actor: &str,
    source: &str,
    id: &str,
    reason: &str,
) -> Result<(), String> {
    crate::finance::banking::service::void_posting(pool, actor, source, id, reason).await
}

pub(crate) async fn statement(
    pool: &Pool<Sqlite>,
    actor: &str,
    account: &str,
    from: &str,
    to: &str,
) -> AppResult<Value> {
    crate::finance::banking::service::statement(pool, actor, account, from, to).await
}

pub(crate) async fn reconcile(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: ReconcileRequest,
) -> Result<(), String> {
    crate::finance::banking::service::reconcile(pool, actor, request).await
}

pub(crate) async fn assign(
    pool: &Pool<Sqlite>,
    actor: &str,
    source: &str,
    id: &str,
    account: &str,
) -> Result<(), String> {
    crate::finance::banking::service::assign(pool, actor, source, id, account).await
}

#[cfg(test)]
#[path = "banking_tests.rs"]
mod tests;
