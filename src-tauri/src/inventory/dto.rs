//! Request and response types for inventory adjustments, returns, and batches.
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentLine {
    pub(crate) batch_id: String,
    pub(crate) quantity: i64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentRequest {
    pub(crate) user_id: String,
    pub(crate) timestamp: String,
    pub(crate) adjustment_type: String,
    pub(crate) reason: String,
    pub(crate) notes: Option<String>,
    pub(crate) items: Vec<AdjustmentLine>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnLine {
    pub(crate) invoice_item_id: String,
    pub(crate) quantity: i64,
    pub(crate) restock: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnRequest {
    pub(crate) user_id: String,
    pub(crate) timestamp: String,
    pub(crate) invoice_id: String,
    pub(crate) reason: String,
    pub(crate) notes: Option<String>,
    pub(crate) refund_method: String,
    pub(crate) items: Vec<ReturnLine>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionRequest {
    pub(crate) record_id: String,
    pub(crate) timestamp: String,
    pub(crate) action: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewBatchRequest {
    pub(crate) product_id: String,
    pub(crate) batch_number: String,
    pub(crate) expiry_date: String,
    pub(crate) quantity: i64,
    pub(crate) cost: f64,
    pub(crate) received_date: String,
    pub(crate) timestamp: String,
}
