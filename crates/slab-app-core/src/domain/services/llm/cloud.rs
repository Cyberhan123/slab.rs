//! Cloud LLM backend: catalog resolution + genai invocation wrapper.
//!
//! Resolves the requested model id into a genai target ([`ResolvedCloudModel`]) and wraps
//! genai non-streaming / streaming chat calls (including HTTP tracing and sensitive-field
//! redaction). chat and agent/response share cloud access through this module to avoid
//! duplicating genai client construction, request mapping, and HTTP diagnostics.
//!
//! Exposed surface:
//! - [`resolve_cloud_model`] / [`ResolvedCloudModel`]: catalog resolution (with credentials).
//! - [`cloud_chat_completion`] / [`cloud_chat_stream`]: genai non-streaming / streaming
//!   invocation, returning a neutral [`TextGenerationResponse`] / [`CloudTokenStream`] for
//!   the caller to assemble into its own wire format.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use futures::{StreamExt, stream};
use genai::adapter::AdapterKind;
use genai::chat::{
    ChatMessage as GenaiChatMessage, ChatOptions as GenaiChatOptions,
    ChatRequest as GenaiChatRequest, ChatResponseFormat as GenaiChatResponseFormat,
    ChatStreamEvent as GenaiChatStreamEvent, ContentPart as GenaiContentPart,
    JsonSpec as GenaiJsonSpec, MessageContent as GenaiMessageContent,
    ReasoningEffort as GenaiReasoningEffort, Tool as GenaiTool, ToolCall as GenaiToolCall,
    ToolResponse as GenaiToolResponse, Verbosity as GenaiVerbosity,
};
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::{
    Client as GenaiClient, ModelIden as GenaiModelIden, ServiceTarget as GenaiServiceTarget,
    WebConfig,
};
use serde_json::{Value, json};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::context::ModelState;
use crate::domain::models::{
    ChatReasoningEffort, ChatVerbosity, ConversationMessage as DomainConversationMessage,
    ConversationToolCall, ConversationToolFunction, JsonOptions, StructuredOutput,
    TextGenerationResponse, TextGenerationUsage, TextPromptTokensDetails, UnifiedModel,
    UnifiedModelKind,
};
use crate::error::AppCoreError;
use crate::infra::db::ModelStore;
use crate::infra::endpoint::{ensure_http_base_url, join_http_url_path};

type CloudProviderConfig = slab_config::CloudProviderConfig;

// ============ catalog resolution ============

/// Resolved cloud invocation target: provider metadata + remote model id + credentials +
/// genai adapter.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedCloudModel {
    pub(crate) provider_id: String,
    pub(crate) provider_name: String,
    pub(crate) adapter_kind: AdapterKind,
    pub(crate) api_base: String,
    pub(crate) api_key: String,
    pub(crate) remote_model: String,
}

/// Resolve the requested cloud model id into an invocation target. Returns `BadRequest`
/// when the model is absent from the catalog.
pub(crate) async fn resolve_cloud_model(
    state: &ModelState,
    requested_model: &str,
) -> Result<ResolvedCloudModel, AppCoreError> {
    let providers = load_cloud_provider_map(state).await?;
    let Some(model) = find_cloud_catalog_model(state, requested_model).await? else {
        return Err(AppCoreError::BadRequest(format!("unknown cloud model '{}'", requested_model)));
    };
    resolve_cloud_catalog_model(&providers, &model).await
}

// ============ chat adapter routing (api_style + /responses probe) ============

/// How long a successful `/responses` probe stays fresh (the endpoint speaks the Responses API).
const RESPONSES_PROBE_SUCCESS_TTL: Duration = Duration::from_secs(60 * 60);
/// Backoff after an unsupported or failed probe so dead routes are not re-probed on every request.
const RESPONSES_PROBE_FAILURE_BACKOFF: Duration = Duration::from_secs(5 * 60);
/// Bound for a single probe: an unresponsive endpoint must not stall the chat request.
const RESPONSES_PROBE_TIMEOUT: Duration = Duration::from_secs(8);

/// Process-wide probe results, plus a probe lock serializing first-time probes
/// (they are idempotent minimal POSTs, so one global lock is the cheap dedup;
/// TTL hits never take it).
static RESPONSES_PROBE_STATE: OnceLock<ResponsesProbeState> = OnceLock::new();

struct ResponsesProbeState {
    cache: Mutex<HashMap<ResponsesProbeKey, (bool, std::time::Instant)>>,
    probe_lock: tokio::sync::Mutex<()>,
}

/// What a probe result was taken on. The provider alone is not enough: the
/// answer at one address says nothing about the next one the provider is
/// moved to, and nothing clears the cache when the address is edited.
#[derive(Clone, PartialEq, Eq, Hash)]
struct ResponsesProbeKey {
    provider_id: String,
    api_base: String,
}

impl ResponsesProbeKey {
    fn of(provider_id: &str, api_base: &str) -> Self {
        Self { provider_id: provider_id.to_owned(), api_base: api_base.to_owned() }
    }
}

fn responses_probe_state() -> &'static ResponsesProbeState {
    RESPONSES_PROBE_STATE.get_or_init(|| ResponsesProbeState {
        cache: Mutex::new(HashMap::new()),
        probe_lock: tokio::sync::Mutex::new(()),
    })
}

fn with_responses_probe_cache<T>(
    read: impl FnOnce(&mut HashMap<ResponsesProbeKey, (bool, std::time::Instant)>) -> T,
) -> T {
    let state = responses_probe_state();
    let mut cache = state.cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    read(&mut cache)
}

/// Whether a cached probe result is still usable. Successful probes are trusted far longer
/// than failures: route presence is stable, while a failed probe may just be a transient
/// network blip that must not pin a provider to chat/completions for an hour.
fn responses_probe_fresh(supports: bool, age: Duration) -> bool {
    let ttl = if supports { RESPONSES_PROBE_SUCCESS_TTL } else { RESPONSES_PROBE_FAILURE_BACKOFF };
    age < ttl
}

fn responses_probe_cache_get(key: &ResponsesProbeKey) -> Option<bool> {
    with_responses_probe_cache(|cache| {
        cache.get(key).and_then(|&(supports, recorded_at)| {
            responses_probe_fresh(supports, recorded_at.elapsed()).then_some(supports)
        })
    })
}

fn responses_probe_cache_put(key: ResponsesProbeKey, supports: bool) {
    with_responses_probe_cache(|cache| {
        cache.insert(key, (supports, std::time::Instant::now()));
    });
}

/// A `/responses` request the endpoint answered with 404 or 405 contradicts the
/// probe result it was routed by — the provider's address changed without the
/// cache hearing of it. The entry is dropped, so the next request probes again
/// instead of failing against the missing route for an hour.
fn forget_refuted_responses_probe(target: &ResolvedCloudModel, error: &genai::Error) {
    if target.adapter_kind != AdapterKind::OpenAIResp {
        return;
    }
    let route_is_missing = matches!(genai_error_status(error), Some(404 | 405));
    if !route_is_missing {
        return;
    }
    let key = ResponsesProbeKey::of(&target.provider_id, &target.api_base);
    with_responses_probe_cache(|cache| {
        cache.remove(&key);
    });
    warn!(
        provider_id = %target.provider_id,
        api_base = %target.api_base,
        "endpoint has no /responses route; forgetting the probe result so the next request probes again"
    );
}

/// Map a routing resolution plus probe outcome to the concrete chat adapter.
fn adapter_kind_from_probe_result(
    resolution: slab_cloud_provider::AdapterKindResolution,
    supports_responses: bool,
) -> AdapterKind {
    match resolution {
        slab_cloud_provider::AdapterKindResolution::Kind(kind) => kind,
        slab_cloud_provider::AdapterKindResolution::ProbeEndpoint => {
            if supports_responses {
                AdapterKind::OpenAIResp
            } else {
                AdapterKind::OpenAI
            }
        }
    }
}

/// Resolve the chat adapter for a provider: family + `api_style` first, and for `auto` on a
/// custom OpenAI-compatible endpoint, a lazily-probed (TTL-cached) `/responses` capability
/// check. Probe failures are silent — chat/completions is the universal denominator for
/// third-party endpoints.
async fn resolve_chat_adapter_kind(
    provider: &CloudProviderConfig,
    remote_model: &str,
) -> AdapterKind {
    let resolution = slab_cloud_provider::resolve_adapter_kind(provider.family, provider.api_style);
    if let slab_cloud_provider::AdapterKindResolution::Kind(kind) = resolution {
        return kind;
    }
    let key = ResponsesProbeKey::of(&provider.id, &provider.api_base);
    if let Some(supports) = responses_probe_cache_get(&key) {
        return adapter_kind_from_probe_result(resolution, supports);
    }
    // Serialize first-time probes (double-checked after acquiring): concurrent first
    // requests for the same provider share one probe instead of firing N.
    let _guard = responses_probe_state().probe_lock.lock().await;
    if let Some(supports) = responses_probe_cache_get(&key) {
        return adapter_kind_from_probe_result(resolution, supports);
    }
    let supports = tokio::time::timeout(
        RESPONSES_PROBE_TIMEOUT,
        slab_cloud_provider::probe_responses_support(
            provider,
            Some(remote_model),
            RESPONSES_PROBE_TIMEOUT,
        ),
    )
    .await
    .unwrap_or(false);
    responses_probe_cache_put(key, supports);
    if supports {
        info!(
            provider_id = %provider.id,
            "custom endpoint supports the Responses API; routing chat via /responses"
        );
    } else {
        debug!(
            provider_id = %provider.id,
            "custom endpoint does not advertise /responses; falling back to chat/completions"
        );
    }
    adapter_kind_from_probe_result(resolution, supports)
}

/// Whether this model is a cloud catalog entry (reused by `should_route_to_cloud`).
pub(crate) fn is_cloud_catalog_model(model: &UnifiedModel) -> bool {
    model.kind == UnifiedModelKind::Cloud
}

async fn load_cloud_providers_strict(
    state: &ModelState,
) -> Result<Vec<CloudProviderConfig>, AppCoreError> {
    Ok(state.pmid().config().chat.providers)
}

async fn load_cloud_provider_map(
    state: &ModelState,
) -> Result<BTreeMap<String, CloudProviderConfig>, AppCoreError> {
    Ok(load_cloud_providers_strict(state)
        .await?
        .into_iter()
        .map(|provider| (provider.id.clone(), provider))
        .collect())
}

/// Delegate credential resolution to `slab-cloud-provider`, mapping its error type.
fn resolve_provider_api_key(provider: &CloudProviderConfig) -> Result<String, AppCoreError> {
    slab_cloud_provider::resolve_api_key(provider).map_err(map_cloud_error)
}

fn map_cloud_error(error: slab_cloud_provider::CloudError) -> AppCoreError {
    let message = error.to_string();
    if error.is_bad_request() {
        AppCoreError::BadRequest(message)
    } else {
        AppCoreError::BackendNotReady(message)
    }
}

