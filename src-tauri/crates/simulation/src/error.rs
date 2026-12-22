use std::fmt::{Display, Formatter};

#[derive(Debug, Clone)]
pub struct SimulationError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl SimulationError {
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        retryable: bool,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
        }
    }

    pub(crate) fn io(context: &str, error: impl Display) -> Self {
        Self::new(
            "SIMULATION_IO_FAILED",
            format!("{context}：{error}"),
            true,
        )
    }
}

impl Display for SimulationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SimulationError {}
