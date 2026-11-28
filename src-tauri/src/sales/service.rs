use crate::error::{AppError, AppResult};
use crate::sales::dto::{CheckoutReceipt, CheckoutRequest, PricedItem};
use crate::sales::repository::{self, SaleTransaction};
use sqlx::{Pool, Sqlite};
use uuid::Uuid;

fn money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub(crate) async fn next_invoice_number(pool: &Pool<Sqlite>, actor: &str) -> AppResult<String> {
    crate::credit::require_role(pool, actor, &["admin", "manager", "cashier"])
        .await
        .map_err(AppError::from_legacy)?;
    Ok(repository::next_invoice_number(pool).await?.to_string())
}
pub(crate) async fn checkout(
    pool: &Pool<Sqlite>,
    request: CheckoutRequest,
) -> AppResult<CheckoutReceipt> {
    if request.items.is_empty() {
        return Err("The cart is empty".into());
    }
    if !matches!(
        request.payment_method.as_str(),
        "cash" | "card" | "mobile" | "credit"
    ) {
        return Err("Invalid payment method".into());
    }
    if !request.order_discount.is_finite() || request.order_discount < 0.0 {
        return Err("Invalid order discount".into());
    }
    if request
        .notes
        .as_deref()
        .is_some_and(|value| value.chars().count() > 500)
    {
        return Err("Sale remarks must be at most 500 characters".into());
    }
    if request
        .received_amount
        .is_some_and(|value| !value.is_finite() || value < 0.0)
    {
        return Err("Invalid received amount".into());
    }
    if !request.expected_subtotal.is_finite()
        || request.expected_subtotal < 0.0
        || !request.expected_tax_amount.is_finite()
        || request.expected_tax_amount < 0.0
        || !request.expected_net_amount.is_finite()
        || request.expected_net_amount < 0.0
    {
        return Err("Invalid displayed sale total".into());
    }

    if request
        .prescription_note
        .as_deref()
        .is_some_and(|v| v.chars().count() > 500)
    {
        return Err("Prescription note must be at most 500 characters".into());
    }
    let mut tx = SaleTransaction::begin(pool).await?;
    let shift_id = tx
        .open_shift(&request.cashier_id)
        .await?
        .ok_or("Open your shift before completing a sale")?;
    for name in [&request.patient_name, &request.doctor_name] {
        if name
            .as_deref()
            .is_some_and(|value| value.trim().len() > 100)
        {
            return Err("Patient and doctor names must be at most 100 characters".into());
        }
    }

    let role = tx
        .cashier_role(&request.cashier_id)
        .await?
        .ok_or("Cashier account is unavailable")?;
    if !matches!(role.as_str(), "admin" | "manager" | "cashier") {
        return Err("This account cannot complete sales".into());
    }

    if request.payment_method == "credit" && request.customer_id.is_none() {
        return Err("Credit / Udhar requires a registered customer".into());
    }
    let mut wholesale = false;
    let mut previous_balance = 0.0;
    if let Some(customer_id) = &request.customer_id {
        let customer = tx
            .customer(customer_id)
            .await?
            .ok_or("Selected customer is unavailable")?;
        previous_balance = customer.current_balance;
        wholesale = customer.wholesale;
    }

    let mut priced: Vec<PricedItem> = Vec::with_capacity(request.items.len());
    let mut subtotal = 0.0;
    for item in &request.items {
        if item.quantity <= 0
            || item.bonus_quantity < 0
            || !item.discount_percent.is_finite()
            || !(0.0..=100.0).contains(&item.discount_percent)
        {
            return Err("Invalid sale quantity or discount".into());
        }
        let unallocated = item.batch_id == format!("unallocated-stock:{}", item.product_id);
        if unallocated {
            // No invented receipt or expiry: this row is only an unallocated stock balance.
            tx.ensure_unallocated_batch(&item.batch_id, &item.product_id, &request.timestamp)
                .await?;
        }
        let row = tx
            .batch_sale_data(&item.product_id, &item.batch_id)
            .await?
            .ok_or("A product or batch is no longer available")?;

        if row.controlled_substance == 1
            && !(request
                .patient_name
                .as_deref()
                .is_some_and(|v| !v.trim().is_empty())
                && request
                    .doctor_name
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty()))
            && !request
                .prescription_note
                .as_deref()
                .is_some_and(|v| !v.trim().is_empty())
        {
            return Err("Controlled product requires both patient and doctor names, or a prescription note/reference".into());
        }
        if row.expired != 0 {
            return Err("An item has expired".into());
        }
        if item.is_loose_sale && row.sell_by_loose_unit == 0 {
            return Err("This product cannot be sold as a loose unit".into());
        }
        let pack_size = row.pack_size;
        let charged_units = item
            .quantity
            .checked_mul(if item.is_loose_sale { 1 } else { pack_size })
            .filter(|units| *units > 0)
            .ok_or("Invalid sale quantity")?;
        let bonus_units = item
            .bonus_quantity
            .checked_mul(if item.is_loose_sale { 1 } else { pack_size })
            .filter(|units| *units >= 0)
            .ok_or("Invalid bonus quantity")?;
        let units = item
            .quantity
            .checked_add(item.bonus_quantity)
            .ok_or("Invalid total quantity")?
            .checked_mul(if item.is_loose_sale { 1 } else { pack_size })
            .filter(|units| *units > 0)
            .ok_or("Invalid sale quantity")?;
        let already_reserved: i64 = priced
            .iter()
            .filter(|prior| prior.batch_id == item.batch_id)
            .map(|prior| prior.units)
            .sum();
        let available = row
            .quantity_in_stock
            .checked_sub(already_reserved)
            .ok_or("Invalid stock balance")?;
        available
            .checked_sub(units)
            .ok_or("Stock balance is too small")?;
        if units > available && row.held > 0 {
            return Err("Quarantined batch stock cannot be sold".into());
        }
        let first_available = tx.first_available_batches(&item.product_id).await?;
        let earliest = first_available.iter().find(|(id, quantity)| {
            let used: i64 = priced
                .iter()
                .filter(|prior| &prior.batch_id == id)
                .map(|prior| prior.units)
                .sum();
            quantity - used > 0
        });
        if earliest.is_some_and(|(id, _)| id != &item.batch_id) {
            return Err("Sell the earliest-expiring batch first".into());
        }
        let open_before = priced
            .iter()
            .rev()
            .find(|prior| prior.batch_id == item.batch_id)
            .map(|prior| prior.loose_remaining_after)
            .unwrap_or(row.loose_open_remaining);
        // Strip events describe only recorded physical units, never the negative balance.
        let physical_units = units.min(available.max(0));
        let open_before = open_before.min(available.max(0));
        let (strips_opened, loose_remaining_after) =
            if item.is_loose_sale && pack_size > 1 && !unallocated {
                if physical_units <= open_before {
                    (0, open_before - physical_units)
                } else {
                    let needed = physical_units - open_before;
                    let strips = (needed + pack_size - 1) / pack_size;
                    if !item.confirm_break {
                        return Err("Confirm the batch before opening a new strip".into());
                    }
                    let leftover = (strips * pack_size - needed).min((available - units).max(0));
                    (strips, leftover)
                }
            } else {
                (0, open_before.min((available - units).max(0)))
            };
        let unit_price: f64 = if wholesale {
            row.wholesale_price.unwrap_or(row.unit_price)
        } else {
            row.unit_price
        };
        if !unit_price.is_finite() || unit_price < 0.0 {
            return Err("Invalid product price".into());
        }
        let cost_price = row.cost_price_at_batch;
        if !cost_price.is_finite() || cost_price < 0.0 {
            return Err("Invalid batch cost".into());
        }
        let line_total =
            money(unit_price * charged_units as f64 * (1.0 - item.discount_percent / 100.0));
        if !line_total.is_finite() || line_total < 0.0 {
            return Err("Invalid sale amount".into());
        }
        subtotal += line_total;
        priced.push(PricedItem {
            product_id: item.product_id.clone(),
            batch_id: item.batch_id.clone(),
            units,
            sale_quantity: item.quantity,
            bonus_quantity: item.bonus_quantity,
            bonus_units,
            cost_price,
            is_loose_sale: item.is_loose_sale,
            unit_price,
            discount_percent: item.discount_percent,
            line_total,
            loose_remaining_after,
            strips_opened,
            pack_size,
        });
    }
    subtotal = money(subtotal);

    let tax_rate = tx.tax_rate().await?;
    if !tax_rate.is_finite() || !(0.0..=100.0).contains(&tax_rate) {
        return Err("Invalid configured tax rate".into());
    }
    let tax_amount = money(subtotal * tax_rate / 100.0);
    let order_discount = money(request.order_discount);
    if order_discount > subtotal + tax_amount {
        return Err("Order discount exceeds sale amount".into());
    }
    let net_amount = money(subtotal + tax_amount - order_discount);
    // Legacy callers without a tender amount mean exact payment. The POS sends it explicitly.
    let received_amount = if request.payment_method == "cash" {
        money(request.received_amount.unwrap_or(net_amount))
    } else if request.payment_method == "credit" {
        0.0
    } else {
        net_amount
    };
    if !received_amount.is_finite() {
        return Err("Invalid received amount".into());
    }
    if request.payment_method != "credit" && received_amount < net_amount {
        return Err("Cash received is less than the sale total".into());
    }
    let change_amount = if request.payment_method == "credit" {
        0.0
    } else {
        money(received_amount - net_amount)
    };
    if money(request.expected_subtotal) != subtotal
        || money(request.expected_tax_amount) != tax_amount
        || money(request.expected_net_amount) != net_amount
    {
        return Err("Sale total changed; refresh the cart before checkout".into());
    }
    let invoice_id = Uuid::new_v4().to_string();
    // Allocate within the sale transaction, so cancelled/failed sales consume no number.
    let next = tx.next_invoice_number().await?;
    let invoice_number = next.to_string();

    if request.payment_method == "credit" {
        let id = request
            .customer_id
            .as_deref()
            .ok_or("Select a registered customer")?;
        let credited = tx
            .add_customer_credit(
                id,
                net_amount,
                &request.timestamp,
                (net_amount * 100.0).round() as i64,
            )
            .await?;
        if !credited {
            return Err("Credit limit exceeded or customer unavailable. Collect a payment or ask a manager to review the limit.".into());
        }
        tx.insert_customer_ledger(
            id,
            &invoice_id,
            (net_amount * 100.0).round() as i64,
            &request.cashier_id,
            &invoice_number,
        )
        .await?;
    }
    tx.insert_invoice(
        &invoice_id,
        &invoice_number,
        request.customer_id.as_deref(),
        &request.cashier_id,
        &shift_id,
        request
            .patient_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
        request
            .doctor_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
        request
            .prescription_note
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
        &request.timestamp,
        subtotal,
        tax_amount,
        order_discount,
        net_amount,
        &request.payment_method,
        request
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
        received_amount,
        change_amount,
        previous_balance,
    )
    .await?;

    if let Some(source) = &request.source_document_id {
        let doc = tx
            .source_document(source)
            .await?
            .ok_or("Source estimate or pre-order is no longer open")?;
        if doc.customer_id != request.customer_id {
            return Err("The sale customer must match the source document".into());
        }
        if doc.kind == "estimate" {
            if let Some(due) = doc.due_date {
                if due < chrono::Local::now().format("%Y-%m-%d").to_string() {
                    return Err(
                        "Estimate has expired; update its validity date before checkout".into(),
                    );
                }
            }
        }
        let source_lines = tx.source_lines(source).await?;
        let mut units = std::collections::HashMap::<String, i64>::new();
        for line in &priced {
            *units.entry(line.product_id.clone()).or_default() += line.units;
        }
        if units.len() != source_lines.len()
            || source_lines
                .iter()
                .any(|(product_id, quantity)| units.get(product_id).copied() != Some(*quantity))
        {
            return Err(
                "Sale quantities must match the source document; edit the document first".into(),
            );
        }
        let converted = tx
            .convert_source(source, &invoice_id, &request.timestamp)
            .await?;
        if !converted {
            return Err("Source document was already converted".into());
        }
    }

    for item in priced {
        let updated = tx
            .update_stock(
                &item.batch_id,
                item.units,
                item.loose_remaining_after,
                &request.timestamp,
            )
            .await?;

        if !updated {
            return Err("Unavailable or expired batch".into());
        }
        if item.strips_opened > 0 {
            tx.insert_loose_break(
                &invoice_id,
                &item.product_id,
                &item.batch_id,
                &request.cashier_id,
                item.strips_opened,
                item.pack_size,
                item.units,
                &request.timestamp,
            )
            .await?;
        }
        tx.insert_sale_item(&invoice_id, &item, &request.timestamp)
            .await?;
        tx.insert_stock_movement(&invoice_id, &item, &request.cashier_id, &request.timestamp)
            .await?;
    }

    tx.update_invoice_snapshots(&invoice_id).await?;
    tx.update_item_snapshots(&invoice_id).await?;
    let controlled_count = tx.controlled_item_count(&invoice_id).await?;
    if controlled_count > 0 {
        tx.insert_controlled_sale_audit(
            &invoice_id,
            &request.cashier_id,
            &request.timestamp,
            &invoice_number,
            controlled_count,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(CheckoutReceipt {
        invoice_id,
        invoice_number,
        subtotal,
        tax_amount,
        discount_amount: order_discount,
        net_amount,
        received_amount,
        change_amount,
    })
}
