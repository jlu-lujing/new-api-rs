#[derive(Default)]
pub struct CompatTransformers;

impl CompatTransformers {
    pub fn passthrough_json(&self, raw: &str) -> String {
        raw.to_string()
    }

    pub fn normalize_model_name(&self, model: &str) -> String {
        model.trim().to_string()
    }
}
