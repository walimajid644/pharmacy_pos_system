use tauri::Manager;

mod access;
mod audit;
mod backups;
#[path = "catalog/mod.rs"]
mod catalog;
mod commands;
#[path = "commercial.rs"]
mod commercial;
mod controlled;
mod credit;
mod database_api;
mod diagnostics;
mod digital_receipts;
mod error;
#[path = "expiry/mod.rs"]
mod expiry;
mod fbr;
mod finance;
mod inventory;
mod models;
mod openings;
#[path = "purchase_orders/mod.rs"]
mod purchase_orders;
mod recovery;
mod restores;
#[path = "sales/mod.rs"]
mod sales;
mod suggestions;
#[path = "supplier_ledger/mod.rs"]
mod supplier_ledger;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_sql::Builder::new().build())
        .manage(database_api::SessionState::default())
        .manage(diagnostics::Diagnostics::default())
        .manage(restores::RestoreState::default())
        .invoke_handler(access::handle)
        .setup(|app| {
            diagnostics::install_panic_hook(app.handle().clone());
            let pool = tauri::async_runtime::block_on(async {
                let config = app.path().app_config_dir().map_err(|e| e.to_string())?;
                let restore_dir = app
                    .path()
                    .app_data_dir()
                    .map_err(|e| e.to_string())?
                    .join("Restore");
                std::fs::create_dir_all(&config).map_err(|e| e.to_string())?;
                // SQL plugin preload is empty: restore finishes before any live pool is opened.
                restores::apply_pending(&config, &restore_dir).await?;
                let pool = sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(5)
                    .connect_with(
                        sqlx::sqlite::SqliteConnectOptions::new()
                            .filename(config.join("pharmacy.db"))
                            .create_if_missing(true)
                            .foreign_keys(true)
                            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                            .busy_timeout(std::time::Duration::from_secs(5)),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                app.state::<tauri_plugin_sql::DbInstances>()
                    .0
                    .write()
                    .await
                    .insert(
                        "sqlite:pharmacy.db".into(),
                        tauri_plugin_sql::DbPool::Sqlite(pool.clone()),
                    );
                database_api::initialize(&pool).await?;
                database_api::initialize_sample_data(&pool).await?;
                *app.state::<database_api::SessionState>().1.write().await = Some(pool.clone());
                Ok::<_, String>(pool)
            })
            .map_err(|error| {
                diagnostics::record(
                    app.handle(),
                    diagnostics::Event::StartupFailed,
                    diagnostics::Source::App,
                );
                std::io::Error::other(error)
            })?;
            backups::start_daily(app.handle(), pool);
            #[cfg(debug_assertions)]
            {
                let window = app.get_webview_window("main").unwrap();
                window.open_devtools();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn dispatch(invoke: tauri::ipc::Invoke) -> bool {
    let handler: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![
        diagnostics::record_diagnostic,
        database_api::login_user,
        database_api::change_password,
        database_api::logout_user,
        database_api::touch_session,
        database_api::database_select,
        database_api::database_execute,
        backups::create_backup,
        backups::backup_status,
        digital_receipts::open_whatsapp_receipt,
        sales::commands::checkout_sale,
        sales::commands::next_invoice_number,
        credit::save_customer,
        credit::archive_customer,
        credit::customer_statement,
        audit::read_audit_log,
        controlled::controlled_sales_report,
        fbr::validate_fbr_sandbox,
        catalog::commands::preview_catalog_import,
        catalog::commands::import_catalog,
        catalog::commands::bulk_update_catalog,
        finance::registers::commands::list_catalog_register,
        finance::registers::commands::save_catalog_register,
        openings::record_opening_balance,
        finance::banking::commands::record_bank_transaction,
        finance::banking::commands::record_income_entry,
        finance::banking::commands::void_finance_posting,
        finance::banking::commands::bank_statement,
        finance::banking::commands::reconcile_bank_statement,
        finance::banking::commands::assign_bank_voucher,
        suggestions::purchase_suggestions,
        recovery::saved_sale,
        recovery::cashier_performance,
        expiry::commands::hold_batch,
        expiry::commands::resolve_batch_hold,
        commercial::record_account_entry,
        commercial::void_account_entry,
        commercial::save_commercial_document,
        commercial::cancel_commercial_document,
        finance::shifts::commands::open_shift,
        finance::shifts::commands::close_shift,
        finance::shifts::commands::current_shift,
        supplier_ledger::commands::record_supplier_payment,
        purchase_orders::commands::save_purchase_order,
        purchase_orders::commands::receive_purchase_order,
        purchase_orders::commands::cancel_purchase_order,
        inventory::commands::submit_stock_adjustment,
        inventory::commands::submit_sales_return,
        inventory::commands::decide_stock_adjustment,
        inventory::commands::decide_sales_return,
        inventory::commands::add_product_batch,
        purchase_orders::commands::receive_purchase_with_details,
        purchase_orders::commands::get_next_purchase_invoice_number,
        purchase_orders::commands::search_products_for_purchase,
        access::current_permissions,
        access::read_user_rights,
        access::save_user_rights,
        access::read_login_history,
        restores::prepare_restore,
        restores::queue_restore,
        restores::restart_for_restore,
        restores::restore_status,
    ];
    handler(invoke)
}
