use crate::error::{AppError, AppResult};
use crate::finance::registers::{dto::{Entry, Kind, SaveRequest}, repository};
use sqlx::{Pool, Sqlite};

pub(crate) async fn list(pool: &Pool<Sqlite>, actor: &str, kind: Kind) -> AppResult<Vec<Entry>> {
    crate::credit::require_role(pool, actor, &["admin", "manager"]).await.map_err(AppError::from_legacy)?;
    repository::list(pool, kind).await
}

pub(crate) async fn save(pool: &Pool<Sqlite>, actor: &str, request: SaveRequest) -> AppResult<String> {
    crate::credit::require_role(pool, actor, &["admin", "manager"]).await.map_err(AppError::from_legacy)?;
    let name = request.name.trim();
    if name.is_empty() || name.chars().count() > request.kind.max_name() || name.chars().any(char::is_control) {
        return Err(AppError::Validation(format!("Enter a name of 1–{} characters without control characters", request.kind.max_name())));
    }
    let description = request.description.as_deref().map(str::trim).filter(|value| !value.is_empty());
    if description.is_some_and(|value| value.chars().count() > 1000 || value.chars().any(|c| c.is_control() && c != '\n' && c != '\t')) {
        return Err(AppError::Validation("Description must be at most 1000 characters".into()));
    }
    repository::save(pool, actor, &request, name, description).await
}
