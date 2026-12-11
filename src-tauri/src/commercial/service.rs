use sqlx::{Pool, Sqlite};

pub(crate) fn number(prefix: &str) -> String {
    format!("{}-{}", prefix, uuid::Uuid::new_v4().simple().to_string()[..12].to_uppercase())
}

pub(crate) fn validate_date(value: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| "Enter a valid date".into())
}

pub(crate) async fn authorize(pool: &Pool<Sqlite>, actor: &str, finance: bool) -> Result<(), String> {
    let role = super::repository::user_role(pool, actor).await?;
    if !matches!(role.as_str(), "admin" | "manager")
        && role != if finance { "accountant" } else { "cashier" }
    {
        return Err("This account cannot perform this operation".into());
    }
    Ok(())
}
