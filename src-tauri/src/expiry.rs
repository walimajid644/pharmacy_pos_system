use crate::expiry::dto::HoldRequest;
use sqlx::{Pool, Sqlite};

pub(crate) async fn hold(
    pool: &Pool<Sqlite>,
    actor: &str,
    request: HoldRequest,
) -> Result<String, String> {
    crate::expiry::service::hold(pool, actor, request)
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn resolve(
    pool: &Pool<Sqlite>,
    actor: &str,
    id: &str,
    action: &str,
    notes: &str,
) -> Result<(), String> {
    crate::expiry::service::resolve(pool, actor, id, action, notes)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    const ACTOR: &str = "00000000-0000-0000-0000-000000000001";
    async fn fixture() -> Pool<Sqlite> {
        let p = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::database_api::initialize(&p).await.unwrap();
        sqlx::query("INSERT INTO products(id,sku,name,unit_price,cost_price,pack_size,created_at,updated_at) VALUES('p','P','Product',10,5,10,'now','now')").execute(&p).await.unwrap();
        sqlx::query("INSERT INTO product_batches(id,product_id,batch_number,expiry_date,quantity_in_stock,loose_open_remaining,cost_price_at_batch,received_date,created_at,updated_at) VALUES('b','p','B','2099-12-31',20,5,5,'now','now','now')").execute(&p).await.unwrap();
        p
    }
    #[tokio::test]
    async fn quarantine_excludes_units_once_and_release_restores_open_units() {
        let p = fixture().await;
        let id = Uuid::new_v4().to_string();
        let make = || HoldRequest {
            request_id: id.clone(),
            batch_id: "b".into(),
            quantity: 18,
            reason: "Damaged packaging".into(),
        };
        hold(&p, ACTOR, make()).await.unwrap();
        hold(&p, ACTOR, make()).await.unwrap();
        let stock: (i64, i64) = sqlx::query_as(
            "SELECT quantity_in_stock,loose_open_remaining FROM product_batches WHERE id='b'",
        )
        .fetch_one(&p)
        .await
        .unwrap();
        assert_eq!(stock, (2, 2));
        resolve(&p, ACTOR, &id, "released", "Inspection passed")
            .await
            .unwrap();
        assert!(resolve(&p, ACTOR, &id, "released", "Again").await.is_err());
        let stock: (i64, i64) = sqlx::query_as(
            "SELECT quantity_in_stock,loose_open_remaining FROM product_batches WHERE id='b'",
        )
        .fetch_one(&p)
        .await
        .unwrap();
        assert_eq!(stock, (20, 5));
        let movements: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM stock_movements WHERE reference_type='quarantine'",
        )
        .fetch_one(&p)
        .await
        .unwrap();
        assert_eq!(movements, 2);
    }
    #[tokio::test]
    async fn expired_hold_cannot_release_and_disposal_does_not_decrement_twice() {
        let p = fixture().await;
        sqlx::query("UPDATE product_batches SET expiry_date='2000-01-01' WHERE id='b'")
            .execute(&p)
            .await
            .unwrap();
        let id = hold(
            &p,
            ACTOR,
            HoldRequest {
                request_id: Uuid::new_v4().to_string(),
                batch_id: "b".into(),
                quantity: 5,
                reason: "Expired".into(),
            },
        )
        .await
        .unwrap();
        assert!(resolve(&p, ACTOR, &id, "released", "Unsafe release")
            .await
            .is_err());
        resolve(
            &p,
            ACTOR,
            &id,
            "written_off",
            "Destroyed under manager supervision",
        )
        .await
        .unwrap();
        assert!(resolve(&p, ACTOR, &id, "returned", "Duplicate")
            .await
            .is_err());
        let stock: i64 =
            sqlx::query_scalar("SELECT quantity_in_stock FROM product_batches WHERE id='b'")
                .fetch_one(&p)
                .await
                .unwrap();
        assert_eq!(stock, 15);
    }
    #[tokio::test]
    async fn excess_and_unauthorized_holds_leave_stock_unchanged() {
        let p = fixture().await;
        let make = || HoldRequest {
            request_id: Uuid::new_v4().to_string(),
            batch_id: "b".into(),
            quantity: 21,
            reason: "Too many".into(),
        };
        assert!(hold(&p, ACTOR, make()).await.is_err());
        sqlx::query("INSERT INTO users(id,username,password_hash,full_name,role,is_active,created_at,updated_at) VALUES('cashier','cashier','x','Cashier','cashier',1,'now','now')").execute(&p).await.unwrap();
        assert!(hold(&p, "cashier", make()).await.is_err());
        let stock: i64 =
            sqlx::query_scalar("SELECT quantity_in_stock FROM product_batches WHERE id='b'")
                .fetch_one(&p)
                .await
                .unwrap();
        assert_eq!(stock, 20);
    }
}
