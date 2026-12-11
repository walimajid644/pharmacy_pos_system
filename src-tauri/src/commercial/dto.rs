use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryRequest {
    pub(crate) bank_account_id: Option<String>,
    pub(crate) request_id: String,
    pub(crate) kind: String,
    pub(crate) customer_id: Option<String>,
    pub(crate) category: String,
    pub(crate) description: String,
    pub(crate) amount_cents: i64,
    pub(crate) method: String,
    pub(crate) reference: String,
    pub(crate) entry_date: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentLine {
    pub(crate) product_id: String,
    pub(crate) quantity: i64,
    pub(crate) unit_price_cents: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRequest {
    pub(crate) id: Option<String>,
    pub(crate) kind: String,
    pub(crate) customer_id: Option<String>,
    pub(crate) customer_name: String,
    pub(crate) document_date: String,
    pub(crate) due_date: Option<String>,
    pub(crate) notes: String,
    pub(crate) items: Vec<DocumentLine>,
}
