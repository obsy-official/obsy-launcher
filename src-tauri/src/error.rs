use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    AlreadyRunning,
    InvalidInput,
    NotFound,
    DiskSpace,
    Network,
    Integrity,
    Java,
    Storage,
    Internal,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_mb: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_mb: Option<u64>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            message: message.into(),
            retryable,
            required_mb: None,
            available_mb: None,
        }
    }

    pub fn disk_space(required_mb: u64, available_mb: u64) -> Self {
        Self {
            code: ErrorCode::DiskSpace,
            message: format!(
                "Insufficient disk space: need {} MB, available {} MB",
                required_mb, available_mb
            ),
            retryable: false,
            required_mb: Some(required_mb),
            available_mb: Some(available_mb),
        }
    }

    pub fn already_running() -> Self {
        Self::new(
            ErrorCode::AlreadyRunning,
            "Игра уже запускается или запущена",
            false,
        )
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl From<String> for ApiError {
    fn from(message: String) -> Self {
        Self::new(ErrorCode::Internal, message, false)
    }
}

impl From<&str> for ApiError {
    fn from(message: &str) -> Self {
        Self::new(ErrorCode::Internal, message, false)
    }
}