fn referenced_provider_id(model: &UnifiedModel) -> Option<String> {
    model
        .spec
        .provider_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

async fn resolve_cloud_catalog_model(
    providers: &BTreeMap<String, CloudProviderConfig>,
    model: &UnifiedModel,
) -> Result<ResolvedCloudModel, AppCoreError> {
    let provider_id = referenced_provider_id(model).ok_or_else(|| {
        AppCoreError::BadRequest(format!(
            "cloud model '{}' is missing provider reference",
            model.id
        ))
    })?;
    let provider = providers.get(&provider_id).ok_or_else(|| {
        AppCoreError::BadRequest(format!(
            "cloud model '{}' references unknown provider '{}'",
            model.id, provider_id
        ))
    })?;
    let api_key = resolve_provider_api_key(provider)?;
    let remote_model = model
        .spec
        .remote_model_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppCoreError::BadRequest(format!(
                "cloud model '{}' is missing remote_model_id",
                model.id
            ))
        })?
        .to_owned();

    Ok(ResolvedCloudModel {
        provider_id: provider_id.clone(),
        provider_name: provider.name.clone(),
        adapter_kind: resolve_chat_adapter_kind(provider, &remote_model).await,
        api_base: provider.api_base.clone(),
        api_key,
        remote_model,
    })
}

async fn find_cloud_catalog_model(
    state: &ModelState,
    requested_model: &str,
) -> Result<Option<UnifiedModel>, AppCoreError> {
    let Some(record) = state.store().get_model(requested_model).await? else {
        if let Some(suffix) = requested_model.strip_prefix("cloud/")
            && let Some((provider_id, legacy_model_id)) = suffix.split_once('/')
        {
            let provider_id = provider_id.trim();
            let legacy_model_id = legacy_model_id.trim();
            if !provider_id.is_empty() && !legacy_model_id.is_empty() {
                warn!(
                    requested_model,
                    provider_id,
                    legacy_model_id,
                    "legacy cloud model id requested; catalog model.id is required"
                );
            }
        }
        return Ok(None);
    };
    let model: UnifiedModel =
        record.try_into().map_err(|error: String| AppCoreError::Internal(error))?;
    if is_cloud_catalog_model(&model) { Ok(Some(model)) } else { Ok(None) }
}

// ============ cloud chat request config + stream types ============

/// Cloud chat request parameters (provider- and wire-agnostic).
#[derive(Debug, Clone)]
pub(crate) struct CloudChatRequestConfig {
    /// Output cap to send on the wire. `None` means "let the provider choose" —
    /// cloud reasoning models burn reasoning tokens against `max_tokens`, so an
    /// implicit small cap truncates the model mid-thought and yields an empty
    /// assistant message. Only request-level or model-preset values belong here.
    pub(crate) max_tokens: Option<u32>,
    pub(crate) temperature: f32,
    pub(crate) top_p: Option<f32>,
    pub(crate) structured_output: Option<StructuredOutput>,
    pub(crate) reasoning_effort: Option<ChatReasoningEffort>,
    pub(crate) verbosity: Option<ChatVerbosity>,
    pub(crate) tools: Vec<slab_proto::openai::FunctionTool>,
    pub(crate) stream: bool,
    pub(crate) include_usage: bool,
}

/// Cloud streaming delta (content, reasoning, or the terminal completion).
///
/// A stream that ends without the provider's terminal event yields no
/// `Completed`: it ends with an error instead, because the reply was cut off.
#[derive(Debug)]
pub(crate) enum CloudDelta {
    Content(String),
    Reasoning(String),
    /// Terminal event from the provider stream: the complete native tool calls
    /// (genai accumulates them server-side of the stream — intermediate
    /// `ToolCallChunk`s are snapshots, so they are skipped in favor of the
    /// finalized calls) plus the provider-reported stop reason, when captured,
    /// and the provider-reported token usage when `capture_usage` was enabled.
    Completed {
        tool_calls: Vec<ConversationToolCall>,
        stop_reason: Option<String>,
        usage: Option<TextGenerationUsage>,
    },
}

pub(crate) type CloudTokenStream =
    std::pin::Pin<Box<dyn futures::Stream<Item = Result<CloudDelta, AppCoreError>> + Send>>;

#[derive(Debug, Clone)]
struct CloudHttpTraceContext {
    request_id: String,
    request_url: String,
    request_headers: String,
    request_body: String,
}

// ============ genai invocation ============

// Cloud request timeouts. No layer had one before, so a provider that accepted
// a request and then stopped answering held the await for good. Reasoning
// models think before they emit anything, hence the long first-chunk budget.
/// Connecting to the provider.
const CLOUD_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Streaming: until the first chunk of the reply arrives.
const CLOUD_FIRST_CHUNK_TIMEOUT: Duration = Duration::from_secs(300);
/// Streaming: the gap allowed between two chunks.
const CLOUD_CHUNK_IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// Non-streaming: the whole request.
const CLOUD_REQUEST_TIMEOUT: Duration = Duration::from_secs(600);

const STREAM_TIMEOUTS: StreamTimeouts = StreamTimeouts {
    connect: CLOUD_CONNECT_TIMEOUT,
    first_chunk: CLOUD_FIRST_CHUNK_TIMEOUT,
    idle: CLOUD_CHUNK_IDLE_TIMEOUT,
};
const REQUEST_TIMEOUTS: RequestTimeouts =
    RequestTimeouts { connect: CLOUD_CONNECT_TIMEOUT, total: CLOUD_REQUEST_TIMEOUT };

/// Timeouts of a streaming cloud request. The stream as a whole is not capped,
/// only its connect, its first chunk and the gaps between chunks are.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamTimeouts {
    pub(crate) connect: Duration,
    pub(crate) first_chunk: Duration,
    pub(crate) idle: Duration,
}

/// Timeouts of a non-streaming cloud request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RequestTimeouts {
    pub(crate) connect: Duration,
    /// The whole request, from connecting to the last byte.
    pub(crate) total: Duration,
}

/// Non-streaming cloud chat completion; returns a neutral [`TextGenerationResponse`].
pub(crate) async fn cloud_chat_completion(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: CloudChatRequestConfig,
    trace_http: bool,
) -> Result<TextGenerationResponse, AppCoreError> {
    cloud_chat_completion_with_timeouts(target, messages, config, trace_http, REQUEST_TIMEOUTS)
        .await
}

async fn cloud_chat_completion_with_timeouts(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: CloudChatRequestConfig,
    trace_http: bool,
    timeouts: RequestTimeouts,
) -> Result<TextGenerationResponse, AppCoreError> {
    debug!(
        provider_id = %target.provider_id,
        provider_name = %target.provider_name,
        remote_model = %target.remote_model,
        api_base = %target.api_base,
        "sending cloud chat completion request via genai"
    );

    let trace = if trace_http {
        Some(build_cloud_http_trace_context(target, messages, &config)?)
    } else {
        None
    };
    if let Some(trace) = trace.as_ref() {
        log_cloud_http_request(target, trace, false);
    }

    // The whole request is capped, connecting included.
    let client = build_genai_client_for_target(
        target,
        genai_web_config(timeouts.connect, Some(timeouts.total)),
    )?;
    let request = build_genai_chat_request(messages, &config.tools);
    let options = build_genai_chat_options(&config, trace_http);

    let response =
        client.exec_chat(&target.remote_model, request, Some(&options)).await.map_err(|error| {
            if let Some(trace) = trace.as_ref() {
                log_cloud_http_response_error(target, trace, &error);
            }
            forget_refuted_responses_probe(target, &error);
            map_genai_error("chat", error)
        })?;

    if let Some(trace) = trace.as_ref() {
        log_cloud_http_response_success(target, trace, response.captured_raw_body.as_ref());
    }

    let tool_calls =
        response.tool_calls().into_iter().map(genai_tool_call_to_conversation).collect::<Vec<_>>();
    let text = response.first_text().map(str::to_owned).unwrap_or_default();
    if text.is_empty() && tool_calls.is_empty() {
        return Err(AppCoreError::Internal(empty_cloud_content_detail(&response)));
    }
    // Provider-reported usage wins (real prompt/completion counts, cache-hit
    // detail); estimation is only the fallback for providers that report none.
    let usage = genai_usage_to_text_usage(&response.usage).unwrap_or_else(|| {
        super::build_estimated_usage(&render_messages_for_usage(messages), &text, None)
    });
    let finish_reason =
        response.stop_reason.as_ref().map(ToString::to_string).unwrap_or_else(|| {
            if tool_calls.is_empty() {
                super::finish_reason_from_token_budget(usage.completion_tokens, config.max_tokens)
            } else {
                "tool_calls".to_owned()
            }
        });
    let mut metadata = JsonOptions::default();
    if let Some(reasoning) =
        extract_reasoning_content_from_raw_body(response.captured_raw_body.as_ref())
    {
        metadata.insert("reasoning_content".into(), Value::String(reasoning));
    }

    Ok(TextGenerationResponse {
        text,
        finish_reason: Some(finish_reason),
        tokens_used: Some(usage.completion_tokens),
        usage: Some(usage),
        metadata,
        tool_calls,
    })
}

/// Streaming cloud chat completion; returns a neutral [`CloudTokenStream`].
pub(crate) async fn cloud_chat_stream(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: CloudChatRequestConfig,
    trace_http: bool,
) -> Result<CloudTokenStream, AppCoreError> {
    cloud_chat_stream_with_timeouts(target, messages, config, trace_http, STREAM_TIMEOUTS).await
}

async fn cloud_chat_stream_with_timeouts(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: CloudChatRequestConfig,
    trace_http: bool,
    timeouts: StreamTimeouts,
) -> Result<CloudTokenStream, AppCoreError> {
    info!(
        provider_id = %target.provider_id,
        provider_name = %target.provider_name,
        remote_model = %target.remote_model,
        api_base = %target.api_base,
        "opening cloud chat stream via genai"
    );

    let trace = if trace_http {
        Some(build_cloud_http_trace_context(target, messages, &config)?)
    } else {
        None
    };
    if let Some(trace) = trace.as_ref() {
        log_cloud_http_request(target, trace, true);
    }

    // A stream is not capped as a whole; only the connect is the HTTP client's
    // here. The first chunk and the gaps between chunks are enforced on the
    // events (`cloud_deltas`).
    let client = build_genai_client_for_target(target, genai_web_config(timeouts.connect, None))?;
    let request = build_genai_chat_request(messages, &config.tools);
    let options = build_genai_chat_options(&config, false);
    let response = client
        .exec_chat_stream(&target.remote_model, request, Some(&options))
        .await
        .map_err(|error| {
            if let Some(trace) = trace.as_ref() {
                log_cloud_http_response_error(target, trace, &error);
            }
            forget_refuted_responses_probe(target, &error);
            map_genai_error("chat_stream", error)
        })?;

    Ok(Box::pin(cloud_deltas(
        Box::pin(response.stream),
        CloudStreamRules {
            // genai ends a stream whose response body closed early exactly like a
            // finished one. The Chat Completions and Anthropic streamers emit their
            // end event only for the provider's terminal event, so a stream without
            // it was cut off; the Responses streamer adds an end event without a
            // stop reason instead.
            synthesized_end_means_cut_off: matches!(target.adapter_kind, AdapterKind::OpenAIResp),
            trace,
            target: target.clone(),
            timeouts,
        },
    )))
}

type GenaiEventStream = std::pin::Pin<
    Box<dyn futures::Stream<Item = Result<GenaiChatStreamEvent, genai::Error>> + Send>,
>;

