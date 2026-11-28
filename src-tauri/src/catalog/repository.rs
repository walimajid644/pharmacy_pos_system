//! SQL and transaction ownership for catalog imports and bulk updates.
use crate::error::AppResult;
use sqlx::{Pool, Row, Sqlite, Transaction};
use uuid::Uuid;

pub(crate) struct CatalogTransaction<'a> {
    tx: Transaction<'a, Sqlite>,
}

impl<'a> CatalogTransaction<'a> {
    pub(crate) async fn begin(pool: &'a Pool<Sqlite>) -> AppResult<Self> {
        Ok(Self {
            tx: pool.begin().await?,
        })
    }

    pub(crate) async fn commit(self) -> AppResult<()> {
        self.tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn lookup_rows(
        &mut self,
        table: &str,
    ) -> AppResult<Vec<(String, String, bool)>> {
        let rows = sqlx::query(&format!("SELECT id,name,is_active,deleted_at FROM {table}"))
            .fetch_all(&mut *self.tx)
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    row.get("id"),
                    row.get("name"),
                    row.get::<i64, _>("is_active") == 1
                        && row.get::<Option<String>, _>("deleted_at").is_none(),
                )
            })
            .collect())
    }

    pub(crate) async fn product_codes(&mut self) -> AppResult<Vec<(String, Option<String>)>> {
        let rows = sqlx::query("SELECT sku,barcode FROM products")
            .fetch_all(&mut *self.tx)
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get("sku"), row.get("barcode")))
            .collect())
    }

    pub(crate) async fn insert_lookup(
        &mut self,
        table: &str,
        id: &str,
        name: &str,
        now: &str,
    ) -> AppResult<()> {
        sqlx::query(&format!(
            "INSERT INTO {table}(id,name,is_active,created_at,updated_at) VALUES(?,?,1,?,?)"
        ))
        .bind(id)
        .bind(name)
        .bind(now)
        .bind(now)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    pub(crate) async fn prior_operation(
        &mut self,
        id: &str,
    ) -> AppResult<Option<(String, String, String)>> {
        let row = sqlx::query(
            "SELECT actor_id,payload_json,result_json FROM catalog_operations WHERE id=?",
        )
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?;
        Ok(row.map(|row| {
            (
                row.get("actor_id"),
                row.get("payload_json"),
                row.get("result_json"),
            )
        }))
    }

    pub(crate) async fn insert_journal(
        &mut self,
        operation_id: &str,
        kind: &str,
        actor: &str,
        payload: &str,
        result_json: &str,
        now: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO catalog_operations(id,kind,actor_id,payload_json,result_json,created_at) VALUES(?,?,?,?,?,?)")
            .bind(operation_id).bind(kind).bind(actor).bind(payload).bind(result_json).bind(now)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_audit(
        &mut self,
        event_id: &str,
        event_type: &str,
        actor: &str,
        now: &str,
        operation_id: &str,
        details: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO audit_events(id,event_type,actor_id,occurred_at,entity_type,entity_id,reference,details) VALUES(?,?,?,?, 'catalog_operation',?,?,?)")
            .bind(event_id).bind(event_type).bind(actor).bind(now).bind(operation_id)
            .bind(operation_id).bind(details).execute(&mut *self.tx).await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn insert_product(
        &mut self,
        id: &str,
        sku: &str,
        name: &str,
        generic_name: Option<&str>,
        barcode: Option<&str>,
        category_id: Option<&str>,
        manufacturer_id: Option<&str>,
        retail: f64,
        wholesale: Option<f64>,
        cost: f64,
        pack_size: i64,
        sell_loose: bool,
        controlled: bool,
        drap: Option<&str>,
        reorder_level: i64,
        now: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO products(id,sku,name,generic_name,barcode,category_id,manufacturer_id,unit_price,wholesale_price,cost_price,pack_size,sell_by_loose_unit,controlled_substance,drap_registration_number,reorder_level,is_active,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,1,?,?)")
            .bind(id).bind(sku).bind(name).bind(generic_name).bind(barcode).bind(category_id)
            .bind(manufacturer_id).bind(retail).bind(wholesale).bind(cost).bind(pack_size)
            .bind(sell_loose).bind(controlled).bind(drap).bind(reorder_level).bind(now).bind(now)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_opening_batch(
        &mut self,
        id: &str,
        product_id: &str,
        number: &str,
        expiry: &str,
        quantity: i64,
        loose_remaining: i64,
        cost: f64,
        received: &str,
        now: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO product_batches(id,product_id,batch_number,expiry_date,quantity_in_stock,loose_open_remaining,cost_price_at_batch,received_date,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?)")
            .bind(id).bind(product_id).bind(number).bind(expiry).bind(quantity).bind(loose_remaining)
            .bind(cost).bind(received).bind(now).bind(now).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn insert_opening_movement(
        &mut self,
        id: &str,
        product_id: &str,
        batch_id: &str,
        quantity: i64,
        operation_id: &str,
        actor: &str,
        now: &str,
    ) -> AppResult<()> {
        sqlx::query("INSERT INTO stock_movements(id,product_id,batch_id,movement_type,quantity,reference_type,reference_id,reason,user_id,movement_date,created_at) VALUES(?,?,?,'in',?,'catalog_import',?,'Reviewed opening stock import',?,?,?)")
            .bind(id).bind(product_id).bind(batch_id).bind(quantity).bind(operation_id).bind(actor)
            .bind(now).bind(now).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub(crate) async fn active_category_exists(&mut self, id: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM categories WHERE id=? AND is_active=1 AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await?
            == 1)
    }

    pub(crate) async fn bulk_product(
        &mut self,
        id: &str,
    ) -> AppResult<Option<(String, i64, String)>> {
        let row = sqlx::query(
            "SELECT updated_at,pack_size,name FROM products WHERE id=? AND deleted_at IS NULL",
        )
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?;
        Ok(row.map(|row| (row.get("updated_at"), row.get("pack_size"), row.get("name"))))
    }

    pub(crate) async fn product_has_history(&mut self, id: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, i64>("SELECT EXISTS(SELECT 1 FROM product_batches WHERE product_id=? UNION ALL SELECT 1 FROM sales_invoice_items WHERE product_id=? UNION ALL SELECT 1 FROM purchase_order_items WHERE product_id=? UNION ALL SELECT 1 FROM stock_movements WHERE product_id=?)")
            .bind(id).bind(id).bind(id).bind(id).fetch_one(&mut *self.tx).await? != 0)
    }

    pub(crate) async fn update_catalog_product(
        &mut self,
        id: &str,
        set_category: bool,
        category: Option<&str>,
        reorder: Option<i64>,
        pack_size: Option<i64>,
        now: &str,
    ) -> AppResult<()> {
        sqlx::query("UPDATE products SET category_id=CASE WHEN ? THEN ? ELSE category_id END,reorder_level=COALESCE(?,reorder_level),pack_size=COALESCE(?,pack_size),updated_at=? WHERE id=?")
            .bind(set_category).bind(category).bind(reorder).bind(pack_size).bind(now).bind(id)
            .execute(&mut *self.tx).await?;
        Ok(())
    }
}

pub(crate) fn new_id() -> String {
    Uuid::new_v4().to_string()
}
