use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Default)]
pub struct StringCache {
    inner: Arc<RwLock<HashMap<String, String>>>,
}

impl StringCache {
    pub async fn get(&self, key: &str) -> Option<String> {
        self.inner.read().await.get(key).cloned()
    }

    pub async fn insert(&self, key: impl Into<String>, value: impl Into<String>) {
        self.inner.write().await.insert(key.into(), value.into());
    }

    pub async fn remove(&self, key: &str) -> Option<String> {
        self.inner.write().await.remove(key)
    }

    pub async fn replace_all(&self, entries: HashMap<String, String>) {
        *self.inner.write().await = entries;
    }

    pub async fn snapshot(&self) -> HashMap<String, String> {
        self.inner.read().await.clone()
    }

    pub async fn len(&self) -> usize {
        self.inner.read().await.len()
    }
}

#[derive(Debug, Clone, Default)]
pub struct I64CounterCache {
    inner: Arc<RwLock<HashMap<String, i64>>>,
}

impl I64CounterCache {
    pub async fn add(&self, key: impl Into<String>, delta: i64) -> i64 {
        let mut guard = self.inner.write().await;
        let entry = guard.entry(key.into()).or_insert(0);
        *entry += delta;
        *entry
    }

    pub async fn get(&self, key: &str) -> Option<i64> {
        self.inner.read().await.get(key).copied()
    }

    pub async fn drain(&self) -> HashMap<String, i64> {
        std::mem::take(&mut *self.inner.write().await)
    }
}

#[derive(Debug, Clone)]
pub struct AffinityEntry {
    pub value: String,
    pub expires_at: SystemTime,
}

#[derive(Debug, Clone, Default)]
pub struct AffinityCache {
    inner: Arc<RwLock<HashMap<String, AffinityEntry>>>,
}

impl AffinityCache {
    pub async fn put(
        &self,
        key: impl Into<String>,
        value: impl Into<String>,
        ttl: Duration,
    ) {
        let expires_at = SystemTime::now()
            .checked_add(ttl)
            .unwrap_or(SystemTime::now());
        self.inner.write().await.insert(
            key.into(),
            AffinityEntry {
                value: value.into(),
                expires_at,
            },
        );
    }

    pub async fn get(&self, key: &str) -> Option<String> {
        let mut guard = self.inner.write().await;
        match guard.get(key) {
            Some(entry) if entry.expires_at > SystemTime::now() => Some(entry.value.clone()),
            Some(_) => {
                guard.remove(key);
                None
            }
            None => None,
        }
    }

    pub async fn invalidate(&self, key: &str) {
        self.inner.write().await.remove(key);
    }
}

#[derive(Debug, Clone, Default)]
pub struct LocalCaches {
    pub channel_snapshot_cache: StringCache,
    pub option_snapshot_cache: StringCache,
    pub user_group_cache: StringCache,
    pub quota_aggregation_buffer: I64CounterCache,
    pub channel_affinity_cache: AffinityCache,
}

#[derive(Debug, Clone, Default)]
pub struct CacheStore {
    pub redis_enabled: bool,
    pub local: LocalCaches,
}

impl CacheStore {
    pub fn new(redis_enabled: bool) -> Self {
        Self {
            redis_enabled,
            local: LocalCaches::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn string_cache_round_trip() {
        let cache = StringCache::default();
        cache.insert("a", "1").await;
        assert_eq!(cache.get("a").await.as_deref(), Some("1"));
        assert_eq!(cache.len().await, 1);
        cache.remove("a").await;
        assert!(cache.get("a").await.is_none());
    }

    #[tokio::test]
    async fn counter_cache_accumulates_and_drains() {
        let cache = I64CounterCache::default();
        assert_eq!(cache.add("quota:user:1", 10).await, 10);
        assert_eq!(cache.add("quota:user:1", -3).await, 7);
        assert_eq!(cache.get("quota:user:1").await, Some(7));
        let drained = cache.drain().await;
        assert_eq!(drained.get("quota:user:1"), Some(&7));
        assert!(cache.get("quota:user:1").await.is_none());
    }

    #[tokio::test]
    async fn affinity_cache_expires_entries() {
        let cache = AffinityCache::default();
        cache.put("user:model", "channel-1", Duration::from_millis(10)).await;
        assert_eq!(cache.get("user:model").await.as_deref(), Some("channel-1"));
        tokio::time::sleep(Duration::from_millis(15)).await;
        assert!(cache.get("user:model").await.is_none());
    }
}
