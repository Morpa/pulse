use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Monitor {
    pub id: i64,
    pub url: String,
    pub is_up: Option<bool>,
    pub status_code: Option<i32>,
    pub response_ms: Option<i32>,
    pub checked_secs_ago: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMonitor {
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Up,
    Down,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Up => "Up",
            Self::Down => "Down",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Pending => 0x9CA3AF,
            Self::Up => 0x22C55E,
            Self::Down => 0xEF4444,
        }
    }
}

impl Monitor {
    pub fn status(&self) -> Status {
        match self.is_up {
            None => Status::Pending,
            Some(true) => Status::Up,
            Some(false) => Status::Down,
        }
    }

    pub fn detail(&self) -> String {
        let Some(secs) = self.checked_secs_ago else {
            return "wainting for the first check...".to_string();
        };

        let ago = if secs < 60 {
            format!("{secs}s ago")
        } else {
            format!("{}m ago", secs / 60)
        };

        match (self.status(), self.status_code) {
            (Status::Up, _) => format!("{} ms • {ago}", self.response_ms.unwrap_or(0)),
            (Status::Down, Some(code)) => format!("HTTP {code}"),
            (Status::Down, None) => format!("no response • {ago}"),
            (Status::Pending, _) => "wanting for the first check...".to_string(),
        }
    }
}

pub fn count_up(monitors: &[Monitor]) -> usize {
    monitors
        .iter()
        .filter(|monitor| monitor.status() == Status::Up)
        .count()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
}
