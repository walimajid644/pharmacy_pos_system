//! Temporary compatibility module for Rust callers that use `sales::record_sale`.
use super::dto::{CheckoutReceipt, CheckoutRequest};
#[cfg(test)]
use crate::sales::repository::NEXT_INVOICE_NUMBER_SQL;
use sqlx::{Pool, Sqlite};

pub(crate) async fn record_sale(
    pool: &Pool<Sqlite>,
    request: CheckoutRequest,
) -> Result<CheckoutReceipt, String> {
    super::service::checkout(pool, request)
        .await
        .map_err(|error| match error {
            crate::error::AppError::Database(source) => source.to_string(),
            other => other.frontend_message(),
        })
}

#[cfg(test)]
#[path = "sales/tests.rs"]
mod tests;