/// What one cloud stream has to obey beyond what genai enforces.
struct CloudStreamRules {
    /// Whether an end event without a stop reason is genai's substitute for a
    /// terminal event that never came (true for the Responses adapter only).
    synthesized_end_means_cut_off: bool,
    trace: Option<CloudHttpTraceContext>,
    target: ResolvedCloudModel,
    timeouts: StreamTimeouts,
}

/// genai's events as [`CloudDelta`]s, ended the way a reply must end:
///
/// - on time: the first chunk within `timeouts.first_chunk`, every later one
///   within `timeouts.idle` of the previous — a provider that stops answering
///   fails the request instead of holding it;
/// - at the first error — genai keeps reading a provider's stream after it
///   reported an error, so whatever follows is never looked at;
/// - with an error when the provider's body ends without its terminal event:
///   the text that arrived may be half an answer, and a tool call in flight is
///   lost, since native calls only finalize in the terminal event.
fn cloud_deltas(
    events: GenaiEventStream,
    rules: CloudStreamRules,
) -> impl futures::Stream<Item = Result<CloudDelta, AppCoreError>> {
    stream::unfold(
        CloudStreamState {
            events,
            rules,
            first_chunk_by: None,
            saw_chunk: false,
            saw_terminal_event: false,
            done: false,
        },
        |mut state| async move {
            loop {
                if state.done {
                    return None;
                }
                // The clock for the first chunk starts with the first poll, not
                // when the stream was built.
                let first_chunk_by = *state.first_chunk_by.get_or_insert_with(|| {
                    tokio::time::Instant::now() + state.rules.timeouts.first_chunk
                });
                let waiting_for_first_chunk = !state.saw_chunk;
                let limit = if waiting_for_first_chunk {
                    first_chunk_by
                } else {
                    tokio::time::Instant::now() + state.rules.timeouts.idle
                };
                let event = match tokio::time::timeout_at(limit, state.events.next()).await {
                    Ok(event) => event,
                    Err(_) => {
                        state.done = true;
                        let limit = if waiting_for_first_chunk {
                            state.rules.timeouts.first_chunk
                        } else {
                            state.rules.timeouts.idle
                        };
                        let message = if waiting_for_first_chunk {
                            format!(
                                "cloud chat_stream timeout: the first chunk did not arrive within \
                                 {} seconds",
                                limit.as_secs()
                            )
                        } else {
                            format!(
                                "cloud chat_stream timeout: no chunk arrived for {} seconds",
                                limit.as_secs()
                            )
                        };
                        return Some((Err(cloud_timeout(&message)), state));
                    }
                };
                match event {
                    Some(Ok(GenaiChatStreamEvent::Chunk(chunk))) => {
                        state.saw_chunk = true;
                        if !chunk.content.is_empty() {
                            return Some((Ok(CloudDelta::Content(chunk.content)), state));
                        }
                    }
                    Some(Ok(GenaiChatStreamEvent::ReasoningChunk(chunk))) => {
                        state.saw_chunk = true;
                        if !chunk.content.is_empty() {
                            return Some((Ok(CloudDelta::Reasoning(chunk.content)), state));
                        }
                    }
                    Some(Ok(GenaiChatStreamEvent::End(end))) => {
                        state.saw_chunk = true;
                        state.saw_terminal_event = true;
                        let stop_reason =
                            end.captured_stop_reason.as_ref().map(|reason| reason.raw().to_owned());
                        if stop_reason.is_none() && state.rules.synthesized_end_means_cut_off {
                            return Some((Err(cut_off_stream(RESPONSES_STREAM_INCOMPLETE)), state));
                        }
                        // Read before `captured_into_tool_calls` consumes `end`.
                        let usage = end.captured_usage.as_ref().and_then(genai_usage_to_text_usage);
                        let captured = end.captured_into_tool_calls().unwrap_or_default();
                        let tool_calls = captured
                            .iter()
                            .map(genai_tool_call_to_conversation)
                            .collect::<Vec<_>>();
                        let completed = CloudDelta::Completed { tool_calls, stop_reason, usage };
                        return Some((Ok(completed), state));
                    }
                    // A tool-call or thought-signature fragment is provider
                    // activity, not a delta; `Start` goes out before any network
                    // I/O and carries nothing.
                    Some(Ok(
                        GenaiChatStreamEvent::ToolCallChunk(_)
                        | GenaiChatStreamEvent::ThoughtSignatureChunk(_),
                    )) => state.saw_chunk = true,
                    Some(Ok(GenaiChatStreamEvent::Start)) => {}
                    Some(Err(error)) => {
                        state.done = true;
                        if let Some(trace) = state.rules.trace.as_ref() {
                            log_cloud_http_response_error(&state.rules.target, trace, &error);
                        }
                        forget_refuted_responses_probe(&state.rules.target, &error);
                        return Some((Err(map_genai_error("chat_stream", error)), state));
                    }
                    None => {
                        state.done = true;
                        let error = (!state.saw_terminal_event)
                            .then(|| cut_off_stream(STREAM_WITHOUT_TERMINAL_EVENT));
                        return error.map(|error| (Err(error), state));
                    }
                }
            }
        },
    )
}

struct CloudStreamState {
    events: GenaiEventStream,
    rules: CloudStreamRules,
    first_chunk_by: Option<tokio::time::Instant>,
    /// Any provider chunk arrived, so the first-chunk limit no longer applies.
    saw_chunk: bool,
    saw_terminal_event: bool,
    /// An error ended the stream; the next poll yields nothing without waiting.
    done: bool,
}

// Wording matters: `classify_llm_error` must not read either as transient — a
// cut-off reply fails the turn and is not retried on its own.
/// The body of a cloud stream ended without the provider's terminal event.
const STREAM_WITHOUT_TERMINAL_EVENT: &str =
    "cloud chat_stream failed: the model stream ended before a terminal event";
/// The Responses adapter closed a stream that ended without `response.completed`.
const RESPONSES_STREAM_INCOMPLETE: &str =
    "cloud chat_stream failed: the response ended before it was completed";

fn cut_off_stream(message: &'static str) -> AppCoreError {
    warn!(message, "cloud model stream was cut off");
    AppCoreError::BackendNotReady(message.to_owned())
}

/// Wording matters the other way round here: `classify_llm_error` reads
/// "timeout" as transient, so a stream that times out before anything reached
/// the client is retried like any other transient failure.
fn cloud_timeout(message: &str) -> AppCoreError {
    warn!(message, "cloud model stream timed out");
    AppCoreError::BackendNotReady(message.to_owned())
}

/// genai's `WebConfig` for one request: the connect limit, and for a
/// non-streaming request the cap on the whole of it. A stream's limits are
/// enforced on its events instead (`cloud_deltas`): the HTTP client's
/// `read_timeout` is a single value that also covers the wait for the response
/// head, so it cannot tell the first chunk from the gap between two.
fn genai_web_config(connect: Duration, total: Option<Duration>) -> WebConfig {
    let config = WebConfig::default().with_connect_timeout(connect);
    match total {
        Some(total) => config.with_timeout(total),
        None => config,
    }
}

fn build_genai_client_for_target(
    target: &ResolvedCloudModel,
    web_config: WebConfig,
) -> Result<GenaiClient, AppCoreError> {
    let endpoint = ensure_genai_endpoint_base(&target.api_base)?;
    let api_key = target.api_key.clone();
    let remote_model = target.remote_model.clone();
    let adapter_kind = target.adapter_kind;

    let resolver = ServiceTargetResolver::from_resolver_fn(
        move |_service_target: GenaiServiceTarget| -> Result<GenaiServiceTarget, genai::resolver::Error> {
            Ok(GenaiServiceTarget {
                endpoint: Endpoint::from_owned(endpoint.clone()),
                auth: AuthData::from_single(api_key.clone()),
                model: GenaiModelIden::new(adapter_kind, remote_model.clone()),
            })
        },
    );

    Ok(GenaiClient::builder()
        .with_service_target_resolver(resolver)
        .with_web_config(web_config)
        .build())
}

fn build_genai_chat_request(
    messages: &[DomainConversationMessage],
    tools: &[slab_proto::openai::FunctionTool],
) -> GenaiChatRequest {
    let mapped: Vec<GenaiChatMessage> =
        messages.iter().map(conversation_message_to_genai).collect();
    let request = GenaiChatRequest::new(mapped);
    if tools.is_empty() {
        request
    } else {
        request.with_tools(tools.iter().map(function_tool_to_genai))
    }
}

fn conversation_message_to_genai(message: &DomainConversationMessage) -> GenaiChatMessage {
    let rendered = message.rendered_text();
    // `developer` is preserved as a first-class internal role across the agent
    // pipeline, but genai 0.6.5 exposes a closed `ChatRole { System, User,
    // Assistant, Tool }` with no `Developer` variant — so it is flattened to
    // `system` at this provider boundary for every cloud family. True OpenAI
    // `developer` emission requires a genai upgrade (or a raw-HTTP OpenAI path).
    match message.role.as_str() {
        "system" | "developer" => GenaiChatMessage::system(rendered),
        "assistant" if message.tool_calls.is_empty() => GenaiChatMessage::assistant(rendered),
        "assistant" => {
            let mut parts = Vec::new();
            if !message.content.rendered_text().trim().is_empty() {
                parts.push(GenaiContentPart::Text(message.content.rendered_text()));
            }
            parts.extend(
                message
                    .tool_calls
                    .iter()
                    .map(conversation_tool_call_to_genai)
                    .map(GenaiContentPart::ToolCall),
            );
            GenaiChatMessage::assistant(GenaiMessageContent::from_parts(parts))
        }
        "tool" => match message.tool_call_id.as_deref().filter(|value| !value.is_empty()) {
            Some(tool_call_id) => {
                GenaiChatMessage::from(GenaiToolResponse::new(tool_call_id, rendered))
            }
            None => GenaiChatMessage::tool(rendered),
        },
        _ => GenaiChatMessage::user(rendered),
    }
}

fn function_tool_to_genai(tool: &slab_proto::openai::FunctionTool) -> GenaiTool {
    let mut genai_tool = GenaiTool::new(tool.name.clone());
    if let Some(description) = tool.description.as_ref().and_then(|value| value.as_deref()) {
        genai_tool = genai_tool.with_description(description);
    }
    if let Some(parameters) = tool.parameters.as_ref() {
        genai_tool = genai_tool.with_schema(Value::Object(
            parameters.iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
        ));
    }
    if let Some(strict) = tool.strict {
        genai_tool = genai_tool.with_strict(strict);
    }
    genai_tool
}

fn conversation_tool_call_to_genai(tool_call: &ConversationToolCall) -> GenaiToolCall {
    GenaiToolCall {
        call_id: tool_call
            .id
            .clone()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string()),
        fn_name: tool_call.function.name.clone(),
        fn_arguments: serde_json::from_str(&tool_call.function.arguments)
            .unwrap_or_else(|_| json!({})),
        thought_signatures: None,
    }
}

fn genai_tool_call_to_conversation(tool_call: &GenaiToolCall) -> ConversationToolCall {
    ConversationToolCall {
        id: Some(tool_call.call_id.clone()).filter(|value| !value.is_empty()),
        r#type: "function".to_owned(),
        function: ConversationToolFunction {
            name: tool_call.fn_name.clone(),
            arguments: serde_json::to_string(&tool_call.fn_arguments)
                .unwrap_or_else(|_| "{}".to_owned()),
        },
    }
}

