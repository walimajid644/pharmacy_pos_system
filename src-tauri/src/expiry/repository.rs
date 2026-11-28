use crate::error::AppResult;
use sqlx::{Pool, Row, Sqlite, Transaction};
use uuid::Uuid;

#[derive(Debug)]
pub(crate) struct HoldSnapshot {
    pub batch_id: String,
    pub quantity: i64,
    pub open_units: i64,
    pub expired: bool,
    pub active: bool,
    pub deleted: bool,
}

pub(crate) struct ExpiryTransaction<'a> {
    tx: Transaction<'a, Sqlite>,
}

impl<'a> ExpiryTransaction<'a> {
    pub(crate) async fn begin(pool: &'a Pool<Sqlite>) -> AppResult<Self> {
        Ok(Self {
            tx: pool.begin().await?,
        })
    }
    pub(crate) async fn commit(self) -> AppResult<()> {
        self.tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn prior_hold(
        &mut self,
        id: &str,
    ) -> AppResult<Option<(String, i64, String)>> {
        let row = sqlx::query("SELECT batch_id,quantity,reason FROM batch_holds WHERE id=?")
            .bind(id)
            .fetch_optional(&mut *self.tx)
            .await?;
        Ok(row.map(|row| (row.get("batch_id"), row.get("quantity"), row.get("reason"))))
    }
    pub(crate) async fn batch_stock(&mut self, id: &str) -> AppResult<Option<(i64, i64)>> {
        let row = sqlx::query(
            "SELECT quantity_in_stock,loose_open_remaining FROM product_batches WHERE id=?",
        )
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?;
        Ok(row.map(|row| {
            (
                row.get("quantity_in_stock"),
                row.get("loose_open_remaining"),
            )
        }))
    }
    pub(crate) async fn subtract_stock(
        &mut self,
        id: &str,
        quantity: i64,
        open_units: i64,
        timestamp: &str,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE product_batches SET quantity_in_stock=quantity_in_stock-?,loose_open_remaining=MAX(0,loose_open_remaining-?),updated_at=? WHERE id=? AND quantity_in_stock>=?")
            .bind(quantity).bind(open_units).bind(timestamp).bind(id).bind(quantity).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }
    pub(crate) async fn insert_hold(
        &mut self,
        id: &str,
        batch: &str,
        quantity: i64,
        open_units: i64,
        reason: &str,
        actor: &str,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO batch_holds(id,batch_id,quantity,open_units,reason,created_by,created_at) VALUES(?,?,?,?,?,?,?)")
            .bind(id).bind(batch).bind(quantity).bind(open_units).bind(reason).bind(actor).bind(timestamp).execute(&mut *self.tx).await?;
        Ok(())
    }
    pub(crate) async fn movement(
        &mut self,
        batch: &str,
        quantity: i64,
        source: &str,
        actor: &str,
        reason: &str,
    ) -> AppResult<()> {
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query("INSERT INTO stock_movements(id,product_id,batch_id,movement_type,quantity,reference_type,reference_id,reason,user_id,movement_date,created_at) SELECT ?,product_id,id,'adjustment',?,'quarantine',?,?,?,?,? FROM product_batches WHERE id=?")
            .bind(Uuid::new_v4().to_string()).bind(quantity).bind(source).bind(reason).bind(actor).bind(&now).bind(&now).bind(batch).execute(&mut *self.tx).await?;
        Ok(())
    }
    pub(crate) async fn held_snapshot(&mut self, id: &str) -> AppResult<Option<HoldSnapshot>> {
        let row = sqlx::query("SELECT h.batch_id,h.quantity,h.open_units,b.expiry_date<date('now','localtime') AS expired,p.is_active,p.deleted_at FROM batch_holds h JOIN product_batches b ON b.id=h.batch_id JOIN products p ON p.id=b.product_id WHERE h.id=? AND h.status='held'")
            .bind(id).fetch_optional(&mut *self.tx).await?;
        Ok(row.map(|row| HoldSnapshot {
            batch_id: row.get("batch_id"),
            quantity: row.get("quantity"),
            open_units: row.get("open_units"),
            expired: row.get::<i64, _>("expired") != 0,
            active: row.get::<i64, _>("is_active") != 0,
            deleted: row.get::<Option<String>, _>("deleted_at").is_some(),
        }))
    }
    pub(crate) async fn restore_stock(
        &mut self,
        batch: &str,
        quantity: i64,
        open_units: i64,
        timestamp: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE product_batches SET quantity_in_stock=quantity_in_stock+?,loose_open_remaining=loose_open_remaining+?,updated_at=? WHERE id=?")
            .bind(quantity).bind(open_units).bind(timestamp).bind(batch).execute(&mut *self.tx).await?;
        Ok(())
    }
    pub(crate) async fn resolve_hold(
        &mut self,
        id: &str,
        action: &str,
        actor: &str,
        timestamp: &str,
        notes: &str,
    ) -> AppResult<bool> {
        let result = sqlx::query("UPDATE batch_holds SET status=?,resolved_by=?,resolved_at=?,resolution_notes=? WHERE id=? AND status='held'")
            .bind(action).bind(actor).bind(timestamp).bind(notes).bind(id).execute(&mut *self.tx).await?;
        Ok(result.rows_affected() == 1)
    }
}
