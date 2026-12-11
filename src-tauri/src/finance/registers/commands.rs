use crate::database_api::{current_actor, SessionState};
use crate::error::{AppError, AppResult};
use crate::finance::registers::{dto::{Entry, Kind, SaveRequest}, service};
use sqlx::{Pool, Sqlite};
use tauri::State;
use tauri_plugin_sql::DbInstances;

async fn pool(instances: &DbInstances) -> AppResult<Pool<Sqlite>> {
    crate::database_api::pool(instances).await.map_err(AppError::from_legacy)
}

#[tauri::command]
pub async fn list_catalog_register(instances: State<'_, DbInstances>, session: State<'_, SessionState>, kind: Kind) -> AppResult<Vec<Entry>> {
    let db = pool(&instances).await?;
    let actor = current_actor(&session).await.map_err(AppError::from_legacy)?;
    service::list(&db, &actor, kind).await
}

#[tauri::command]
pub async fn save_catalog_register(instances: State<'_, DbInstances>, session: State<'_, SessionState>, request: SaveRequest) -> AppResult<String> {
    let db = pool(&instances).await?;
    let actor = current_actor(&session).await.map_err(AppError::from_legacy)?;
    service::save(&db, &actor, request).await
}