/// Map a provider-reported genai `Usage` into a neutral `TextGenerationUsage`
/// (`estimated: false`). `None` when the provider reported no token counts at
/// all — genai defaults every field to `None` for a null/absent usage block,
/// and the caller falls back to estimation.
fn genai_usage_to_text_usage(usage: &genai::chat::Usage) -> Option<TextGenerationUsage> {
    let count = |value: Option<i32>| {
        value.filter(|value| *value > 0).map_or(0, |value| u32::try_from(value).unwrap_or(0))
    };
    let prompt_tokens = count(usage.prompt_tokens);
    let completion_tokens = count(usage.completion_tokens);
    let total_tokens = count(usage.total_tokens.or_else(|| {
        // Fall back to the sum when the provider omits the total.
        usage.prompt_tokens.zip(usage.completion_tokens).map(|(p, c)| p.saturating_add(c))
    }));
    if prompt_tokens == 0 && completion_tokens == 0 && total_tokens == 0 {
        return None;
    }
    let cached_tokens = usage
        .prompt_tokens_details
        .as_ref()
        .and_then(|details| details.cached_tokens)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    Some(TextGenerationUsage {
        prompt_tokens,
        completion_tokens,
        total_tokens,
        prompt_tokens_details: TextPromptTokensDetails { cached_tokens },
        estimated: false,
    })
}

pub(crate) fn render_messages_for_usage(messages: &[DomainConversationMessage]) -> String {
    messages
        .iter()
        .map(|message| {
            format!("{}: {}", normalize_openai_role(&message.role), message.rendered_text())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn build_genai_chat_options(
    config: &CloudChatRequestConfig,
    capture_raw_body: bool,
) -> GenaiChatOptions {
    let mut options = GenaiChatOptions::default().with_temperature(f64::from(config.temperature));

    if let Some(max_tokens) = config.max_tokens {
        options = options.with_max_tokens(max_tokens);
    }

    if let Some(top_p) = config.top_p {
        options = options.with_top_p(f64::from(top_p));
    }
    if let Some(reasoning_effort) = transmit_reasoning_effort(config.reasoning_effort) {
        options = options.with_reasoning_effort(map_reasoning_effort(reasoning_effort));
    }
    if let Some(verbosity) = config.verbosity {
        options = options.with_verbosity(map_verbosity(verbosity));
    }
    if let Some(response_format) =
        structured_output_to_genai_response_format(config.structured_output.as_ref())
    {
        options = options.with_response_format(response_format);
    }
    if !config.tools.is_empty() {
        options = options.with_capture_tool_calls(true);
    }

    // Provider-reported usage for streams: genai only captures `StreamEnd`
    // usage (OpenAI-style providers then send `stream_options.include_usage`)
    // when this flag is set.
    if config.include_usage {
        options = options.with_capture_usage(true);
    }

    if capture_raw_body { options.with_capture_raw_body(true) } else { options }
}

fn map_reasoning_effort(value: ChatReasoningEffort) -> GenaiReasoningEffort {
    match value {
        ChatReasoningEffort::None => GenaiReasoningEffort::None,
        ChatReasoningEffort::Low => GenaiReasoningEffort::Low,
        ChatReasoningEffort::Medium => GenaiReasoningEffort::Medium,
        ChatReasoningEffort::High => GenaiReasoningEffort::High,
        ChatReasoningEffort::Minimal => GenaiReasoningEffort::Minimal,
    }
}

/// `ChatReasoningEffort::None` means the user disabled thinking — a slab-local
/// concept with no wire representation. Third-party endpoints reject
/// `"reasoning_effort": "none"` (and genai's OpenAI-compat adapter would pass
/// it through verbatim), so the disabled variant must not leave the process.
/// Config and trace payloads keep `Some(None)` to record the user's choice.
fn transmit_reasoning_effort(effort: Option<ChatReasoningEffort>) -> Option<ChatReasoningEffort> {
    effort.filter(|value| !matches!(value, ChatReasoningEffort::None))
}

fn map_verbosity(value: ChatVerbosity) -> GenaiVerbosity {
    match value {
        ChatVerbosity::Low => GenaiVerbosity::Low,
        ChatVerbosity::Medium => GenaiVerbosity::Medium,
        ChatVerbosity::High => GenaiVerbosity::High,
    }
}

fn map_genai_error(action: &str, err: genai::Error) -> AppCoreError {
    log_genai_error(action, &err);

    let detail = err.to_string();
    // The HTTP client gave up on time. reqwest's own wording ("error sending
    // request for url …") does not say so, and `classify_llm_error` has to see
    // "timeout" to treat the failure as transient.
    if genai_error_is_timeout(&err) {
        return AppCoreError::BackendNotReady(format!(
            "cloud {action} timeout: the provider did not answer in time ({detail})"
        ));
    }
    let lower = detail.to_ascii_lowercase();
    if lower.contains("400")
        || lower.contains("bad request")
        || lower.contains("invalid")
        || lower.contains("not found")
    {
        return AppCoreError::BadRequest(format!("cloud {action} failed: {detail}"));
    }
    AppCoreError::BackendNotReady(format!("cloud {action} failed: {detail}"))
}

/// Whether genai failed because the HTTP client ran out of time — the connect
/// limit, or the cap on a non-streaming request.
fn genai_error_is_timeout(error: &genai::Error) -> bool {
    let reqwest_error = match error {
        genai::Error::WebModelCall { webc_error, .. }
        | genai::Error::WebAdapterCall { webc_error, .. } => match webc_error {
            genai::webc::Error::Reqwest(error) => Some(error),
            _ => None,
        },
        genai::Error::WebStream { error, .. } => error.downcast_ref::<reqwest::Error>(),
        _ => None,
    };
    reqwest_error.is_some_and(reqwest::Error::is_timeout)
}

/// The HTTP status the provider refused a request with. genai reports it
/// directly for a non-streaming request, and inside the boxed error of a
/// stream that was refused before its first byte.
fn genai_error_status(error: &genai::Error) -> Option<u16> {
    match error {
        genai::Error::HttpError { status, .. } => Some(status.as_u16()),
        genai::Error::WebModelCall { webc_error, .. }
        | genai::Error::WebAdapterCall { webc_error, .. } => match webc_error {
            genai::webc::Error::ResponseFailedStatus { status, .. } => Some(status.as_u16()),
            _ => None,
        },
        genai::Error::WebStream { error, .. } => match error.downcast_ref::<genai::Error>() {
            Some(genai::Error::HttpError { status, .. }) => Some(status.as_u16()),
            _ => None,
        },
        _ => None,
    }
}

fn ensure_genai_endpoint_base(api_base: &str) -> Result<String, AppCoreError> {
    ensure_http_base_url(api_base).map_err(|error| invalid_cloud_api_base(api_base, error))
}

fn build_openai_chat_completions_url(api_base: &str) -> Result<String, AppCoreError> {
    join_http_url_path(api_base, "chat/completions")
        .map_err(|error| invalid_cloud_api_base(api_base, error))
}

/// Trace URL for the adapter actually serving the request: OpenAI-lineage traffic goes to
/// `chat/completions` or `responses` depending on the routed adapter kind.
fn build_openai_request_url(
    api_base: &str,
    adapter_kind: AdapterKind,
) -> Result<String, AppCoreError> {
    match adapter_kind {
        AdapterKind::OpenAIResp => join_http_url_path(api_base, "responses")
            .map_err(|error| invalid_cloud_api_base(api_base, error)),
        _ => build_openai_chat_completions_url(api_base),
    }
}

fn invalid_cloud_api_base(api_base: &str, error: anyhow::Error) -> AppCoreError {
    AppCoreError::BadRequest(format!(
        "cloud provider api_base '{}' is invalid: {error}",
        api_base.trim()
    ))
}

fn extract_reasoning_content_from_raw_body(raw_body: Option<&Value>) -> Option<String> {
    let payload = raw_body?;
    // Chat Completions shape: choices[0].message.reasoning_content.
    if let Some(reasoning) = payload
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("reasoning_content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(reasoning.to_owned());
    }
    // Responses API shape: reasoning summaries live in output items of type "reasoning".
    let reasoning_text = payload
        .get("output")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter(|item| item.get("type").and_then(Value::as_str) == Some("reasoning"))
                .filter_map(|item| item.get("summary").and_then(Value::as_array))
                .flatten()
                .filter_map(|summary| summary.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    (!reasoning_text.trim().is_empty()).then_some(reasoning_text)
}

/// Diagnose a 2xx cloud response whose assistant message carries neither text
/// nor tool calls. The dominant case: a reasoning model consumed the whole
/// `max_tokens` budget on `reasoning_content` (finish_reason=length) and never
/// started the visible answer — the error must say so, not just "empty".
fn empty_cloud_content_detail(response: &genai::chat::ChatResponse) -> String {
    let mut detail = "cloud response has empty assistant content".to_owned();

    let finish_reason = response.stop_reason.as_ref().map(|reason| reason.raw().to_owned());
    if let Some(reason) = finish_reason.as_deref() {
        detail.push_str(&format!(" (finish_reason={reason})"));
    }

    let reasoning_len = response
        .reasoning_content
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::len)
        .or_else(|| {
            extract_reasoning_content_from_raw_body(response.captured_raw_body.as_ref())
                .map(|value| value.len())
        });
    if let Some(len) = reasoning_len {
        detail.push_str(&format!(
            ", reasoning_content present (len={len}) — the completion budget was likely \
             consumed by reasoning; raise max_tokens or lower reasoning_effort"
        ));
    }

    detail
}

// ============ HTTP trace ============

fn build_cloud_http_trace_context(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: &CloudChatRequestConfig,
) -> Result<CloudHttpTraceContext, AppCoreError> {
    let request_headers = redact_headers(build_cloud_http_request_headers(target));
    let request_body =
        serde_json::to_string_pretty(&build_cloud_http_request_body(target, messages, config))
            .unwrap_or_else(|_| "<failed to serialize request body>".to_owned());

    Ok(CloudHttpTraceContext {
        request_id: Uuid::new_v4().to_string(),
        request_url: build_openai_request_url(&target.api_base, target.adapter_kind)?,
        request_headers: serde_json::to_string_pretty(&request_headers)
            .unwrap_or_else(|_| "<failed to serialize request headers>".to_owned()),
        request_body,
    })
}

fn build_cloud_http_request_headers(target: &ResolvedCloudModel) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("authorization".to_owned(), format!("Bearer {}", target.api_key)),
        ("content-type".to_owned(), "application/json".to_owned()),
    ])
}

