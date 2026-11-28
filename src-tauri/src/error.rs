use serde::Serialize;
use std::{error::Error, fmt, io};

/// Errors returned by the application boundary. Database details are deliberately
/// hidden from the frontend; operational logs can retain the underlying source.
#[derive(Debug)]
pub enum AppError {
    Validation(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    Database(sqlx::Error),
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    /// Adapts legacy string errors at command boundaries while helpers are migrated.
    pub fn from_legacy(message: String) -> Self {
        let normalized = message.to_ascii_lowercase();
        if normalized.contains("permission denied") || normalized.contains("not permitted") {
            Self::Forbidden(message)
        } else if normalized.contains("please sign in")
            || normalized.contains("account is unavailable")
            || normalized.contains("session locked")
            || normalized.contains("change the default admin password")
        {
            Self::Unauthorized(message)
        } else if normalized.contains("already converted")
            || normalized.contains("credit limit exceeded")
            || normalized.contains("sale total changed")
        {
            Self::Conflict(message)
        } else if normalized.contains("not found")
            || normalized.contains("no longer available")
            || normalized.contains("selected customer is unavailable")
            || normalized.contains("no longer open")
        {
            Self::NotFound(message)
        } else if normalized.contains("invalid")
            || normalized.contains("choose valid")
            || normalized.contains("check the date range")
            || normalized.starts_with("enter a ")
            || normalized.starts_with("check ")
            || normalized.contains("must be no later")
            || normalized.contains("1–5000 rows")
            || normalized.contains("cart is empty")
            || normalized.contains("must be at most")
            || normalized.contains("requires")
            || normalized.contains("has expired")
            || normalized.contains("cannot be sold")
            || normalized.contains("stock balance")
            || normalized.contains("batch stock cannot")
            || normalized.contains("earliest-expiring")
            || normalized.contains("confirm the batch")
            || normalized.contains("sale amount")
            || normalized.contains("sale total")
            || normalized.contains("sale quantities")
            || normalized.contains("cash received")
            || normalized.contains("discount exceeds")
            || normalized.contains("account cannot complete sales")
            || normalized.contains("open your shift")
        {
            Self::Validation(message)
        } else {
            Self::Internal(message)
        }
    }

    pub fn frontend_message(&self) -> String {
        match self {
            Self::Validation(message)
            | Self::NotFound(message)
            | Self::Conflict(message)
            | Self::Internal(message) => message.clone(),
            Self::Unauthorized(message) | Self::Forbidden(message) => message.clone(),
            Self::Database(_) => "A database error occurred. Please try again".into(),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(message)
            | Self::NotFound(message)
            | Self::Conflict(message)
            | Self::Internal(message) => f.write_str(message),
            Self::Unauthorized(message) | Self::Forbidden(message) => f.write_str(message),
            Self::Database(error) => write!(f, "Database error: {error}"),
        }
    }
}

impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            _ => None,
        }
    }
}

// Tauri serializes command errors across IPC. Keeping this as a string preserves
// the existing frontend contract while Rust callers retain typed errors.
impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.frontend_message())
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl From<io::Error> for AppError {
    fn from(error: io::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<&str> for AppError {
    fn from(message: &str) -> Self {
        Self::from_legacy(message.to_owned())
    }
}

impl From<String> for AppError {
    fn from(message: String) -> Self {
        Self::from_legacy(message)
    }
}
