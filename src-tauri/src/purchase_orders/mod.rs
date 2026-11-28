pub mod commands;
pub mod dto;
pub mod repository;
pub mod service;

#[path = "../purchase_orders.rs"]
pub(crate) mod legacy;

pub use dto::{
    OrderLine, OrderReceipt, ProductSearchResult, PurchaseReceiptResponse, ReceiptLine,
    ReceiveItemDetail, ReceiveOrderRequest, ReceivePurchaseRequest, SaveOrderRequest,
};
pub(crate) use legacy::{
    authorized_user, cancel_order, receive_order, receive_order_in_transaction, save_order,
};