fn build_cloud_http_request_body(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: &CloudChatRequestConfig,
) -> Value {
    // Responses-API targets get their native wire shape (instructions/input instead of
    // messages, max_output_tokens, text.format, flattened tools) so the trace shows what
    // genai actually sends; genai itself builds the real request from the same options.
    if matches!(target.adapter_kind, AdapterKind::OpenAIResp) {
        return build_responses_http_request_body(target, messages, config);
    }
    let mut payload = json!({
        "model": target.remote_model,
        "messages": messages
            .iter()
            .map(|message| {
                json!({
                    "role": normalize_openai_role(&message.role),
                    "content": message.rendered_text(),
                })
            })
            .collect::<Vec<_>>(),
        "stream": config.stream,
        "temperature": f64::from(config.temperature),
    });

    if let Some(max_tokens) = config.max_tokens {
        payload["max_tokens"] = json!(max_tokens);
    }

    if let Some(top_p) = config.top_p {
        payload["top_p"] = json!(f64::from(top_p));
    }
    if let Some(reasoning_effort) = transmit_reasoning_effort(config.reasoning_effort) {
        payload["reasoning_effort"] = json!(reasoning_effort.as_str());
    }
    if let Some(verbosity) = config.verbosity {
        payload["verbosity"] = json!(verbosity.as_str());
    }
    if let Some(response_format) =
        structured_output_to_openai_response_format(config.structured_output.as_ref())
    {
        payload["response_format"] = response_format;
    }
    if !config.tools.is_empty() {
        payload["tools"] = Value::Array(
            config.tools.iter().map(function_tool_to_openai_chat_tool).collect::<Vec<_>>(),
        );
    }

    payload
}

fn function_tool_to_openai_chat_tool(tool: &slab_proto::openai::FunctionTool) -> Value {
    let mut function = serde_json::Map::new();
    function.insert("name".to_owned(), Value::String(tool.name.clone()));
    if let Some(description) = tool.description.as_ref().and_then(|value| value.as_deref()) {
        function.insert("description".to_owned(), Value::String(description.to_owned()));
    }
    if let Some(parameters) = tool.parameters.as_ref() {
        function.insert(
            "parameters".to_owned(),
            Value::Object(
                parameters.iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
            ),
        );
    }
    if let Some(strict) = tool.strict {
        function.insert("strict".to_owned(), Value::Bool(strict));
    }

    json!({
        "type": "function",
        "function": function,
    })
}

/// Trace body in the Responses API wire shape (mirrors genai's `OpenAIResp` adapter):
/// `instructions` instead of a system message, `input` items instead of `messages`,
/// `max_output_tokens`, structured output nested under `text.format`, and tools
/// flattened to `{"type": "function", ...}`.
fn build_responses_http_request_body(
    target: &ResolvedCloudModel,
    messages: &[DomainConversationMessage],
    config: &CloudChatRequestConfig,
) -> Value {
    let mut instructions = Vec::new();
    let mut input = Vec::new();
    for message in messages {
        match message.role.as_str() {
            "system" | "developer" => instructions.push(message.rendered_text()),
            "tool" if message.tool_call_id.as_deref().is_some_and(|id| !id.is_empty()) => {
                input.push(json!({
                    "type": "function_call_output",
                    "call_id": message.tool_call_id,
                    "output": message.rendered_text(),
                }));
            }
            _ => {
                input.push(json!({
                    "role": normalize_openai_role(&message.role),
                    "content": message.rendered_text(),
                }));
            }
        }
    }

    let mut payload = json!({
        "model": target.remote_model,
        "input": input,
        "stream": config.stream,
        "temperature": f64::from(config.temperature),
    });
    if !instructions.is_empty() {
        payload["instructions"] = json!(instructions.join("\n\n"));
    }
    if let Some(max_tokens) = config.max_tokens {
        payload["max_output_tokens"] = json!(max_tokens);
    }
    if let Some(top_p) = config.top_p {
        payload["top_p"] = json!(f64::from(top_p));
    }
    if let Some(reasoning_effort) = transmit_reasoning_effort(config.reasoning_effort) {
        payload["reasoning"] = json!({ "effort": reasoning_effort.as_str() });
    }
    // Responses-API structured output is flattened under text.format (no chat-style
    // json_schema wrapper object) — mirrors genai's OpenAIResp adapter.
    match config.structured_output.as_ref() {
        Some(StructuredOutput::JsonObject) => {
            payload["text"] = json!({ "format": { "type": "json_object" } });
        }
        Some(StructuredOutput::JsonSchema(schema)) => {
            payload["text"] = json!({
                "format": {
                    "type": "json_schema",
                    "name": schema.name,
                    "strict": true,
                    "schema": enforce_closed_object_schema(&schema.schema),
                }
            });
        }
        None => {}
    }
    if !config.tools.is_empty() {
        payload["tools"] = Value::Array(
            config.tools.iter().map(function_tool_to_openai_responses_tool).collect::<Vec<_>>(),
        );
    }
    payload
}

/// Responses-API tools are flattened: no nested `function` object.
fn function_tool_to_openai_responses_tool(tool: &slab_proto::openai::FunctionTool) -> Value {
    let mut flattened = serde_json::Map::new();
    flattened.insert("type".to_owned(), Value::String("function".to_owned()));
    flattened.insert("name".to_owned(), Value::String(tool.name.clone()));
    if let Some(description) = tool.description.as_ref().and_then(|value| value.as_deref()) {
        flattened.insert("description".to_owned(), Value::String(description.to_owned()));
    }
    if let Some(parameters) = tool.parameters.as_ref() {
        flattened.insert(
            "parameters".to_owned(),
            Value::Object(
                parameters.iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
            ),
        );
    }
    if let Some(strict) = tool.strict {
        flattened.insert("strict".to_owned(), Value::Bool(strict));
    }
    Value::Object(flattened)
}

fn structured_output_to_genai_response_format(
    value: Option<&StructuredOutput>,
) -> Option<GenaiChatResponseFormat> {
    match value {
        Some(StructuredOutput::JsonObject) => Some(GenaiChatResponseFormat::JsonMode),
        Some(StructuredOutput::JsonSchema(schema)) => {
            let mut spec = GenaiJsonSpec::new(schema.name.clone(), schema.schema.clone());
            if let Some(description) = schema.description.as_deref() {
                spec = spec.with_description(description);
            }
            Some(spec.into())
        }
        None => None,
    }
}

fn structured_output_to_openai_response_format(value: Option<&StructuredOutput>) -> Option<Value> {
    match value {
        Some(StructuredOutput::JsonObject) => Some(json!({ "type": "json_object" })),
        Some(StructuredOutput::JsonSchema(schema)) => Some(json!({
            "type": "json_schema",
            "json_schema": {
                "name": schema.name,
                "strict": true,
                "schema": enforce_closed_object_schema(&schema.schema),
            }
        })),
        None => None,
    }
}

fn enforce_closed_object_schema(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut normalized = map
                .iter()
                .map(|(key, value)| (key.clone(), enforce_closed_object_schema(value)))
                .collect::<serde_json::Map<_, _>>();
            if normalized.get("type").and_then(Value::as_str) == Some("object") {
                normalized.insert("additionalProperties".to_owned(), Value::Bool(false));
            }
            Value::Object(normalized)
        }
        Value::Array(values) => {
            Value::Array(values.iter().map(enforce_closed_object_schema).collect())
        }
        _ => value.clone(),
    }
}

fn normalize_openai_role(role: &str) -> &str {
    match role {
        "system" | "assistant" | "user" | "tool" | "developer" => role,
        _ => "user",
    }
}

fn log_cloud_http_request(
    target: &ResolvedCloudModel,
    trace: &CloudHttpTraceContext,
    stream: bool,
) {
    info!(
        cloud_http_trace = true,
        request_id = %trace.request_id,
        provider_id = %target.provider_id,
        provider_name = %target.provider_name,
        remote_model = %target.remote_model,
        request_method = "POST",
        request_url = %trace.request_url,
        request_stream = stream,
        request_headers = %trace.request_headers,
        request_body = %trace.request_body,
        "cloud provider request prepared"
    );
}

fn log_cloud_http_response_success(
    target: &ResolvedCloudModel,
    trace: &CloudHttpTraceContext,
    response_body: Option<&Value>,
) {
    let response_body = response_body
        .map(redact_json_value)
        .and_then(|body| serde_json::to_string_pretty(&body).ok())
        .unwrap_or_else(|| "<raw response body not captured by genai>".to_owned());

    info!(
        cloud_http_trace = true,
        request_id = %trace.request_id,
        provider_id = %target.provider_id,
        provider_name = %target.provider_name,
        remote_model = %target.remote_model,
        response_body = %response_body,
        "cloud provider response received"
    );
}

fn log_cloud_http_response_error(
    target: &ResolvedCloudModel,
    trace: &CloudHttpTraceContext,
    err: &genai::Error,
) {
    match err {
        genai::Error::WebModelCall { webc_error, .. }
        | genai::Error::WebAdapterCall { webc_error, .. } => match webc_error {
            genai::webc::Error::ResponseFailedStatus { status, body, headers } => {
                let headers = redact_header_map(headers.as_ref());
                let body = redact_text_body(body);
                error!(
                    cloud_http_trace = true,
                    request_id = %trace.request_id,
                    provider_id = %target.provider_id,
                    provider_name = %target.provider_name,
                    remote_model = %target.remote_model,
                    response_status = status.as_u16(),
                    response_headers = %headers,
                    response_body = %body,
                    "cloud provider request failed"
                );
            }
            other => {
                error!(
                    cloud_http_trace = true,
                    request_id = %trace.request_id,
                    provider_id = %target.provider_id,
                    provider_name = %target.provider_name,
                    remote_model = %target.remote_model,
                    error = %other,
                    "cloud provider request failed before a structured HTTP response was available"
                );
            }
        },
        genai::Error::HttpError { status, canonical_reason, body } => {
            error!(
                cloud_http_trace = true,
                request_id = %trace.request_id,
                provider_id = %target.provider_id,
                provider_name = %target.provider_name,
                remote_model = %target.remote_model,
                response_status = status.as_u16(),
                response_reason = %canonical_reason,
                response_body = %redact_text_body(body),
                "cloud provider stream request failed"
            );
        }
        other => {
            error!(
                cloud_http_trace = true,
                request_id = %trace.request_id,
                provider_id = %target.provider_id,
                provider_name = %target.provider_name,
                remote_model = %target.remote_model,
                error = %other,
                "cloud provider request failed"
            );
        }
    }
}

fn log_genai_error(action: &str, err: &genai::Error) {
    match err {
        genai::Error::WebModelCall { model_iden, webc_error } => {
            warn!(
                action,
                model = %model_iden,
                error = %webc_error,
                "genai web model call failed"
            );
        }
        genai::Error::WebAdapterCall { adapter_kind, webc_error } => {
            warn!(
                action,
                adapter = ?adapter_kind,
                error = %webc_error,
                "genai web adapter call failed"
            );
        }
        genai::Error::HttpError { status, canonical_reason, body } => {
            warn!(
                action,
                response_status = status.as_u16(),
                response_reason = %canonical_reason,
                response_body = %redact_text_body(body),
                "genai HTTP error"
            );
        }
        _ => {}
    }
}

// ============ redact ============

fn redact_headers(headers: BTreeMap<String, String>) -> BTreeMap<String, String> {
    headers
        .into_iter()
        .map(|(name, value)| {
            let redacted = redact_header_value(&name, &value);
            (name, redacted)
        })
        .collect()
}

fn redact_header_map(headers: &reqwest::header::HeaderMap) -> String {
    let redacted = headers
        .iter()
        .map(|(name, value)| {
            let value = value.to_str().unwrap_or("<non-utf8>");
            (name.as_str().to_owned(), redact_header_value(name.as_str(), value))
        })
        .collect::<BTreeMap<_, _>>();

    serde_json::to_string_pretty(&redacted)
        .unwrap_or_else(|_| "<failed to serialize response headers>".to_owned())
}

