use serde::{Deserialize, Serialize};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: Option<String>,
    pub(crate) is_active: bool,
    pub(crate) updated_at: String,
    pub(crate) assigned_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveRequest {
    pub(crate) kind: Kind,
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) description: Option<String>,
    pub(crate) is_active: bool,
    pub(crate) expected_updated_at: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Category,
    Manufacturer,
    Shelf,
    ExpenseHead,
    IncomeHead,
    Bank,
}

impl Kind {
    pub(crate) fn table(self) -> &'static str {
        match self {
            Self::Category => "categories",
            Self::Manufacturer => "manufacturers",
            Self::Shelf => "shelf_locations",
            Self::ExpenseHead => "expense_heads",
            Self::IncomeHead => "income_heads",
            Self::Bank => "bank_accounts",
        }
    }

    pub(crate) fn column(self) -> &'static str {
        match self {
            Self::Category => "category_id",
            Self::Manufacturer => "manufacturer_id",
            Self::Shelf => "shelf_location_id",
            Self::ExpenseHead => "expense_head_id",
            Self::IncomeHead => "head_id",
            Self::Bank => "entity_id",
        }
    }

    pub(crate) fn max_name(self) -> usize {
        if matches!(self, Self::Shelf | Self::ExpenseHead | Self::IncomeHead) {
            80
        } else {
            120
        }
    }
}
