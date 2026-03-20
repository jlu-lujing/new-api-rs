#[derive(Default)]
pub struct TokenEstimator;

impl TokenEstimator {
    pub fn estimate_text_tokens(&self, text: &str) -> usize {
        text.split_whitespace().count()
    }

    pub fn estimate_chars_tokens(&self, text: &str, chars_per_token: usize) -> usize {
        if chars_per_token == 0 {
            return 0;
        }
        text.chars().count().div_ceil(chars_per_token)
    }
}