fn redact_header_value(name: &str, value: &str) -> String {
    if !header_is_sensitive(name) {
        return value.to_owned();
    }

    if name.eq_ignore_ascii_case("authorization") {
        return value
            .strip_prefix("Bearer ")
            .map(|secret| format!("Bearer {}", redact_secret(secret)))
            .unwrap_or_else(|| redact_secret(value));
    }

    redact_secret(value)
}

fn header_is_sensitive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "authorization"
        || lower == "proxy-authorization"
        || lower == "cookie"
        || lower == "set-cookie"
        || lower.contains("api-key")
        || lower.contains("token")
        || lower.contains("secret")
}

fn redact_secret(value: &str) -> String {
    if value.is_empty() {
        return "<redacted>".to_owned();
    }

    let len = value.chars().count();
    let prefix: String = value.chars().take(4).collect();
    let suffix: String = value.chars().rev().take(2).collect::<String>().chars().rev().collect();

    format!("{prefix}...{suffix} (redacted,len={len})")
}

fn redact_text_body(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .map(|value| redact_json_value(&value))
        .and_then(|value| serde_json::to_string_pretty(&value))
        .unwrap_or_else(|_| body.to_owned())
}

fn redact_json_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let redacted = map
                .iter()
                .map(|(key, value)| {
                    if json_key_is_sensitive(key) {
                        (key.clone(), Value::String(redact_secret_json(value)))
                    } else {
                        (key.clone(), redact_json_value(value))
                    }
                })
                .collect();
            Value::Object(redacted)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_json_value).collect()),
        _ => value.clone(),
    }
}

fn json_key_is_sensitive(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("api_key")
        || lower.contains("apikey")
        || lower.contains("token")
        || lower.contains("secret")
        || lower == "authorization"
}

fn redact_secret_json(value: &Value) -> String {
    match value {
        Value::String(text) => redact_secret(text),
        Value::Null => "<redacted>".to_owned(),
        other => format!("<redacted:{other}>"),
    }
}

#[cfg(test)]
mod test {
    use super::{
        CloudChatRequestConfig, GenaiChatResponseFormat, GenaiReasoningEffort,
        RESPONSES_PROBE_FAILURE_BACKOFF, RESPONSES_PROBE_SUCCESS_TTL, ResolvedCloudModel,
        adapter_kind_from_probe_result, build_cloud_http_request_body, build_genai_chat_options,
        build_openai_chat_completions_url, build_openai_request_url, ensure_genai_endpoint_base,
        extract_reasoning_content_from_raw_body, genai_usage_to_text_usage, redact_header_value,
        responses_probe_fresh, structured_output_to_genai_response_format,
    };
    use crate::domain::models::{
        ChatReasoningEffort, ConversationMessage as DomainConversationMessage,
        ConversationMessageContent, StructuredOutput, StructuredOutputJsonSchema,
    };
    use genai::adapter::AdapterKind;
    use serde_json::json;
    use slab_proto::openai::FunctionTool;
    use std::time::Duration;

    #[test]
    fn ensure_genai_endpoint_base_keeps_v1_path() {
        assert_eq!(
            ensure_genai_endpoint_base("https://api.openai.com/v1").unwrap(),
            "https://api.openai.com/v1/"
        );
    }

    #[test]
    fn build_openai_chat_completions_url_keeps_v1_path() {
        assert_eq!(
            build_openai_chat_completions_url("https://api.openai.com/v1").unwrap(),
            "https://api.openai.com/v1/chat/completions"
        );
    }

    #[test]
    fn request_url_follows_the_routed_adapter_kind() {
        assert_eq!(
            build_openai_request_url("https://api.openai.com/v1", AdapterKind::OpenAIResp).unwrap(),
            "https://api.openai.com/v1/responses"
        );
        assert_eq!(
            build_openai_request_url("https://api.openai.com/v1", AdapterKind::OpenAI).unwrap(),
            "https://api.openai.com/v1/chat/completions"
        );
    }

    #[test]
    fn probe_ttl_trusts_success_far_longer_than_failure() {
        assert!(responses_probe_fresh(true, RESPONSES_PROBE_SUCCESS_TTL - Duration::from_secs(1)));
        assert!(!responses_probe_fresh(true, RESPONSES_PROBE_SUCCESS_TTL + Duration::from_secs(1)));
        // A failed probe (unsupported route or transient error) retried after the short
        // backoff, so a blip never pins a provider to chat/completions for an hour.
        assert!(responses_probe_fresh(
            false,
            RESPONSES_PROBE_FAILURE_BACKOFF - Duration::from_secs(1)
        ));
        assert!(!responses_probe_fresh(
            false,
            RESPONSES_PROBE_FAILURE_BACKOFF + Duration::from_secs(1)
        ));
    }

    #[test]
    fn probe_result_routes_between_responses_and_chat_completions() {
        let probe = slab_cloud_provider::AdapterKindResolution::ProbeEndpoint;
        assert_eq!(adapter_kind_from_probe_result(probe, true), AdapterKind::OpenAIResp);
        assert_eq!(adapter_kind_from_probe_result(probe, false), AdapterKind::OpenAI);
        // Direct resolutions pass through untouched.
        assert_eq!(
            adapter_kind_from_probe_result(
                slab_cloud_provider::AdapterKindResolution::Kind(AdapterKind::OpenAIResp),
                false
            ),
            AdapterKind::OpenAIResp
        );
    }

    #[test]
    fn responses_trace_body_uses_responses_wire_shape() {
        let target = ResolvedCloudModel { adapter_kind: AdapterKind::OpenAIResp, ..make_target() };
        let payload = build_cloud_http_request_body(
            &target,
            &[make_message("system", "be terse"), make_message("user", "hello")],
            &CloudChatRequestConfig {
                max_tokens: Some(64),
                temperature: 0.7,
                top_p: None,
                structured_output: Some(StructuredOutput::JsonSchema(StructuredOutputJsonSchema {
                    name: "example_schema".to_owned(),
                    description: None,
                    strict: Some(true),
                    schema: json!({
                        "type": "object",
                        "properties": { "answer": { "type": "string" } }
                    }),
                })),
                reasoning_effort: None,
                verbosity: None,
                tools: vec![make_function_tool()],
                stream: false,
                include_usage: false,
            },
        );

        assert_eq!(payload["instructions"], "be terse", "system becomes instructions");
        assert_eq!(payload["input"][0]["role"], "user", "messages become input items");
        assert_eq!(payload["max_output_tokens"], 64, "responses cap field");
        assert!(payload.get("max_tokens").is_none());
        assert_eq!(payload["text"]["format"]["type"], "json_schema");
        assert_eq!(payload["text"]["format"]["name"], "example_schema");
        assert_eq!(payload["text"]["format"]["schema"]["additionalProperties"], false);
        // Responses tools are flattened — no nested `function` object.
        assert_eq!(payload["tools"][0]["type"], "function");
        assert_eq!(payload["tools"][0]["name"], "web_search");
        assert!(payload["tools"][0].get("function").is_none());
    }

    #[test]
    fn reasoning_extraction_reads_both_wire_shapes() {
        let chat_body = json!({
            "choices": [{ "message": { "reasoning_content": "  thinking…  " } }]
        });
        assert_eq!(
            extract_reasoning_content_from_raw_body(Some(&chat_body)),
            Some("thinking…".to_owned())
        );
        let responses_body = json!({
            "output": [
                { "type": "reasoning", "summary": [
                    { "type": "summary_text", "text": "step one" },
                    { "type": "summary_text", "text": "step two" },
                ]},
                { "type": "message", "content": [{ "type": "output_text", "text": "answer" }] },
            ]
        });
        assert_eq!(
            extract_reasoning_content_from_raw_body(Some(&responses_body)),
            Some("step one\nstep two".to_owned())
        );
        assert_eq!(extract_reasoning_content_from_raw_body(None), None);
    }

    #[test]
    fn redact_authorization_header() {
        assert_eq!(
            redact_header_value("authorization", "Bearer secret-token-value"),
            "Bearer secr...ue (redacted,len=18)"
        );
    }

    #[test]
    fn structured_output_json_object_maps_to_genai_json_mode() {
        let mapped =
            structured_output_to_genai_response_format(Some(&StructuredOutput::JsonObject));

        assert!(matches!(mapped, Some(GenaiChatResponseFormat::JsonMode)));
    }

    #[test]
    fn cloud_http_request_body_includes_json_schema_response_format() {
        let payload = build_cloud_http_request_body(
            &make_target(),
            &[make_message("user", "hello")],
            &CloudChatRequestConfig {
                max_tokens: Some(64),
                temperature: 0.7,
                top_p: None,
                structured_output: Some(StructuredOutput::JsonSchema(StructuredOutputJsonSchema {
                    name: "example_schema".to_owned(),
                    description: Some("example".to_owned()),
                    strict: Some(true),
                    schema: json!({
                        "type": "object",
                        "properties": {
                            "answer": { "type": "string" }
                        }
                    }),
                })),
                reasoning_effort: None,
                verbosity: None,
                tools: Vec::new(),
                stream: false,
                include_usage: false,
            },
        );

        assert_eq!(payload["response_format"]["type"], "json_schema");
        assert_eq!(payload["max_tokens"], 64);
        assert_eq!(payload["response_format"]["json_schema"]["name"], "example_schema");
        assert_eq!(payload["response_format"]["json_schema"]["strict"], true);
        assert_eq!(
            payload["response_format"]["json_schema"]["schema"]["additionalProperties"],
            false
        );
    }

    #[test]
    fn cloud_http_request_body_includes_openai_function_tools() {
        let payload = build_cloud_http_request_body(
            &make_target(),
            &[make_message("user", "hello")],
            &CloudChatRequestConfig {
                max_tokens: None,
                temperature: 0.7,
                top_p: None,
                structured_output: None,
                reasoning_effort: None,
                verbosity: None,
                tools: vec![make_function_tool()],
                stream: false,
                include_usage: false,
            },
        );

        assert_eq!(payload["tools"][0]["type"], "function");
        assert_eq!(payload["tools"][0]["function"]["name"], "web_search");
        assert_eq!(payload["tools"][0]["function"]["strict"], true);
        assert_eq!(payload["tools"][0]["function"]["parameters"]["type"], "object");
        // No explicit cap → the field must be omitted entirely so the provider
        // default applies (reasoning models spend max_tokens on reasoning first).
        assert!(payload.get("max_tokens").is_none());
    }

    /// Provider-reported usage maps to the neutral usage with `estimated:
    /// false` and the cache-hit detail preserved; an all-absent usage block
    /// (genai's null-usage default) maps to `None` so callers estimate.
    #[test]
    fn genai_usage_maps_to_reported_text_usage() {
        use genai::chat::{PromptTokensDetails, Usage as GenaiUsage};

        let reported = GenaiUsage {
            prompt_tokens: Some(1024),
            prompt_tokens_details: Some(PromptTokensDetails {
                cached_tokens: Some(512),
                ..PromptTokensDetails::default()
            }),
            completion_tokens: Some(8),
            total_tokens: Some(1032),
            ..GenaiUsage::default()
        };
        let mapped = genai_usage_to_text_usage(&reported).expect("reported usage maps");
        assert_eq!(mapped.prompt_tokens, 1024);
        assert_eq!(mapped.completion_tokens, 8);
        assert_eq!(mapped.total_tokens, 1032);
        assert_eq!(mapped.prompt_tokens_details.cached_tokens, 512);
        assert!(!mapped.estimated);

        // Total falls back to the sum when the provider omits it.
        let summed = GenaiUsage {
            prompt_tokens: Some(30),
            completion_tokens: Some(12),
            total_tokens: None,
            ..GenaiUsage::default()
        };
        assert_eq!(genai_usage_to_text_usage(&summed).expect("summed").total_tokens, 42);

        // Absent block → None (caller estimates).
        assert!(genai_usage_to_text_usage(&GenaiUsage::default()).is_none());
    }

