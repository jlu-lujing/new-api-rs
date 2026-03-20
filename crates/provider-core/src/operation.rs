use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderKind {
    OpenAiCompatible,
    Anthropic,
    Gemini,
    Platform,
    Domestic,
    Task,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationKind {
    ListModels,
    RetrieveModel,
    ChatCompletions,
    LegacyCompletions,
    Responses,
    ResponsesCompact,
    Messages,
    Embeddings,
    Images,
    AudioTranscription,
    AudioTranslation,
    AudioSpeech,
    Rerank,
    Moderation,
    Realtime,
    AsyncTaskSubmit,
    AsyncTaskFetch,
}
