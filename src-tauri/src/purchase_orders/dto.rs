use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderLine {
    pub(super) product_id: String,
    pub(super) quantity_ordered: i64,
    pub(super) unit_cost: f64,
    pub(super) tax_rate: f64,
    pub(super) discount_percent: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOrderRequest {
    pub(super) po_id: Option<String>,
    pub(super) supplier_id: String,
    pub(super) order_date: String,
    pub(super) expected_delivery_date: Option<String>,
    pub(super) notes: Option<String>,
    pub(super) discount_amount: f64,
    pub(super) shipping_cost: f64,
    pub(super) status: String,
    pub(super) user_id: String,
    pub(super) timestamp: String,
    pub(super) items: Vec<OrderLine>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderReceipt {
    pub(super) id: String,
    pub(super) po_number: String,
    pub(super) total_amount: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptLine {
    pub(crate) po_item_id: String,
    pub(crate) quantity: i64,
    pub(crate) batch_number: String,
    pub(crate) expiry_date: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveOrderRequest {
    pub(crate) po_id: String,
    pub(crate) user_id: String,
    pub(crate) timestamp: String,
    pub(crate) items: Vec<ReceiptLine>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceivePurchaseRequest {
    #[serde(default)]
    pub po_id: String,
    #[serde(default)]
    pub supplier_id: Option<String>,
    #[serde(default)]
    pub submission_id: Option<String>,
    pub invoice_number: String,
    pub supplier_bill_number: String,
    pub payment_method: String,
    pub items: Vec<ReceiveItemDetail>,
    pub invoice_discount_percent: f64,
    pub invoice_advance_tax_percent: f64,
    pub payment_amount: f64,
    #[serde(default)]
    pub invoice_discount_flat: f64,
    #[serde(default)]
    pub receive_date: Option<String>,
    pub user_id: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveItemDetail {
    pub po_item_id: String,
    pub product_id: String,
    pub quantity: i64,
    pub bonus_quantity: i64,
    pub unit_cost: f64,
    pub sale_price: f64,
    pub discount_percent: f64,
    pub advance_tax_percent: f64,
    pub batch_number: String,
    pub expiry_date: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseReceiptResponse {
    pub id: String,
    pub invoice_number: String,
    pub net_payable: f64,
    pub balance: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductSearchResult {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub manufacturer: Option<String>,
    pub current_stock: i64,
    pub sale_price: f64,
    pub last_purchase_price: Option<f64>,
}