    /// `capture_usage` must follow `include_usage`: genai only populates
    /// `StreamEnd.captured_usage` (and OpenAI-style providers only send the
    /// terminal usage chunk) when the flag is set.
    #[test]
    fn chat_options_capture_usage_follows_include_usage() {
        let base = CloudChatRequestConfig {
            max_tokens: None,
            temperature: 0.7,
            top_p: None,
            structured_output: None,
            reasoning_effort: None,
            verbosity: None,
            tools: Vec::new(),
            stream: true,
            include_usage: false,
        };

        let off = build_genai_chat_options(&base, false);
        assert_ne!(off.capture_usage, Some(true), "capture_usage must be off by default");

        let on = build_genai_chat_options(
            &CloudChatRequestConfig { include_usage: true, ..base },
            false,
        );
        assert_eq!(on.capture_usage, Some(true), "capture_usage must follow include_usage");
    }

    #[test]
    fn disabled_reasoning_effort_is_not_transmitted_to_cloud_payloads() {
        // `None` effort is the slab-local "thinking off" state; third-party
        // endpoints have no such wire value (chat/completions and responses
        // both 400 on "none"), so every egress shape must drop it.
        let disabled_config = CloudChatRequestConfig {
            max_tokens: None,
            temperature: 0.7,
            top_p: None,
            structured_output: None,
            reasoning_effort: Some(ChatReasoningEffort::None),
            verbosity: None,
            tools: Vec::new(),
            stream: false,
            include_usage: false,
        };

        let chat_payload = build_cloud_http_request_body(
            &make_target(),
            &[make_message("user", "hello")],
            &disabled_config,
        );
        assert!(
            chat_payload.get("reasoning_effort").is_none(),
            "chat/completions must not carry the disabled variant: {chat_payload}"
        );

        let responses_target =
            ResolvedCloudModel { adapter_kind: AdapterKind::OpenAIResp, ..make_target() };
        let responses_payload = build_cloud_http_request_body(
            &responses_target,
            &[make_message("user", "hello")],
            &disabled_config,
        );
        assert!(
            responses_payload.get("reasoning").is_none(),
            "responses must not carry the disabled variant: {responses_payload}"
        );

        let options = build_genai_chat_options(&disabled_config, false);
        assert!(
            options.reasoning_effort.is_none(),
            "genai-managed adapters must not carry the disabled variant"
        );

        // Real effort levels still transmit on both wire shapes.
        let enabled_config = CloudChatRequestConfig {
            reasoning_effort: Some(ChatReasoningEffort::Low),
            ..disabled_config
        };
        let chat_with_effort = build_cloud_http_request_body(
            &make_target(),
            &[make_message("user", "hello")],
            &enabled_config,
        );
        assert_eq!(chat_with_effort["reasoning_effort"], "low");
        let options_with_effort = build_genai_chat_options(&enabled_config, false);
        assert!(matches!(options_with_effort.reasoning_effort, Some(GenaiReasoningEffort::Low)));
    }

    fn make_target() -> ResolvedCloudModel {
        ResolvedCloudModel {
            provider_id: "openai".to_owned(),
            provider_name: "OpenAI".to_owned(),
            adapter_kind: AdapterKind::OpenAI,
            api_base: "https://api.openai.com/v1".to_owned(),
            api_key: "secret".to_owned(),
            remote_model: "gpt-4.1-mini".to_owned(),
        }
    }

    fn make_message(role: &str, text: &str) -> DomainConversationMessage {
        DomainConversationMessage {
            role: role.to_owned(),
            content: ConversationMessageContent::Text(text.to_owned()),
            name: None,
            tool_call_id: None,
            tool_calls: Vec::new(),
        }
    }

    fn make_function_tool() -> FunctionTool {
        let mut tool = FunctionTool::new(
            "web_search".to_owned(),
            Some([("type".to_owned(), json!("object"))].into_iter().collect()),
            Some(true),
        );
        tool.description = Some(Some("Search the web".to_owned()));
        tool
    }

    /// The cloud path against a local fake provider: streams that end early,
    /// requests that are never answered, and the `/responses` capability probe.
    mod fake_provider {
        use super::{
            CloudChatRequestConfig, ResolvedCloudModel, make_function_tool, make_message,
            make_target,
        };
        use crate::domain::models::{
            ChatCompletionCommand, ChatCompletionOutput, ChatStreamOptions, CloudChatParams,
            CommonChatParams, LocalChatParams,
        };
        use crate::domain::services::ChatService;
        use crate::domain::services::llm::cloud::{
            CloudDelta, CloudProviderConfig, RequestTimeouts, StreamTimeouts,
            cloud_chat_completion_with_timeouts, cloud_chat_stream_with_timeouts,
            resolve_chat_adapter_kind,
        };
        use crate::domain::services::llm::fake_openai::{FakeCloud, Reply, spawn_fake_cloud};
        use crate::error::AppCoreError;
        use crate::test_support::{TEST_PROVIDER_ID, TestAppCore, cloud_chat_model_command};
        use futures::StreamExt;
        use genai::adapter::AdapterKind;
        use serde_json::{Value, json};
        use slab_config::{ApiStyle, ProviderFamily};
        use slab_types::{ConversationMessage, ConversationMessageContent};
        use std::time::Duration;

        type Events = Vec<Result<CloudDelta, AppCoreError>>;

        /// Timeouts short enough for a test; everything runs on localhost.
        const STREAM_TIMEOUTS: StreamTimeouts = StreamTimeouts {
            connect: Duration::from_secs(5),
            first_chunk: Duration::from_millis(300),
            idle: Duration::from_millis(200),
        };
        const REQUEST_TIMEOUTS: RequestTimeouts =
            RequestTimeouts { connect: Duration::from_secs(5), total: Duration::from_millis(400) };
        /// A test fails when a stream is still pending here instead of hanging.
        const NEVER: Duration = Duration::from_secs(5);

        /// One Chat Completions chunk. `finish_reason` is the provider's stop
        /// reason on the last chunk of the choice and `None` before it.
        fn chat_chunk(delta: Value, finish_reason: Option<&str>) -> String {
            json!({
                "id": "chatcmpl-test",
                "object": "chat.completion",
                "created": 0,
                "model": "gpt-4.1-mini",
                "choices": [{ "index": 0, "delta": delta, "finish_reason": finish_reason }],
            })
            .to_string()
        }

        fn tool_call() -> Value {
            json!({
                "tool_calls": [{
                    "index": 0,
                    "id": "call_1",
                    "function": { "name": "web_search", "arguments": "{\"q\":\"slab\"}" },
                }],
            })
        }

        /// A complete reply: two text chunks, the finish chunk, `[DONE]`.
        fn complete_text_frames() -> Vec<String> {
            vec![
                chat_chunk(json!({ "content": "Hel" }), None),
                chat_chunk(json!({ "content": "lo" }), None),
                chat_chunk(json!({}), Some("stop")),
                "[DONE]".to_owned(),
            ]
        }

        fn responses_delta(text: &str) -> String {
            json!({
                "type": "response.output_text.delta",
                "output_index": 0,
                "content_index": 0,
                "delta": text,
            })
            .to_string()
        }

        async fn stream_from_fake(
            fake: &FakeCloud,
            adapter_kind: AdapterKind,
            with_tools: bool,
        ) -> Events {
            let target = ResolvedCloudModel {
                adapter_kind,
                api_base: fake.api_base.clone(),
                ..make_target()
            };
            let config = CloudChatRequestConfig {
                max_tokens: None,
                temperature: 0.7,
                top_p: None,
                structured_output: None,
                reasoning_effort: None,
                verbosity: None,
                tools: if with_tools { vec![make_function_tool()] } else { Vec::new() },
                stream: true,
                include_usage: true,
            };
            let stream = cloud_chat_stream_with_timeouts(
                &target,
                &[make_message("user", "hello")],
                config,
                false,
                STREAM_TIMEOUTS,
            )
            .await
            .expect("the stream opens");
            let mut events = Events::new();
            let mut stream = stream;
            while let Some(event) =
                tokio::time::timeout(NEVER, stream.next()).await.expect("the stream stalled")
            {
                events.push(event);
            }
            events
        }

        fn text_of(events: &Events) -> String {
            events
                .iter()
                .filter_map(|event| match event {
                    Ok(CloudDelta::Content(text)) => Some(text.as_str()),
                    _ => None,
                })
                .collect()
        }

        fn ends_with_a_cut_off_error(events: &Events, expected: &str) {
            assert!(
                !events.iter().any(|event| matches!(event, Ok(CloudDelta::Completed { .. }))),
                "a cut-off reply must not pass for a finished one: {events:?}"
            );
            match events.last() {
                Some(Err(AppCoreError::BackendNotReady(message))) => {
                    assert!(message.contains(expected), "unexpected error: {message}");
                }
                other => panic!("the stream must end with an error, got {other:?}"),
            }
        }

        #[tokio::test]
        async fn a_stream_that_ends_before_done_is_an_error_not_a_finished_reply() {
            let fake = spawn_fake_cloud(
                Reply::Sse(vec![
                    chat_chunk(json!({ "content": "Hel" }), None),
                    chat_chunk(json!({ "content": "lo" }), None),
                ]),
                Reply::Status(404, "no responses route"),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAI, false).await;

            assert_eq!(text_of(&events), "Hello", "the text that did arrive is kept");
            ends_with_a_cut_off_error(&events, "ended before a terminal event");
        }

        #[tokio::test]
        async fn a_complete_stream_ends_with_the_stop_reason() {
            let fake = spawn_fake_cloud(
                Reply::Sse(complete_text_frames()),
                Reply::Status(404, "no responses route"),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAI, false).await;

            assert_eq!(text_of(&events), "Hello");
            match events.last() {
                Some(Ok(CloudDelta::Completed { stop_reason, tool_calls, usage })) => {
                    assert_eq!(stop_reason.as_deref(), Some("stop"));
                    assert!(tool_calls.is_empty());
                    assert!(usage.is_none(), "the fake reports no usage");
                }
                other => panic!("the stream must end with the completion, got {other:?}"),
            }
        }

        /// The native tool calls only finalize in the terminal event: a stream that
        /// ends before it used to turn a tool call into a finished plain reply.
        #[tokio::test]
        async fn a_tool_call_cut_off_before_done_is_not_dropped_silently() {
            let fake = spawn_fake_cloud(
                Reply::Sse(vec![
                    chat_chunk(json!({ "content": "Let me look." }), None),
                    chat_chunk(tool_call(), None),
                ]),
                Reply::Status(404, "no responses route"),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAI, true).await;

            assert_eq!(text_of(&events), "Let me look.");
            ends_with_a_cut_off_error(&events, "ended before a terminal event");
        }

