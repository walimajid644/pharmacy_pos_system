use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldRequest {
    pub(super) request_id: String,
    pub(super) batch_id: String,
    pub(super) quantity: i64,
    pub(super) reason: String,
}
