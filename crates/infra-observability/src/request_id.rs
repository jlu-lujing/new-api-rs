use kernel::RequestId;
use std::{
    fmt,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug)]
pub enum RequestIdError {
    TimeUnavailable,
}

impl fmt::Display for RequestIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequestIdError::TimeUnavailable => write!(f, "system time is before UNIX_EPOCH"),
        }
    }
}

impl std::error::Error for RequestIdError {}

pub struct RequestIdGenerator {
    prefix: &'static str,
    counter: AtomicU64,
}

impl RequestIdGenerator {
    pub fn new(prefix: &'static str) -> Self {
        Self {
            prefix,
            counter: AtomicU64::new(1),
        }
    }

    pub fn next(&self) -> Result<RequestId, RequestIdError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| RequestIdError::TimeUnavailable)?;

        let count = self.counter.fetch_add(1, Ordering::Relaxed);
        Ok(RequestId(format!(
            "{}-{}-{}",
            self.prefix,
            now.as_secs(),
            count
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_unique_ids() {
        let generator = RequestIdGenerator::new("svc");
        let first = generator.next().unwrap();
        let second = generator.next().unwrap();
        assert_ne!(first, second);
        assert!(first.0.starts_with("svc-"));
    }
}
