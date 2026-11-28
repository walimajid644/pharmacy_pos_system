//! Request, response, and pure data types for catalog operations.
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogProduct {
    pub(super) sku: String,
    pub(super) name: String,
    pub(super) generic_name: Option<String>,
    pub(super) barcode: Option<String>,
    pub(super) category: Option<String>,
    pub(super) manufacturer: Option<String>,
    pub(super) retail_price: f64,
    pub(super) wholesale_price: Option<f64>,
    pub(super) cost_price: f64,
    pub(super) pack_size: i64,
    pub(super) sell_loose: bool,
    pub(super) controlled: bool,
    pub(super) drap: Option<String>,
    pub(super) reorder_level: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpeningBatch {
    pub(super) number: String,
    pub(super) expiry: String,
    pub(super) received: String,
    pub(super) quantity: i64,
    pub(super) cost: f64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportRow {
    #[serde(default)]
    pub(super) source_row: Option<usize>,
    pub(super) product: CatalogProduct,
    pub(super) batch: Option<OpeningBatch>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportRequest {
    pub(super) request_id: String,
    pub(super) create_lookups: bool,
    pub(super) rows: Vec<ImportRow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    pub(super) row: usize,
    pub(super) sku: String,
    pub(super) name: String,
    pub(super) errors: Vec<String>,
    pub(super) warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub(super) rows: Vec<PreviewRow>,
    pub(super) valid: bool,
    pub(super) products: usize,
    pub(super) batches: usize,
    pub(super) new_categories: usize,
    pub(super) new_manufacturers: usize,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogResult {
    pub(super) operation_id: String,
    pub(super) products: usize,
    pub(super) batches: usize,
    pub(super) categories: usize,
    pub(super) manufacturers: usize,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkItem {
    pub(super) id: String,
    pub(super) updated_at: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkRequest {
    pub(super) request_id: String,
    pub(super) products: Vec<BulkItem>,
    pub(super) category: Option<String>,
    pub(super) reorder_level: Option<i64>,
    pub(super) pack_size: Option<i64>,
}
