use serde_json::{Value, json};

pub fn chat_completion_payload(model: &str, channel: &str, content: &str) -> Value {
    json!({
        "id": format!("chatcmpl-{}", model),
        "object": "chat.completion",
        "model": model,
        "choices": [
            {
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": [
                        {
                            "type": "output_text",
                            "text": content
                        }
                    ],
                    "metadata": {
                        "channel": channel
                    }
                },
                "finish_reason": "stop"
            }
        ],
        "usage": {
            "prompt_tokens": 0,
            "completion_tokens": content.len(),
            "total_tokens": content.len()
        }
    })
}

pub fn responses_payload(model: &str, channel: &str, summary: &str) -> Value {
    json!({
        "id": format!("response-{}", model),
        "object": "response",
        "created_at": 1,
        "status": "completed",
        "model": model,
        "output": [
            {
                "id": "msg_1",
                "type": "message",
                "role": "assistant",
                "content": [
                    {
                        "type": "output_text",
                        "text": summary
                    }
                ],
                "metadata": {
                    "channel": channel
                }
            }
        ],
        "usage": {
            "input_tokens": 0,
            "output_tokens": summary.len(),
            "total_tokens": summary.len()
        }
    })
}

pub fn embeddings_payload(model: &str, vector: &[f32]) -> Value {
    json!({
        "object": "list",
        "data": vector.iter().enumerate().map(|(idx, value)| {
            json!({
                "object": "embedding",
                "index": idx,
                "embedding": [value]
            })
        }).collect::<Vec<_>>(),
        "model": model,
        "usage": {
            "prompt_tokens": vector.len(),
            "total_tokens": vector.len()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_payload_contains_model_and_channel() {
        let payload = chat_completion_payload("gpt-4.1", "primary", "hello");
        assert_eq!(payload["model"], "gpt-4.1");
        assert_eq!(
            payload["choices"][0]["message"]["metadata"]["channel"],
            "primary"
        );
        assert!(payload["usage"]["total_tokens"].is_number());
    }

    #[test]
    fn responses_payload_records_summary() {
        let payload = responses_payload("gpt-4.1", "primary", "summary");
        assert_eq!(payload["output"][0]["content"][0]["text"], "summary");
        assert_eq!(payload["model"], "gpt-4.1");
    }

    #[test]
    fn embeddings_payload_builds_vector_list() {
        let values = vec![0.1f32, 0.2];
        let payload = embeddings_payload("text-embedding-3", &values);
        assert_eq!(payload["data"][0]["index"], 0);
        assert_eq!(
            payload["data"][1]["embedding"][0].as_f64().unwrap(),
            values[1] as f64
        );
    }
}
