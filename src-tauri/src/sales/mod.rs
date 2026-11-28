pub mod commands;
pub mod dto;
pub mod repository;
pub mod service;

#[cfg(test)]
#[path = "../sales.rs"]
pub(crate) mod legacy;

pub use dto::{CheckoutReceipt, CheckoutRequest, SaleItem};
#[cfg(test)]
pub(crate) use legacy::record_sale;
