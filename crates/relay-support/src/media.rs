use kernel::{AppError, AppResult};

#[derive(Default)]
pub struct MediaNormalizer;

impl MediaNormalizer {
    pub fn normalize_content_type(&self, content_type: &str) -> String {
        content_type.trim().to_ascii_lowercase()
    }
}

pub fn validate_payload_size(size: usize, max: usize) -> AppResult<()> {
    if size > max {
        return Err(AppError::InvalidInput(format!(
            "payload too large: {size} > {max}"
        )));
    }
    Ok(())
}
