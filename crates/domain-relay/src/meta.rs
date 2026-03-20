use crate::model::ResolvedModel;
use kernel::{RetryClass, StreamMode};
use provider_core::{NormalizedHeaders, OperationKind, ProviderInvokeOptions};

pub fn provider_headers(operation: OperationKind, model: &ResolvedModel) -> NormalizedHeaders {
    let mut headers = NormalizedHeaders::new();
    headers.insert(
        "x-newapi-operation".into(),
        format!("{:?}", operation).to_lowercase(),
    );
    headers.insert("x-newapi-model-requested".into(), model.requested.clone());
    headers.insert("x-newapi-model-upstream".into(), model.upstream.clone());
    headers
}

pub fn provider_options(stream_mode: StreamMode) -> ProviderInvokeOptions {
    ProviderInvokeOptions {
        stream_mode,
        timeout_ms: Some(stream_timeout(stream_mode)),
        retry_hint: RetryClass::SameChannel,
    }
}

fn stream_timeout(stream_mode: StreamMode) -> u64 {
    match stream_mode {
        StreamMode::Sse | StreamMode::WebSocket => 120_000,
        _ => 30_000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ResolvedModel;
    use provider_core::OperationKind;

    #[test]
    fn headers_include_operation_and_model() {
        let model = ResolvedModel {
            requested: "gpt-4.1".into(),
            upstream: "gpt-4.1".into(),
        };
        let headers = provider_headers(OperationKind::ChatCompletions, &model);
        assert_eq!(headers["x-newapi-operation"], "chatcompletions");
        assert_eq!(headers["x-newapi-model-requested"], "gpt-4.1");
        assert_eq!(headers["x-newapi-model-upstream"], "gpt-4.1");
    }

    #[test]
    fn options_use_longer_timeout_for_streams() {
        let opts = provider_options(StreamMode::Sse);
        assert_eq!(opts.timeout_ms, Some(120_000));
        let opts = provider_options(StreamMode::None);
        assert_eq!(opts.timeout_ms, Some(30_000));
    }
}
