use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItem {
    pub(super) product_id: String,
    pub(super) batch_id: String,
    pub(super) quantity: i64,
    #[serde(default)]
    pub(super) bonus_quantity: i64,
    pub(super) is_loose_sale: bool,
    pub(super) discount_percent: f64,
    #[serde(default)]
    pub(super) confirm_break: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutRequest {
    pub(super) cashier_id: String,
    #[serde(default)]
    pub(super) source_document_id: Option<String>,
    pub(super) customer_id: Option<String>,
    #[serde(default)]
    pub(super) patient_name: Option<String>,
    #[serde(default)]
    pub(super) doctor_name: Option<String>,
    #[serde(default)]
    pub(super) prescription_note: Option<String>,
    #[serde(default)]
    pub(super) notes: Option<String>,
    #[serde(default)]
    pub(super) received_amount: Option<f64>,
    pub(super) payment_method: String,
    pub(super) order_discount: f64,
    pub(super) expected_subtotal: f64,
    pub(super) expected_tax_amount: f64,
    pub(super) expected_net_amount: f64,
    pub(super) timestamp: String,
    pub(super) items: Vec<SaleItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutReceipt {
    pub(super) invoice_id: String,
    pub(super) invoice_number: String,
    pub(super) subtotal: f64,
    pub(super) tax_amount: f64,
    pub(super) discount_amount: f64,
    pub(super) net_amount: f64,
    pub(super) received_amount: f64,
    pub(super) change_amount: f64,
}

/// Persistable result of evaluating one requested sale line.
pub(crate) struct PricedItem {
    pub(super) product_id: String,
    pub(super) batch_id: String,
    pub(super) units: i64,
    pub(super) sale_quantity: i64,
    pub(super) bonus_quantity: i64,
    pub(super) bonus_units: i64,
    pub(super) cost_price: f64,
    pub(super) is_loose_sale: bool,
    pub(super) unit_price: f64,
    pub(super) discount_percent: f64,
    pub(super) line_total: f64,
    pub(super) loose_remaining_after: i64,
    pub(super) strips_opened: i64,
    pub(super) pack_size: i64,
}
