use kernel::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct UsageQuery {
    pub channel_id: i64,
    pub from_unix: i64,
    pub to_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexUsageRecord {
    pub channel_id: i64,
    pub tokens: i64,
    pub requests: i64,
}

#[derive(Default)]
pub struct CodexUsageService;

impl CodexUsageService {
    pub fn query(&self, query: UsageQuery) -> AppResult<Vec<CodexUsageRecord>> {
        if query.to_unix < query.from_unix {
            return Err(AppError::InvalidInput(
                "to_unix must be >= from_unix".to_string(),
            ));
        }
        Ok(vec![CodexUsageRecord {
            channel_id: query.channel_id,
            tokens: (query.to_unix - query.from_unix).max(0),
            requests: 1,
        }])
    }
}

impl CodexUsageRecord {
    pub fn has_usage(&self) -> bool {
        self.tokens > 0 || self.requests > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_query_rejects_inverted_ranges() {
        let service = CodexUsageService;
        let result = service.query(UsageQuery {
            channel_id: 1,
            from_unix: 20,
            to_unix: 10,
        });
        assert!(result.is_err());
    }

    #[test]
    fn usage_query_returns_stub_record() {
        let service = CodexUsageService;
        let result = service
            .query(UsageQuery {
                channel_id: 1,
                from_unix: 10,
                to_unix: 20,
            })
            .unwrap();
        assert_eq!(result.len(), 1);
        assert!(result[0].has_usage());
    }
}
