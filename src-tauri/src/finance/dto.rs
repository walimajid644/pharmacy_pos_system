//! Request and response types for bank, shift, and catalog register operations.
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BankRequest {
    pub(crate) request_id: String,
    pub(crate) kind: String,
    pub(crate) account_id: String,
    pub(crate) to_account_id: Option<String>,
    pub(crate) amount_cents: i64,
    pub(crate) entry_date: String,
    pub(crate) reference: String,
    pub(crate) notes: String,
    pub(crate) cash_drawer: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IncomeRequest {
    pub(crate) request_id: String,
    pub(crate) head_id: String,
    pub(crate) description: String,
    pub(crate) amount_cents: i64,
    pub(crate) method: String,
    pub(crate) bank_account_id: Option<String>,
    pub(crate) entry_date: String,
    pub(crate) reference: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconcileRequest {
    pub(crate) request_id: String,
    pub(crate) account_id: String,
    pub(crate) statement_date: String,
    pub(crate) statement_balance_cents: i64,
    pub(crate) reference: String,
    pub(crate) entry_keys: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenShiftRequest {
    pub(crate) opening_cash_cents: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseShiftRequest {
    pub(crate) shift_id: String,
    pub(crate) counted_cash_cents: i64,
    pub(crate) notes: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShiftSummary {
    pub(crate) id: String,
    pub(crate) cashier_id: String,
    pub(crate) cashier_name: String,
    pub(crate) opened_at: String,
    pub(crate) opening_cash_cents: i64,
    pub(crate) closed_at: Option<String>,
    pub(crate) counted_cash_cents: Option<i64>,
    pub(crate) expected_cash_cents: Option<i64>,
    pub(crate) variance_cents: Option<i64>,
    pub(crate) status: String,
}

