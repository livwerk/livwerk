use core::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoreError {
    Arg(String),
    Data(String),
    State(String),
}

impl CoreError {
    pub fn arg(msg: impl Into<String>) -> Self {
        CoreError::Arg(msg.into())
    }
    pub fn data(msg: impl Into<String>) -> Self {
        CoreError::Data(msg.into())
    }
    pub fn state(msg: impl Into<String>) -> Self {
        CoreError::State(msg.into())
    }
    pub fn message(&self) -> &str {
        match self {
            CoreError::Arg(m) | CoreError::Data(m) | CoreError::State(m) => m,
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Arg(m) => write!(f, "参数错误:{m}"),
            CoreError::Data(m) => write!(f, "数据错误:{m}"),
            CoreError::State(m) => write!(f, "状态错误:{m}"),
        }
    }
}

impl std::error::Error for CoreError {}

pub type CoreResult<T> = Result<T, CoreError>;
