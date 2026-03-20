use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub struct WorkerSchedule {
    pub interval: Duration,
    pub enabled: bool,
}

impl Default for WorkerSchedule {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(60),
            enabled: true,
        }
    }
}

impl WorkerSchedule {
    pub fn disabled() -> Self {
        Self {
            interval: Duration::from_secs(60),
            enabled: false,
        }
    }

    pub fn every(interval: Duration) -> Self {
        Self {
            interval,
            enabled: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_helpers_work() {
        let disabled = WorkerSchedule::disabled();
        assert!(!disabled.enabled);

        let custom = WorkerSchedule::every(Duration::from_secs(5));
        assert!(custom.enabled);
        assert_eq!(custom.interval, Duration::from_secs(5));
    }
}
