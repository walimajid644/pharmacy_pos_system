use crate::error::{AppError, AppResult};
use crate::finance::registers::dto::{Entry, Kind, SaveRequest};
use sqlx::{Pool, Row, Sqlite};
use uuid::Uuid;

pub(crate) async fn list(pool: &Pool<Sqlite>, kind: Kind) -> AppResult<Vec<Entry>> {
    let assigned = match kind {
        Kind::IncomeHead => "SELECT COUNT(*) FROM income_entries p WHERE p.head_id=r.id".to_string(),
        Kind::ExpenseHead => "SELECT COUNT(*) FROM account_entries p WHERE p.expense_head_id=r.id".to_string(),
        Kind::Bank => "SELECT COUNT(*) FROM opening_balances p WHERE p.kind='bank' AND p.entity_id=r.id".to_string(),
        _ => format!("SELECT COUNT(*) FROM products p WHERE p.{}=r.id AND p.deleted_at IS NULL", kind.column()),
    };
    let query = format!("SELECT r.id,r.name,r.description,r.is_active,r.updated_at,({assigned}) AS assigned_count FROM {} r WHERE r.deleted_at IS NULL ORDER BY trim(r.name) COLLATE NOCASE,r.id", kind.table());
    Ok(sqlx::query(&query).fetch_all(pool).await?.into_iter().map(|row| Entry {
        id: row.get("id"), name: row.get("name"), description: row.get("description"),
        is_active: row.get::<i64, _>("is_active") != 0, updated_at: row.get("updated_at"),
        assigned_count: row.get("assigned_count"),
    }).collect())
}

pub(crate) async fn save(pool: &Pool<Sqlite>, actor: &str, request: &SaveRequest, name: &str, description: Option<&str>) -> AppResult<String> {
    let table = request.kind.table();
    let mut tx = pool.begin().await?;
    let old = if let Some(id) = &request.id {
        let row = sqlx::query(&format!("SELECT name,updated_at FROM {table} WHERE id=? AND deleted_at IS NULL"))
            .bind(id).fetch_optional(&mut *tx).await?.ok_or_else(|| AppError::NotFound("Register entry was not found".into()))?;
        let updated: String = row.get("updated_at");
        if request.expected_updated_at.as_ref() != Some(&updated) { return Err(AppError::Conflict("This entry changed. Refresh the register and try again".into())); }
        Some(row.get::<String, _>("name"))
    } else { None };
    if old.as_ref().is_none_or(|old| old.trim().to_lowercase() != name.to_lowercase()) {
        let names = sqlx::query(&format!("SELECT name FROM {table} WHERE deleted_at IS NULL")).fetch_all(&mut *tx).await?;
        if names.iter().any(|row| row.get::<String, _>("name").trim().to_lowercase() == name.to_lowercase()) {
            return Err(AppError::Conflict("This name already exists. Edit or reactivate the existing entry".into()));
        }
    }
    let now = chrono::Utc::now().to_rfc3339();
    let id = request.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
    if request.id.is_some() {
        let changed = sqlx::query(&format!("UPDATE {table} SET name=?,description=?,is_active=?,updated_at=? WHERE id=? AND updated_at=? AND deleted_at IS NULL"))
            .bind(name).bind(description).bind(request.is_active).bind(&now).bind(&id).bind(&request.expected_updated_at)
            .execute(&mut *tx).await?.rows_affected();
        if changed != 1 { return Err(AppError::Conflict("This entry changed. Refresh the register and try again".into())); }
        if matches!(request.kind, Kind::Shelf) {
            sqlx::query("UPDATE products SET shelf_location=?,updated_at=? WHERE shelf_location_id=?")
                .bind(name).bind(&now).bind(&id).execute(&mut *tx).await?;
        }
    } else {
        sqlx::query(&format!("INSERT INTO {table}(id,name,description,is_active,created_at,updated_at) VALUES(?,?,?,?,?,?)"))
            .bind(&id).bind(name).bind(description).bind(request.is_active).bind(&now).bind(&now).execute(&mut *tx).await?;
    }
    sqlx::query("INSERT INTO audit_events(id,event_type,actor_id,occurred_at,entity_type,entity_id,reference,details) VALUES(?,?,?,?,?,?,?,?)")
        .bind(Uuid::new_v4().to_string()).bind(if request.id.is_some() {"register_updated"} else {"register_created"})
        .bind(actor).bind(&now).bind(table).bind(&id).bind(name).bind(format!("active={}; name={name}", request.is_active))
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(id)
}
