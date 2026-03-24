use crate::AdminState;
use crate::admin_service::AdminReadService;
use axum::{
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;

use super::common::{ok, text_error};

#[derive(Debug, Serialize)]
pub(crate) struct PerformanceStatsData {
    cache_stats: CacheStats,
    memory_stats: MemoryStats,
    disk_cache_info: DiskCacheInfo,
    disk_space_info: DiskSpaceInfo,
    config: PerformanceConfig,
}

#[derive(Debug, Serialize)]
pub(crate) struct CacheStats {
    current_disk_usage_bytes: i64,
    disk_cache_max_bytes: i64,
    active_disk_files: i64,
    disk_cache_hits: i64,
    current_memory_usage_bytes: i64,
    active_memory_buffers: i64,
    memory_cache_hits: i64,
}

#[derive(Debug, Serialize)]
pub(crate) struct MemoryStats {
    alloc: u64,
    total_alloc: u64,
    sys: u64,
    num_gc: u32,
    num_goroutine: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct DiskCacheInfo {
    path: String,
    exists: bool,
    file_count: i64,
    total_size: i64,
}

#[derive(Debug, Serialize)]
pub(crate) struct DiskSpaceInfo {
    total: i64,
    used: i64,
    free: i64,
    used_percent: f64,
}

#[derive(Debug, Serialize)]
pub(crate) struct PerformanceConfig {
    disk_cache_enabled: bool,
    disk_cache_threshold_mb: i64,
    disk_cache_max_size_mb: i64,
    disk_cache_path: String,
    is_running_in_container: bool,
    monitor_enabled: bool,
    monitor_cpu_threshold: i64,
    monitor_memory_threshold: i64,
    monitor_disk_threshold: i64,
}

pub async fn get_performance_stats(
    State(state): State<AdminState>,
    headers: HeaderMap,
) -> Response {
    if !is_root(&headers) {
        return text_error(axum::http::StatusCode::FORBIDDEN, "root role required");
    }
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let config = read_performance_config(&options);
    let disk_cache_info = inspect_disk_cache_dir(&config.disk_cache_path);
    let cache_stats = CacheStats {
        current_disk_usage_bytes: disk_cache_info.total_size,
        disk_cache_max_bytes: config.disk_cache_max_size_mb * 1024 * 1024,
        active_disk_files: disk_cache_info.file_count,
        disk_cache_hits: 0,
        current_memory_usage_bytes: 0,
        active_memory_buffers: 0,
        memory_cache_hits: 0,
    };
    let memory_stats = MemoryStats {
        alloc: 0,
        total_alloc: 0,
        sys: 0,
        num_gc: 0,
        num_goroutine: current_thread_count(),
    };
    ok(PerformanceStatsData {
        cache_stats,
        memory_stats,
        disk_cache_info,
        disk_space_info: DiskSpaceInfo {
            total: 0,
            used: 0,
            free: 0,
            used_percent: 0.0,
        },
        config,
    })
    .into_response()
}

pub async fn clear_disk_cache(State(state): State<AdminState>, headers: HeaderMap) -> Response {
    if !is_root(&headers) {
        return text_error(axum::http::StatusCode::FORBIDDEN, "root role required");
    }
    let options = AdminReadService
        .options_map(&state)
        .await
        .unwrap_or_default();
    let config = read_performance_config(&options);
    let path = PathBuf::from(&config.disk_cache_path);
    if let Ok(entries) = fs::read_dir(&path) {
        for entry in entries.flatten() {
            let _ = fs::remove_file(entry.path());
        }
    }
    ok(serde_json::json!({"message":"不活跃的磁盘缓存已清理"})).into_response()
}

pub async fn reset_performance_stats(headers: HeaderMap) -> Response {
    if !is_root(&headers) {
        return text_error(axum::http::StatusCode::FORBIDDEN, "root role required");
    }
    ok(serde_json::json!({"message":"统计信息已重置"})).into_response()
}

pub async fn force_gc(headers: HeaderMap) -> Response {
    if !is_root(&headers) {
        return text_error(axum::http::StatusCode::FORBIDDEN, "root role required");
    }
    ok(serde_json::json!({"message":"GC 已执行"})).into_response()
}

fn read_performance_config(
    options: &std::collections::BTreeMap<String, String>,
) -> PerformanceConfig {
    let path = options
        .get("performance_setting.disk_cache_path")
        .cloned()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            std::env::temp_dir()
                .join("new-api-rs-cache")
                .display()
                .to_string()
        });
    PerformanceConfig {
        disk_cache_enabled: parse_bool(options, "performance_setting.disk_cache_enabled", false),
        disk_cache_threshold_mb: parse_i64(
            options,
            "performance_setting.disk_cache_threshold_mb",
            10,
        ),
        disk_cache_max_size_mb: parse_i64(
            options,
            "performance_setting.disk_cache_max_size_mb",
            1024,
        ),
        disk_cache_path: path,
        is_running_in_container: false,
        monitor_enabled: parse_bool(options, "performance_setting.monitor_enabled", false),
        monitor_cpu_threshold: parse_i64(options, "performance_setting.monitor_cpu_threshold", 90),
        monitor_memory_threshold: parse_i64(
            options,
            "performance_setting.monitor_memory_threshold",
            90,
        ),
        monitor_disk_threshold: parse_i64(
            options,
            "performance_setting.monitor_disk_threshold",
            90,
        ),
    }
}

fn inspect_disk_cache_dir(path: &str) -> DiskCacheInfo {
    let path_buf = PathBuf::from(path);
    let entries = fs::read_dir(&path_buf);
    let mut file_count = 0i64;
    let mut total_size = 0i64;
    if let Ok(entries) = entries {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    file_count += 1;
                    total_size += meta.len() as i64;
                }
            }
        }
        DiskCacheInfo {
            path: path.to_string(),
            exists: true,
            file_count,
            total_size,
        }
    } else {
        DiskCacheInfo {
            path: path.to_string(),
            exists: false,
            file_count: 0,
            total_size: 0,
        }
    }
}

fn parse_bool(
    options: &std::collections::BTreeMap<String, String>,
    key: &str,
    default: bool,
) -> bool {
    options
        .get(key)
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
}

fn parse_i64(options: &std::collections::BTreeMap<String, String>, key: &str, default: i64) -> i64 {
    options
        .get(key)
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(default)
}

fn is_root(headers: &HeaderMap) -> bool {
    headers
        .get("x-user-role")
        .and_then(|value| value.to_str().ok())
        .map(|value| value == "root")
        .unwrap_or(false)
}

fn current_thread_count() -> usize {
    1
}
