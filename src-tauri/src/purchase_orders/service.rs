//! Purchase order, receiving, and invoice business workflows.
use crate::error::{AppError, AppResult};
use crate::purchase_orders::dto::{
    OrderReceipt, PurchaseReceiptResponse, ReceiptLine, ReceiveOrderRequest,
    ReceivePurchaseRequest, SaveOrderRequest,
};
use crate::purchase_orders::repository::PurchaseTransaction;
use sqlx::{Pool, Sqlite};
use std::collections::HashSet;
use uuid::Uuid;

fn money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub(crate) async fn authorized_user(
    tx: &mut PurchaseTransaction<'_>,
    user_id: &str,
) -> AppResult<()> {
    let role = tx
        .user_role(user_id)
        .await?
        .ok_or("User account is unavailable")?;
    if !matches!(role.as_str(), "admin" | "manager") {
        return Err(AppError::Forbidden(
            "This account cannot manage purchase orders".into(),
        ));
    }
    Ok(())
}

fn valid_date(value: &str) -> bool {
    value.len() == 10
        && value.bytes().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

pub(crate) async fn cancel_order(pool: &Pool<Sqlite>, actor: &str, po_id: &str) -> AppResult<()> {
    let mut tx = PurchaseTransaction::begin(pool).await?;
    authorized_user(&mut tx, actor).await?;
    if !tx.cancel_order(po_id).await? {
        return Err(AppError::Conflict(
            "Purchase order cannot be cancelled".into(),
        ));
    }
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn save_order(
    pool: &Pool<Sqlite>,
    request: SaveOrderRequest,
) -> AppResult<OrderReceipt> {
    if !matches!(request.status.as_str(), "draft" | "sent")
        || !valid_date(&request.order_date)
        || request.items.is_empty()
    {
        return Err(AppError::from_legacy(
            "Invalid purchase order details".into(),
        ));
    }
    if let Some(expected) = &request.expected_delivery_date {
        if !valid_date(expected) {
            return Err(AppError::from_legacy(
                "Invalid expected delivery date".into(),
            ));
        }
    }
    if !request.discount_amount.is_finite()
        || request.discount_amount < 0.0
        || !request.shipping_cost.is_finite()
        || request.shipping_cost < 0.0
        || money(request.discount_amount) != request.discount_amount
        || money(request.shipping_cost) != request.shipping_cost
    {
        return Err(AppError::from_legacy(
            "Invalid order discount or shipping cost".into(),
        ));
    }
    let mut tx = PurchaseTransaction::begin(pool).await?;
    authorized_user(&mut tx, &request.user_id).await?;
    if !tx.supplier_is_active(&request.supplier_id).await? {
        return Err(AppError::NotFound("Supplier is unavailable".into()));
    }

    let mut subtotal = 0.0;
    let mut tax_amount = 0.0;
    let mut priced_lines = Vec::with_capacity(request.items.len());
    for line in &request.items {
        if line.quantity_ordered <= 0
            || !line.unit_cost.is_finite()
            || line.unit_cost < 0.0
            || !line.tax_rate.is_finite()
            || !(0.0..=100.0).contains(&line.tax_rate)
            || !line.discount_percent.is_finite()
            || !(0.0..=100.0).contains(&line.discount_percent)
        {
            return Err(AppError::from_legacy("Invalid purchase order line".into()));
        }
        if !tx.product_is_active(&line.product_id).await? {
            return Err(AppError::NotFound("A product is unavailable".into()));
        }
        let base = money(line.quantity_ordered as f64 * line.unit_cost);
        let discounted = money(base * (1.0 - line.discount_percent / 100.0));
        let tax = money(discounted * line.tax_rate / 100.0);
        if !discounted.is_finite() || !tax.is_finite() {
            return Err(AppError::from_legacy("Invalid purchase order total".into()));
        }
        subtotal += discounted;
        tax_amount += tax;
        priced_lines.push(money(discounted + tax));
    }
    subtotal = money(subtotal);
    tax_amount = money(tax_amount);
    if request.discount_amount > subtotal {
        return Err(AppError::from_legacy(
            "Order discount cannot exceed subtotal".into(),
        ));
    }
    let total_amount =
        money(subtotal + tax_amount - request.discount_amount + request.shipping_cost);
    if !total_amount.is_finite() || total_amount < 0.0 {
        return Err(AppError::from_legacy("Invalid purchase order total".into()));
    }

    let (id, po_number) = if let Some(id) = &request.po_id {
        let current = tx
            .order_for_edit(id)
            .await?
            .ok_or("Purchase order not found")?;
        if !matches!(current.1.as_str(), "draft" | "sent") {
            return Err(AppError::Conflict(
                "A received or cancelled order cannot be edited".into(),
            ));
        }
        let received = tx.received_quantity(id).await?;
        if received > 0 {
            return Err(AppError::Conflict(
                "An order with received stock cannot be edited".into(),
            ));
        }
        tx.update_order(
            id,
            &request.supplier_id,
            &request.order_date,
            request.expected_delivery_date.as_deref(),
            &request.status,
            subtotal,
            tax_amount,
            request.discount_amount,
            request.shipping_cost,
            total_amount,
            request.notes.as_deref(),
            &request.timestamp,
        )
        .await?;
        tx.delete_order_items(id).await?;
        (id.clone(), current.0)
    } else {
        let id = Uuid::new_v4().to_string();
        let po_number = format!("PO{}-{}", &request.order_date[..4], Uuid::new_v4().simple());
        tx.insert_order(
            &id,
            &po_number,
            &request.supplier_id,
            &request.order_date,
            request.expected_delivery_date.as_deref(),
            &request.status,
            subtotal,
            tax_amount,
            request.discount_amount,
            request.shipping_cost,
            total_amount,
            request.notes.as_deref(),
            &request.user_id,
            &request.timestamp,
        )
        .await?;
        (id, po_number)
    };

    for (line, line_total) in request.items.iter().zip(priced_lines) {
        tx.insert_order_item(
            &Uuid::new_v4().to_string(),
            &id,
            line,
            line_total,
            &request.timestamp,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(OrderReceipt {
        id,
        po_number,
        total_amount,
    })
}

pub(crate) async fn receive_order(
    pool: &Pool<Sqlite>,
    request: ReceiveOrderRequest,
) -> AppResult<String> {
    let mut tx = PurchaseTransaction::begin(pool).await?;
    let status = receive_order_in_transaction(&mut tx, &request, None).await?;
    tx.commit().await?;
    Ok(status)
}

pub(crate) async fn receive_order_in_transaction(
    tx: &mut PurchaseTransaction<'_>,
    request: &ReceiveOrderRequest,
    details: Option<&[crate::models::enhanced_purchase_receipt::ReceiveItemDetail]>,
) -> AppResult<String> {
    if request.items.is_empty() {
        return Err(AppError::from_legacy("Enter a quantity to receive".into()));
    }
    let mut seen = HashSet::new();
    authorized_user(tx, &request.user_id).await?;
    let current_status = tx
        .receiving_order_status(&request.po_id)
        .await?
        .ok_or("Purchase order not found")?;
    if !matches!(current_status.as_str(), "sent" | "partial") {
        return Err(AppError::Conflict(
            "Only sent or partial orders can receive stock".into(),
        ));
    }

    for line in &request.items {
        if line.quantity <= 0
            || line.batch_number.trim().is_empty()
            || !seen.insert(&line.po_item_id)
        {
            return Err(AppError::from_legacy(
                "Invalid or duplicate receipt line".into(),
            ));
        }
        if !valid_date(&line.expiry_date) {
            return Err(AppError::from_legacy("Invalid expiry date".into()));
        }
        if !tx.expiry_is_future(&line.expiry_date).await? {
            return Err(AppError::from_legacy(
                "Expiry date must be in the future".into(),
            ));
        }
        let item = tx
            .order_item(&line.po_item_id, &request.po_id)
            .await?
            .ok_or("Purchase order item not found")?;
        if line.quantity > item.quantity_ordered - item.quantity_received {
            return Err(AppError::from_legacy(
                "Receipt quantity exceeds remaining order quantity".into(),
            ));
        }
        let product_id = item.product_id;
        let detail = details.and_then(|items| {
            items
                .iter()
                .find(|detail| detail.po_item_id == line.po_item_id)
        });
        if detail.is_some_and(|detail| detail.product_id != product_id) {
            return Err(AppError::from_legacy(
                "Receipt product does not match the order line".into(),
            ));
        }
        let stock_quantity = line
            .quantity
            .checked_add(detail.map_or(0, |detail| detail.bonus_quantity))
            .ok_or("Receipt quantity is too large")?;
        let unit_cost = detail.map_or(item.unit_cost, |detail| detail.unit_cost);
        let existing_batch = tx
            .batch_by_number(&product_id, line.batch_number.trim())
            .await?;
        let batch_id = if let Some((id, expiry)) = existing_batch {
            if expiry != line.expiry_date {
                return Err(AppError::Conflict(
                    "Existing batch has a different expiry date".into(),
                ));
            }
            tx.add_batch_stock(&id, stock_quantity, &request.timestamp)
                .await?;
            id
        } else {
            let id = Uuid::new_v4().to_string();
            tx.insert_batch(
                &id,
                &product_id,
                line.batch_number.trim(),
                &line.expiry_date,
                stock_quantity,
                unit_cost,
                &request.timestamp,
            )
            .await?;
            id
        };
        if let Some(detail) = detail {
            tx.update_product_prices(
                &product_id,
                detail.sale_price,
                detail.unit_cost,
                &request.timestamp,
            )
            .await?;
        }
        if !tx
            .receive_order_line(&line.po_item_id, &request.po_id, line.quantity)
            .await?
        {
            return Err(AppError::from_legacy(
                "Receipt quantity exceeds remaining order quantity".into(),
            ));
        }
        tx.insert_stock_movement(
            &product_id,
            &batch_id,
            stock_quantity,
            &request.po_id,
            &request.user_id,
            &request.timestamp,
        )
        .await?;
    }

    let (ordered, received) = tx.order_receiving_totals(&request.po_id).await?;
    let status = if received == ordered {
        "received"
    } else {
        "partial"
    };
    tx.set_order_receiving_status(&request.po_id, status, &request.user_id, &request.timestamp)
        .await?;
    Ok(status.to_string())
}

pub(crate) async fn receive_detailed(
    pool: &Pool<Sqlite>,
    mut request: ReceivePurchaseRequest,
) -> AppResult<PurchaseReceiptResponse> {
    let percent = |value: f64| value.is_finite() && (0.0..=100.0).contains(&value);
    if request.supplier_bill_number.trim().is_empty()
        || !percent(request.invoice_discount_percent)
        || !percent(request.invoice_advance_tax_percent)
        || !request.invoice_discount_flat.is_finite()
        || request.invoice_discount_flat < 0.0
        || request.payment_amount != 0.0
    {
        return Err(AppError::from_legacy(
            "Enter valid invoice details. Record payments in Supplier Ledger.".into(),
        ));
    }
    if request.items.is_empty()
        || request.items.iter().any(|item| {
            item.quantity <= 0
                || item.bonus_quantity < 0
                || !item.unit_cost.is_finite()
                || item.unit_cost < 0.0
                || !item.sale_price.is_finite()
                || item.sale_price < 0.0
                || !percent(item.discount_percent)
                || !percent(item.advance_tax_percent)
        })
    {
        return Err(AppError::from_legacy(
            "Invalid purchase receipt prices, bonus or taxes".into(),
        ));
    }
    let now = chrono::Utc::now().to_rfc3339();
    let mut tx = PurchaseTransaction::begin(pool).await?;
    let received_date = request
        .receive_date
        .clone()
        .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    if !tx.receipt_date_is_valid(&received_date).await? {
        return Err(AppError::from_legacy(
            "Enter a valid receipt date that is not in the future".into(),
        ));
    }
    let mut subtotal = 0.0;
    let mut lines = Vec::new();
    for item in &request.items {
        let base = money(item.quantity as f64 * item.unit_cost);
        let discount = money(base * item.discount_percent / 100.0);
        let tax = money((base - discount) * item.advance_tax_percent / 100.0);
        let total = money(base - discount + tax);
        if !total.is_finite() {
            return Err(AppError::from_legacy("Invalid receipt total".into()));
        }
        subtotal += total;
        lines.push((discount, tax, total));
    }
    subtotal = money(subtotal);
    let discount = if request.invoice_discount_flat > 0.0 {
        money(request.invoice_discount_flat)
    } else {
        money(subtotal * request.invoice_discount_percent / 100.0)
    };
    if discount > subtotal {
        return Err(AppError::from_legacy(
            "Invoice discount exceeds subtotal".into(),
        ));
    }
    let tax = money((subtotal - discount) * request.invoice_advance_tax_percent / 100.0);
    let net = money(subtotal - discount + tax);
    if !net.is_finite() {
        return Err(AppError::from_legacy("Invalid invoice total".into()));
    }
    let direct_invoice = request.po_id.is_empty();
    // A direct invoice creates its backing order and stock receipt in this same transaction.
    // No draft or sent order is exposed if any later invoice or batch validation fails.
    if request.po_id.is_empty() {
        authorized_user(&mut tx, &request.user_id).await?;
        let supplier_id = request
            .supplier_id
            .as_deref()
            .ok_or("Select a distributor")?;
        if !tx.supplier_is_active(supplier_id).await? {
            return Err(AppError::NotFound(
                "The selected distributor is unavailable".into(),
            ));
        }
        let submission_id = request
            .submission_id
            .as_deref()
            .ok_or("Refresh before saving this invoice")?;
        let invoice_id = uuid::Uuid::parse_str(submission_id)
            .map_err(|_| "Invalid invoice submission identifier")?;
        let id = invoice_id.to_string();
        if tx.order_id_exists(&id).await? {
            return Err(AppError::Conflict(
                "This invoice was already saved. Open Purchase Register to review it.".into(),
            ));
        }
        let reference = format!("PUR-{}", invoice_id.simple());
        tx.insert_direct_order(
            &id,
            &reference,
            supplier_id,
            &received_date,
            subtotal,
            tax,
            discount,
            net,
            &request.user_id,
            &now,
        )
        .await?;
        request.po_id = id;
        for (item, (_, _, total)) in request.items.iter_mut().zip(&lines) {
            if !tx.product_is_active(&item.product_id).await? {
                return Err(AppError::NotFound(
                    "A selected product is unavailable".into(),
                ));
            }
            item.po_item_id = uuid::Uuid::new_v4().to_string();
            tx.insert_direct_order_item(&item.po_item_id, &request.po_id, item, *total, &now)
                .await?;
        }
    }
    let receipt = ReceiveOrderRequest {
        po_id: request.po_id.clone(),
        user_id: request.user_id.clone(),
        timestamp: now.clone(),
        items: request
            .items
            .iter()
            .map(|item| ReceiptLine {
                po_item_id: item.po_item_id.clone(),
                quantity: item.quantity,
                batch_number: item.batch_number.clone(),
                expiry_date: item.expiry_date.clone(),
            })
            .collect(),
    };
    receive_order_in_transaction(&mut tx, &receipt, Some(&request.items)).await?;
    let sequence = tx.next_receipt_sequence().await?;
    let invoice = format!("PI-{:06}", sequence);
    if direct_invoice {
        tx.rename_direct_order(&request.po_id, &invoice).await?;
    }
    let id = uuid::Uuid::new_v4().to_string();
    tx.insert_receipt(
        &id,
        &request.po_id,
        &request.user_id,
        &received_date,
        request.supplier_bill_number.trim(),
        &invoice,
        request.invoice_discount_percent,
        discount,
        request.invoice_advance_tax_percent,
        tax,
        net,
        subtotal,
        &now,
    )
    .await?;
    for (item, (discount, tax, total)) in request.items.iter().zip(lines) {
        let margin = if item.unit_cost > 0.0 {
            money((item.sale_price - item.unit_cost) / item.unit_cost * 100.0)
        } else {
            0.0
        };
        tx.insert_receipt_item(&id, &item, discount, tax, total, margin, &now)
            .await?;
    }
    tx.commit().await?;
    Ok(PurchaseReceiptResponse {
        id,
        invoice_number: invoice,
        net_payable: net,
        balance: net,
    })
}
