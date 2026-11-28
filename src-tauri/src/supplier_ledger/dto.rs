use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRequest {
    pub(crate) bank_account_id: Option<String>,
    pub(crate) request_id: Option<String>,
    pub(crate) po_id: String,
    pub(crate) amount_cents: i64,
    pub(crate) method: String,
    pub(crate) reference: Option<String>,
    pub(crate) notes: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentReceipt {
    pub(crate) id: String,
    pub(crate) voucher_number: String,
    pub(crate) amount_cents: i64,
    pub(crate) balance_cents: i64,
}
