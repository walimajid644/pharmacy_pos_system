pub mod commands;
pub mod dto;
pub mod repository;
pub mod service;

use crate::supplier_ledger::dto::{PaymentReceipt, PaymentRequest};
use sqlx::{Pool, Sqlite};

/// Legacy Rust callers still use this string-error adapter while migrating to the service.
pub(crate) async fn record(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: PaymentRequest,
) -> Result<PaymentReceipt, String> {
    service::record(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