        /// The Responses adapter closes a body that ended early with an end event
        /// that carries no stop reason; a real one always names the outcome.
        #[tokio::test]
        async fn a_responses_stream_that_never_completes_is_an_error() {
            let fake = spawn_fake_cloud(
                Reply::Status(404, "no chat completions route"),
                Reply::Sse(vec![responses_delta("Hel"), responses_delta("lo")]),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAIResp, false).await;

            assert_eq!(text_of(&events), "Hello");
            ends_with_a_cut_off_error(&events, "ended before it was completed");
        }

        #[tokio::test]
        async fn a_completed_responses_stream_ends_normally() {
            let completed = json!({
                "type": "response.completed",
                "response": { "id": "resp_1", "status": "completed", "model": "gpt-4.1-mini", "output": [] },
            })
            .to_string();
            let fake = spawn_fake_cloud(
                Reply::Status(404, "no chat completions route"),
                Reply::Sse(vec![responses_delta("Hel"), responses_delta("lo"), completed]),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAIResp, false).await;

            assert_eq!(text_of(&events), "Hello");
            match events.last() {
                Some(Ok(CloudDelta::Completed { stop_reason, tool_calls, .. })) => {
                    assert_eq!(stop_reason.as_deref(), Some("completed"));
                    assert!(tool_calls.is_empty());
                }
                other => panic!("the stream must end with the completion, got {other:?}"),
            }
        }

        /// A provider that reports an error mid-stream may still close with
        /// `[DONE]`. genai keeps reading past the error; the first one ends the
        /// stream for slab, so nothing after it reaches a consumer.
        #[tokio::test]
        async fn a_stream_ends_at_its_first_error() {
            let in_stream_error =
                json!({ "error": { "message": "upstream failed", "type": "server_error", "code": null } })
                    .to_string();
            let fake = spawn_fake_cloud(
                Reply::Sse(vec![
                    chat_chunk(json!({ "content": "Hel" }), None),
                    in_stream_error,
                    chat_chunk(json!({ "content": "lo" }), None),
                    "[DONE]".to_owned(),
                ]),
                Reply::Status(404, "no responses route"),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAI, false).await;

            match events.as_slice() {
                [Ok(CloudDelta::Content(text)), Err(_)] if text == "Hel" => {}
                other => panic!("the stream must end at the error, got {other:?}"),
            }
        }

        // ── timeouts ──

        /// A provider that accepted the request and stopped answering used to
        /// hold the stream for good: no layer put a limit on it.
        #[tokio::test]
        async fn a_request_that_is_never_answered_fails_at_the_first_chunk_timeout() {
            let fake =
                spawn_fake_cloud(Reply::NoAnswer, Reply::Status(404, "no responses route")).await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAI, false).await;

            match events.as_slice() {
                [Err(AppCoreError::BackendNotReady(message))]
                    if message.contains("timeout") && message.contains("first chunk") => {}
                other => panic!("expected the first-chunk timeout, got {other:?}"),
            }
        }

        /// A stream that goes silent after it started is cut at the idle limit.
        /// The wording keeps `classify_llm_error` seeing a timeout.
        #[tokio::test]
        async fn a_stream_that_goes_silent_fails_at_the_idle_timeout() {
            let fake = spawn_fake_cloud(
                Reply::Stall(vec![chat_chunk(json!({ "content": "Hel" }), None)]),
                Reply::Status(404, "no responses route"),
            )
            .await;

            let events = stream_from_fake(&fake, AdapterKind::OpenAI, false).await;

            match events.as_slice() {
                [Ok(CloudDelta::Content(text)), Err(AppCoreError::BackendNotReady(message))]
                    if text == "Hel"
                        && message.contains("timeout")
                        && message.contains("no chunk arrived") => {}
                other => panic!("expected the idle timeout, got {other:?}"),
            }
        }

        #[tokio::test]
        async fn a_non_streaming_request_that_is_never_answered_fails_at_the_request_timeout() {
            let fake =
                spawn_fake_cloud(Reply::NoAnswer, Reply::Status(404, "no responses route")).await;
            let target = ResolvedCloudModel {
                adapter_kind: AdapterKind::OpenAI,
                api_base: fake.api_base.clone(),
                ..make_target()
            };
            let config = CloudChatRequestConfig {
                max_tokens: None,
                temperature: 0.7,
                top_p: None,
                structured_output: None,
                reasoning_effort: None,
                verbosity: None,
                tools: Vec::new(),
                stream: false,
                include_usage: false,
            };

            let result = tokio::time::timeout(
                NEVER,
                cloud_chat_completion_with_timeouts(
                    &target,
                    &[make_message("user", "hello")],
                    config,
                    false,
                    REQUEST_TIMEOUTS,
                ),
            )
            .await
            .expect("the request never came back");

            // The cap comes from the HTTP client; its wording does not say it
            // was a timeout, so the mapping has to.
            match result {
                Err(AppCoreError::BackendNotReady(message)) if message.contains("timeout") => {}
                other => panic!("expected the request timeout, got {other:?}"),
            }
        }

        /// Through the chat route: the reply a client receives for a cut-off
        /// stream ends with an error chunk and carries no finish chunk.
        #[tokio::test]
        async fn a_cut_off_cloud_reply_ends_the_chat_stream_with_an_error() {
            let fake = spawn_fake_cloud(
                Reply::Sse(vec![
                    chat_chunk(json!({ "content": "Hel" }), None),
                    chat_chunk(json!({ "content": "lo" }), None),
                ]),
                Reply::Status(404, "no responses route"),
            )
            .await;
            let app =
                TestAppCore::new_with_cloud_provider(&fake.api_base, ApiStyle::ChatCompletions)
                    .await;
            app.model
                .create_model(cloud_chat_model_command("cloud-cut-off", TEST_PROVIDER_ID))
                .await
                .expect("create the cloud model");

            let output = ChatService::new(app.model_state.clone())
                .create_chat_completion(streaming_command("cloud-cut-off"))
                .await
                .expect("the stream opens");
            let ChatCompletionOutput::Stream(mut stream) = output else {
                panic!("expected a stream");
            };
            let mut chunks = Vec::new();
            while let Some(chunk) = stream.next().await {
                chunks.push(chunk);
            }

            let wire = chunks.join("\n");
            assert!(wire.contains("Hel") && wire.contains("lo"), "{wire}");
            assert!(wire.contains("ended before a terminal event"), "{wire}");
            assert!(!wire.contains(r#""finish_reason":"stop""#), "{wire}");
        }

        fn streaming_command(model: &str) -> ChatCompletionCommand {
            ChatCompletionCommand {
                id: None,
                model: model.to_owned(),
                messages: vec![ConversationMessage {
                    role: "user".to_owned(),
                    content: ConversationMessageContent::Text("hello".to_owned()),
                    name: None,
                    tool_call_id: None,
                    tool_calls: Vec::new(),
                }],
                tools: Vec::new(),
                agent_trace: None,
                continue_generation: false,
                common: CommonChatParams {
                    max_tokens: None,
                    temperature: None,
                    top_p: None,
                    top_k: None,
                    min_p: None,
                    presence_penalty: None,
                    repetition_penalty: None,
                    n: 1,
                    stream: true,
                    stop: vec![],
                    stream_options: ChatStreamOptions::default(),
                },
                local: LocalChatParams::default(),
                cloud: CloudChatParams::default(),
            }
        }

        // ── the `/responses` capability probe ──

        const NO_ROUTE: Reply = Reply::Status(404, "no responses route");

        /// The probe counts every status but 404/405 as "the route exists".
        fn route_exists() -> Reply {
            Reply::Status(400, "unknown model")
        }

        /// A provider on `auto`, whose address decides whether it is probed.
        fn probed_provider(id: &str, api_base: &str) -> CloudProviderConfig {
            CloudProviderConfig {
                id: id.to_owned(),
                family: ProviderFamily::OpenaiCompatible,
                name: "Fake cloud".to_owned(),
                api_base: api_base.to_owned(),
                api_style: ApiStyle::Auto,
                api_key: Some("test-key".to_owned()),
                api_key_env: None,
            }
        }

        /// The probe result is remembered per provider AND address: one taken
        /// at the old address says nothing about the new one.
        #[tokio::test]
        async fn a_changed_api_base_is_probed_again() {
            let old = spawn_fake_cloud(NO_ROUTE, route_exists()).await;
            let new = spawn_fake_cloud(route_exists(), NO_ROUTE).await;
            let at_old = probed_provider("probe-cache-address", &old.api_base);
            let at_new = probed_provider("probe-cache-address", &new.api_base);

            assert_eq!(
                resolve_chat_adapter_kind(&at_old, "gpt-4.1-mini").await,
                AdapterKind::OpenAIResp
            );
            assert_eq!(
                resolve_chat_adapter_kind(&at_new, "gpt-4.1-mini").await,
                AdapterKind::OpenAI,
                "a changed address must be probed, not taken from the old one's result"
            );
        }

        /// A real `/responses` request answered with 404 means the remembered
        /// probe result is stale; it is dropped so the next request probes again
        /// instead of failing against the missing route for an hour. Covered for
        /// both ways of asking: a non-streaming request fails when it is made, a
        /// stream when it is first polled.
        #[tokio::test]
        async fn a_responses_request_answered_404_drops_the_probe_result() {
            let fake = spawn_fake_cloud(route_exists(), route_exists()).await;
            let messages = [make_message("user", "hello")];

            for (id, stream) in
                [("probe-cache-invalidate", false), ("probe-cache-invalidate-stream", true)]
            {
                let provider = probed_provider(id, &fake.api_base);
                fake.answer_responses_with(route_exists());
                assert_eq!(
                    resolve_chat_adapter_kind(&provider, "gpt-4.1-mini").await,
                    AdapterKind::OpenAIResp
                );

                // The address behind the provider loses the route.
                fake.answer_responses_with(NO_ROUTE);
                let target = ResolvedCloudModel {
                    provider_id: id.to_owned(),
                    adapter_kind: AdapterKind::OpenAIResp,
                    api_base: fake.api_base.clone(),
                    ..make_target()
                };
                let config = CloudChatRequestConfig {
                    max_tokens: None,
                    temperature: 0.7,
                    top_p: None,
                    structured_output: None,
                    reasoning_effort: None,
                    verbosity: None,
                    tools: Vec::new(),
                    stream,
                    include_usage: false,
                };
                let failed = if stream {
                    let mut stream = cloud_chat_stream_with_timeouts(
                        &target,
                        &messages,
                        config,
                        false,
                        STREAM_TIMEOUTS,
                    )
                    .await
                    .expect("the stream opens");
                    matches!(
                        tokio::time::timeout(NEVER, stream.next())
                            .await
                            .expect("the stream stalled"),
                        Some(Err(_))
                    )
                } else {
                    cloud_chat_completion_with_timeouts(
                        &target,
                        &messages,
                        config,
                        false,
                        REQUEST_TIMEOUTS,
                    )
                    .await
                    .is_err()
                };
                assert!(failed, "the route is gone");

                assert_eq!(
                    resolve_chat_adapter_kind(&provider, "gpt-4.1-mini").await,
                    AdapterKind::OpenAI,
                    "a probe result the endpoint contradicted must not be trusted"
                );
            }
        }
    }
}
