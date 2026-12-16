use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AppError {
    pub error: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error: code.into(),
            message: message.into(),
            details: None,
        }
    }

    pub fn with_details(
        code: impl Into<String>,
        message: impl Into<String>,
        details: serde_json::Value,
    ) -> Self {
        Self {
            error: code.into(),
            message: message.into(),
            details: Some(details),
        }
    }

    pub fn game_running() -> Self {
        Self::new(
            "GAME_RUNNING",
            "检测到星露谷物语或 SMAPI 正在运行，已阻止修改 Mods 或存档目录。",
        )
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("NOT_FOUND", message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("INVALID_INPUT", message)
    }

    /// V1.5 第一阶段契约占位：命令已注册类型签名，待第二阶段填入完整实现
    pub fn not_implemented(command: &str) -> Self {
        Self::new(
            "NOT_IMPLEMENTED",
            format!("命令 {command} 处于 V1.5 契约占位阶段，尚未实现"),
        )
    }

    pub fn io(err: std::io::Error) -> Self {
        Self::new("IO_ERROR", err.to_string())
    }

    pub fn db(err: rusqlite::Error) -> Self {
        Self::new("DB_ERROR", err.to_string())
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.error, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self::io(value)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(value: rusqlite::Error) -> Self {
        Self::db(value)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        Self::new("INVALID_INPUT", value.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(value: reqwest::Error) -> Self {
        Self::new("NETWORK_ERROR", value.without_url().to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
