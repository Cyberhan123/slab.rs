//! OpenAI-compatible chat completion routes.

mod cloud;
mod gbnf;
pub(crate) mod local;
mod params;
pub(crate) mod sampling;
mod session;
mod streaming;
mod template;

// Single-symbol re-export: the model catalog uses the template's
// `enable_thinking` reference as the "supports reasoning effort tiers"
// capability signal for the harness model/list surface.
pub(crate) use template::template_supports_thinking;

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use futures::stream::BoxStream;
use slab_agent::{CompactPort, NoopCompactPort};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::context::ModelState;
use crate::domain::models::{
    ChatCompletionCommand, ChatCompletionOutput, ChatCompletionResult, ChatResultChoice,
    ChatStreamChunk, ConversationMessage as DomainConversationMessage, ConversationMessageContent,
    TextCompletionCommand, TextCompletionOutput, TextCompletionResult, TextGenerationResponse,
    TextResultChoice, assistant_message_from_text_response,
};
use crate::domain::services::agent::maybe_compact_messages;
use crate::domain::services::llm::{
    build_estimated_usage, cloud::CloudChatRequestConfig, finish_reason_from_token_budget,
};
use crate::error::AppCoreError;
#[cfg(test)]
use params::validate_cloud_structured_output;
use params::{
    apply_stop_sequences, merge_usage, text_response_has_visible_output,
    validate_chat_route_params, validate_text_route_params,
};
use session::{build_messages, persist_session_message};
use streaming::{
    build_chunk, build_error_chunk, build_finish_chunk, build_reasoning_chunk, build_role_chunk,
    build_tool_calls_chunk, build_usage_chunk, into_text_completion_stream,
    with_stream_session_persistence,
};

const SYSTEM_FINGERPRINT: &str = "b-slab";

enum GeneratedChatOutput {
    Text(TextGenerationResponse),
    Stream(BoxStream<'static, ChatStreamChunk>),
}

#[derive(Clone)]
pub struct ChatService {
    state: ModelState,
    /// Compaction policy. Defaults to [`NoopCompactPort`] for callers that
    /// construct `ChatService::new` directly (including the summarizer's own
    /// internal completion call — the structural recursion guard). The app
    /// wiring injects the shared `SummarizingCompactPort` via [`Self::new_with_compact`].
    compact: Arc<dyn CompactPort>,
}

impl ChatService {
    pub fn new(state: ModelState) -> Self {
        Self { state, compact: Arc::new(NoopCompactPort::default()) }
    }

    /// Construct with an explicit compaction policy (the shared summarizing port).
    pub fn new_with_compact(state: ModelState, compact: Arc<dyn CompactPort>) -> Self {
        Self { state, compact }
    }

    pub async fn create_chat_completion(
        &self,
        command: ChatCompletionCommand,
    ) -> Result<ChatCompletionOutput, AppCoreError> {
        create_chat_completion_with_state(self.state.clone(), self.compact.clone(), command).await
    }

    pub async fn create_text_completion(
        &self,
        command: TextCompletionCommand,
    ) -> Result<TextCompletionOutput, AppCoreError> {
        create_text_completion_with_state(self.state.clone(), command).await
    }
}

pub(crate) async fn resolve_requested_model(
    state: &ModelState,
    requested_model: &str,
) -> Result<String, AppCoreError> {
    let trimmed = requested_model.trim();
    if !trimmed.is_empty() {
        return Ok(trimmed.to_owned());
    }

    let options = crate::domain::services::model::list_chat_models_from_state(state).await?;
    let preferred = options
        .iter()
        .find(|item| item.downloaded || item.provider_id.is_some())
        .or_else(|| options.first());

    preferred
        .map(|item| item.id.clone())
        .ok_or_else(|| AppCoreError::BadRequest("no chat-compatible models are configured".into()))
}

async fn create_chat_completion_with_state(
    state: ModelState,
    compact: Arc<dyn CompactPort>,
    command: ChatCompletionCommand,
) -> Result<ChatCompletionOutput, AppCoreError> {
    if command.common.stream && command.common.n > 1 {
        return Err(AppCoreError::NotImplemented("streaming with n > 1 is not supported".into()));
    }

    let resolved_model = resolve_requested_model(&state, &command.model).await?;
    let continue_generation = command.continue_generation;
    let user_content = command
        .messages
        .iter()
        .rev()
        .find(|message| message.role == "user")
        .map(DomainConversationMessage::rendered_text)
        .unwrap_or_default();

    // Resolve sampling: request > model effort-preset > built-in effort preset.
    // This finally applies the model's `runtime_presets` (flat default + optional
    // per-effort overrides) to the call — they were parsed/stored but ignored
    // before — and pairs thinking-strength with convergent sampling.
    let model_presets =
        crate::domain::services::model::runtime_presets_for(&state, &resolved_model).await;
    let sampling = sampling::resolve_sampling(
        &command.common,
        command.cloud.reasoning_effort,
        model_presets.as_ref(),
    );
    let max_tokens = sampling.max_tokens;
    let temperature = sampling.temperature;
    let route_to_cloud =
        crate::domain::services::llm::should_route_to_cloud(&state, &resolved_model).await?;
    let telemetry_config = state.pmid().config().telemetry;
    let capture_content = telemetry_config.capture_content;
    let gen_ai_provider = if route_to_cloud { "cloud" } else { "local" };
    let gen_ai_started_at = Instant::now();
    if command.common.stream && route_to_cloud && !command.common.stop.is_empty() {
        return Err(AppCoreError::NotImplemented(
            "streaming with stop is not supported for cloud chat completions".into(),
        ));
    }
    validate_chat_route_params(route_to_cloud, &command)?;

    debug!(
        model = %resolved_model,
        prompt_len = user_content.len(),
        stream = command.common.stream,
        continue_generation,
        session_id = ?command.id,
        "chat completion request"
    );

    let mut resolved_messages =
        build_messages(&state, command.id.as_deref(), &command.messages).await?;
    // Auto-compaction: summarize older history when token pressure exceeds the
    // model's context window, before the LLM call. The summarizing port resolves
    // the window itself from the model catalog. A compaction failure is
    // non-fatal — log and continue with the uncompacted messages.
    if let Err(error) =
        maybe_compact_messages(compact.as_ref(), &resolved_model, &mut resolved_messages, false)
            .await
    {
        warn!(%error, "context compaction skipped before chat completion");
    }
    let latest_user_message = command
        .messages
        .iter()
        .rev()
        .find(|message| message.role == "user" && message.has_meaningful_content())
        .cloned();

    if let Some(session_id) = command.id.as_deref().filter(|_| !continue_generation) {
        if let Some(message) = latest_user_message.as_ref() {
            persist_session_message(&state, session_id, message).await;
        } else if !user_content.trim().is_empty() {
            persist_session_message(
                &state,
                session_id,
                &DomainConversationMessage {
                    role: "user".into(),
                    content: ConversationMessageContent::Text(user_content.clone()),
                    name: None,
                    tool_call_id: None,
                    tool_calls: Vec::new(),
                },
            )
            .await;
        }
    }

    if command.common.stream {
        let generated = if route_to_cloud {
            cloud::create_chat_completion(
                &state,
                &resolved_model,
                &resolved_messages,
                CloudChatRequestConfig {
                    max_tokens: sampling.explicit_max_tokens,
                    temperature,
                    top_p: sampling.top_p,
                    structured_output: command.cloud.structured_output.clone(),
                    reasoning_effort: command.cloud.reasoning_effort,
                    verbosity: command.cloud.verbosity,
                    tools: command.tools.clone(),
                    stream: true,
                    include_usage: command.common.stream_options.include_usage,
                },
            )
            .await?
        } else {
            local::create_chat_completion(
                &state,
                &resolved_model,
                &resolved_messages,
                local::LocalChatRequestConfig {
                    session_id: command.local.session_key.clone().or(command.id.clone()),
                    max_tokens,
                    temperature,
                    top_p: sampling.top_p,
                    top_k: sampling.top_k,
                    min_p: sampling.min_p,
                    presence_penalty: sampling.presence_penalty,
                    repetition_penalty: sampling.repetition_penalty,
                    reasoning_effort: command.cloud.reasoning_effort,
                    verbosity: command.cloud.verbosity,
                    thinking_budget: sampling.thinking_budget,
                    reasoning_guidance_in_context: command.local.reasoning_guidance_in_context,
                    allow_local_image_paths: command.local.allow_local_image_paths,
                    gbnf: command.local.gbnf.clone(),
                    structured_output: command.local.structured_output.clone(),
                    tools: command.tools.clone(),
                    stop: command.common.stop.clone(),
                    agent_trace: command.agent_trace.clone(),
                    stream: true,
                    include_usage: command.common.stream_options.include_usage,
                },
            )
            .await?
        };

        return match generated {
            GeneratedChatOutput::Text(text) => {
                let assistant_message = assistant_message_from_text_response(&text);
                if let Some(session_id) = command.id.as_deref() {
                    persist_session_message(&state, session_id, &assistant_message).await;
                }

                let response = ChatCompletionResult {
                    id: format!("chatcmpl-{}", Uuid::new_v4()),
                    object: "chat.completion".into(),
                    created: Utc::now().timestamp(),
                    model: resolved_model.clone(),
                    system_fingerprint: SYSTEM_FINGERPRINT.into(),
                    choices: vec![ChatResultChoice {
                        index: 0,
                        message: assistant_message,
                        finish_reason: text.finish_reason.or(Some("stop".into())),
                    }],
                    usage: text.usage,
                };
                record_gen_ai_chat_completion(
                    gen_ai_provider,
                    &resolved_model,
                    &resolved_messages,
                    &command.tools,
                    &response,
                    capture_content,
                    gen_ai_started_at.elapsed(),
                );
                Ok(ChatCompletionOutput::Json(response))
            }
            GeneratedChatOutput::Stream(stream) => {
                record_gen_ai_chat_stream_started(
                    gen_ai_provider,
                    &resolved_model,
                    &resolved_messages,
                    &command.tools,
                    capture_content,
                    gen_ai_started_at.elapsed(),
                );
                let stream = match command.id.clone() {
                    Some(session_id) => {
                        with_stream_session_persistence(stream, state.clone(), session_id)
                    }
                    None => stream,
                };
                Ok(ChatCompletionOutput::Stream(stream))
            }
        };
    }

    let mut choices = Vec::new();
    let mut usage = None;
    for index in 0..command.common.n {
        let mut generated = if route_to_cloud {
            generate_cloud_chat_text(
                &state,
                &resolved_model,
                &resolved_messages,
                CloudChatRequestConfig {
                    max_tokens: sampling.explicit_max_tokens,
                    temperature,
                    top_p: sampling.top_p,
                    structured_output: command.cloud.structured_output.clone(),
                    reasoning_effort: command.cloud.reasoning_effort,
                    verbosity: command.cloud.verbosity,
                    tools: command.tools.clone(),
                    stream: false,
                    include_usage: false,
                },
            )
            .await?
        } else {
            generate_local_chat_text(
                &state,
                &resolved_model,
                &resolved_messages,
                local::LocalChatRequestConfig {
                    session_id: command.local.session_key.clone().or(command.id.clone()),
                    max_tokens,
                    temperature,
                    top_p: sampling.top_p,
                    top_k: sampling.top_k,
                    min_p: sampling.min_p,
                    presence_penalty: sampling.presence_penalty,
                    repetition_penalty: sampling.repetition_penalty,
                    reasoning_effort: command.cloud.reasoning_effort,
                    verbosity: command.cloud.verbosity,
                    thinking_budget: sampling.thinking_budget,
                    reasoning_guidance_in_context: command.local.reasoning_guidance_in_context,
                    allow_local_image_paths: command.local.allow_local_image_paths,
                    gbnf: command.local.gbnf.clone(),
                    structured_output: command.local.structured_output.clone(),
                    tools: command.tools.clone(),
                    stop: command.common.stop.clone(),
                    agent_trace: command.agent_trace.clone(),
                    stream: false,
                    include_usage: false,
                },
            )
            .await?
        };

        if route_to_cloud {
            let (trimmed_text, stop_matched) =
                apply_stop_sequences(&generated.text, &command.common.stop);
            if stop_matched {
                generated.text = trimmed_text;
                generated.finish_reason = Some("stop".into());
            }
        }

        merge_usage(&mut usage, generated.usage.clone());
        if !text_response_has_visible_output(&generated) {
            warn!(
                model = %resolved_model,
                route = if route_to_cloud { "cloud" } else { "local" },
                finish_reason = generated.finish_reason.as_deref().unwrap_or("unknown"),
                prompt_tokens = generated.usage.as_ref().map(|value| value.prompt_tokens).unwrap_or(0),
                completion_tokens = generated.tokens_used.unwrap_or(0),
                total_tokens = generated.usage.as_ref().map(|value| value.total_tokens).unwrap_or(0),
                usage_estimated = generated.usage.as_ref().map(|value| value.estimated).unwrap_or(true),
                message_count = resolved_messages.len(),
                "chat completion returned without visible assistant output"
            );
        }
        let assistant_message = assistant_message_from_text_response(&generated);
        choices.push(ChatResultChoice {
            index,
            message: assistant_message,
            finish_reason: generated.finish_reason.or(Some("stop".into())),
        });
    }

    info!(
        model = %resolved_model,
        output_len = choices
            .first()
            .map(|choice| choice.message.rendered_text().len())
            .unwrap_or_default(),
        "chat completion done"
    );

    if let Some(session_id) = command.id.as_deref()
        && let Some(first_choice) = choices.first()
    {
        persist_session_message(&state, session_id, &first_choice.message).await;
    }

    let response = ChatCompletionResult {
        id: format!("chatcmpl-{}", Uuid::new_v4()),
        object: "chat.completion".into(),
        created: Utc::now().timestamp(),
        model: resolved_model.clone(),
        system_fingerprint: SYSTEM_FINGERPRINT.into(),
        choices,
        usage,
    };
    record_gen_ai_chat_completion(
        gen_ai_provider,
        &resolved_model,
        &resolved_messages,
        &command.tools,
        &response,
        capture_content,
        gen_ai_started_at.elapsed(),
    );

    Ok(ChatCompletionOutput::Json(response))
}

fn record_gen_ai_chat_stream_started(
    provider_name: &str,
    model: &str,
    input_messages: &[DomainConversationMessage],
    tools: &[slab_proto::openai::FunctionTool],
    capture_content: bool,
    duration: Duration,
) {
    slab_otel::metrics::record_gen_ai_operation_duration(
        provider_name,
        model,
        slab_otel::gen_ai::OPERATION_CHAT,
        duration,
    );
    if capture_content {
        let input_messages = slab_otel::gen_ai::messages_attribute(input_messages, true)
            .unwrap_or_else(|| serde_json::json!([]));
        let tool_definitions = slab_otel::gen_ai::tool_definitions_attribute(tools, true)
            .unwrap_or_else(|| serde_json::json!([]));
        info!(
            target: "slab_otel::gen_ai",
            otel_attributes = %serde_json::json!({
                "gen_ai.provider.name": provider_name,
                "gen_ai.operation.name": slab_otel::gen_ai::OPERATION_CHAT,
                "gen_ai.request.model": model,
                "gen_ai.input.messages": input_messages,
                "gen_ai.tool.definitions": tool_definitions,
            }),
            "gen_ai chat stream started"
        );
    } else {
        info!(
            target: "slab_otel::gen_ai",
            otel_attributes = %serde_json::json!({
                "gen_ai.provider.name": provider_name,
                "gen_ai.operation.name": slab_otel::gen_ai::OPERATION_CHAT,
                "gen_ai.request.model": model,
            }),
            "gen_ai chat stream started"
        );
    }
}

fn record_gen_ai_chat_completion(
    provider_name: &str,
    request_model: &str,
    input_messages: &[DomainConversationMessage],
    tools: &[slab_proto::openai::FunctionTool],
    response: &ChatCompletionResult,
    capture_content: bool,
    duration: Duration,
) {
    slab_otel::metrics::record_gen_ai_operation_duration(
        provider_name,
        request_model,
        slab_otel::gen_ai::OPERATION_CHAT,
        duration,
    );
    if let Some(usage) = response.usage.as_ref() {
        slab_otel::metrics::record_gen_ai_token_usage(
            provider_name,
            request_model,
            slab_otel::metrics::GenAiTokenType::Input,
            usage.prompt_tokens.into(),
        );
        slab_otel::metrics::record_gen_ai_token_usage(
            provider_name,
            request_model,
            slab_otel::metrics::GenAiTokenType::Output,
            usage.completion_tokens.into(),
        );
    }

    let input_tokens = response.usage.as_ref().map(|usage| usage.prompt_tokens).unwrap_or_default();
    let output_tokens =
        response.usage.as_ref().map(|usage| usage.completion_tokens).unwrap_or_default();
    let finish_reasons = slab_otel::gen_ai::finish_reasons_attribute(
        response
            .choices
            .iter()
            .map(|choice| choice.finish_reason.clone().unwrap_or_else(|| "unknown".to_owned())),
    );

    if capture_content {
        let input_messages = slab_otel::gen_ai::messages_attribute(input_messages, true)
            .unwrap_or_else(|| serde_json::json!([]));
        let output_messages =
            response.choices.iter().map(|choice| choice.message.clone()).collect::<Vec<_>>();
        let output_messages = slab_otel::gen_ai::messages_attribute(&output_messages, true)
            .unwrap_or_else(|| serde_json::json!([]));
        let tool_definitions = slab_otel::gen_ai::tool_definitions_attribute(tools, true)
            .unwrap_or_else(|| serde_json::json!([]));
        info!(
            target: "slab_otel::gen_ai",
            otel_attributes = %serde_json::json!({
                "gen_ai.provider.name": provider_name,
                "gen_ai.operation.name": slab_otel::gen_ai::OPERATION_CHAT,
                "gen_ai.request.model": request_model,
                "gen_ai.response.model": response.model.as_str(),
                "gen_ai.response.id": response.id.as_str(),
                "gen_ai.usage.input_tokens": input_tokens,
                "gen_ai.usage.output_tokens": output_tokens,
                "gen_ai.response.finish_reasons": finish_reasons,
                "gen_ai.input.messages": input_messages,
                "gen_ai.output.messages": output_messages,
                "gen_ai.tool.definitions": tool_definitions,
            }),
            "gen_ai chat completion"
        );
    } else {
        info!(
            target: "slab_otel::gen_ai",
            otel_attributes = %serde_json::json!({
                "gen_ai.provider.name": provider_name,
                "gen_ai.operation.name": slab_otel::gen_ai::OPERATION_CHAT,
                "gen_ai.request.model": request_model,
                "gen_ai.response.model": response.model.as_str(),
                "gen_ai.response.id": response.id.as_str(),
                "gen_ai.usage.input_tokens": input_tokens,
                "gen_ai.usage.output_tokens": output_tokens,
                "gen_ai.response.finish_reasons": finish_reasons,
            }),
            "gen_ai chat completion"
        );
    }
}

async fn create_text_completion_with_state(
    state: ModelState,
    command: TextCompletionCommand,
) -> Result<TextCompletionOutput, AppCoreError> {
    if command.common.stream && command.common.n > 1 {
        return Err(AppCoreError::NotImplemented("streaming with n > 1 is not supported".into()));
    }

    let resolved_model = resolve_requested_model(&state, &command.model).await?;
    // Resolve sampling: request > model effort-preset > built-in effort preset.
    // This finally applies the model's `runtime_presets` (flat default + optional
    // per-effort overrides) to the call — they were parsed/stored but ignored
    // before — and pairs thinking-strength with convergent sampling.
    let model_presets =
        crate::domain::services::model::runtime_presets_for(&state, &resolved_model).await;
    let sampling = sampling::resolve_sampling(
        &command.common,
        command.cloud.reasoning_effort,
        model_presets.as_ref(),
    );
    let max_tokens = sampling.max_tokens;
    let temperature = sampling.temperature;
    let route_to_cloud =
        crate::domain::services::llm::should_route_to_cloud(&state, &resolved_model).await?;
    validate_text_route_params(route_to_cloud, &command)?;

    debug!(
        model = %resolved_model,
        prompt_len = command.prompt.len(),
        stream = command.common.stream,
        "text completion request"
    );

    let mut choices = Vec::new();
    let mut usage = None;
    for index in 0..command.common.n {
        let mut generated = if route_to_cloud {
            cloud::create_text_completion(
                &state,
                &resolved_model,
                &command.prompt,
                CloudChatRequestConfig {
                    max_tokens: sampling.explicit_max_tokens,
                    temperature,
                    top_p: sampling.top_p,
                    structured_output: command.cloud.structured_output.clone(),
                    reasoning_effort: None,
                    verbosity: None,
                    tools: Vec::new(),
                    stream: false,
                    include_usage: false,
                },
            )
            .await?
        } else {
            local::create_text_completion(
                &state,
                &resolved_model,
                &command.prompt,
                local::LocalTextRequestConfig {
                    max_tokens,
                    temperature,
                    top_p: sampling.top_p,
                    top_k: sampling.top_k,
                    min_p: sampling.min_p,
                    presence_penalty: sampling.presence_penalty,
                    repetition_penalty: sampling.repetition_penalty,
                    reasoning_effort: command.cloud.reasoning_effort,
                    verbosity: command.cloud.verbosity,
                    thinking_budget: sampling.thinking_budget,
                    gbnf: command.local.gbnf.clone(),
                    structured_output: command.local.structured_output.clone(),
                },
            )
            .await?
        };

        let (trimmed_text, stop_matched) =
            apply_stop_sequences(&generated.text, &command.common.stop);
        if stop_matched {
            generated.text = trimmed_text;
            generated.finish_reason = Some("stop".into());
        }

        merge_usage(&mut usage, generated.usage.clone());
        choices.push(TextResultChoice {
            index,
            text: generated.text,
            finish_reason: generated.finish_reason.or(Some("stop".into())),
        });
    }

    let response = TextCompletionResult {
        id: format!("cmpl-{}", Uuid::new_v4()),
        object: "text_completion".into(),
        created: Utc::now().timestamp(),
        model: resolved_model.clone(),
        system_fingerprint: SYSTEM_FINGERPRINT.into(),
        choices,
        usage,
    };

    if command.common.stream {
        let first_choice =
            response.choices.first().cloned().ok_or_else(|| {
                AppCoreError::Internal("text completion produced no choices".into())
            })?;
        return Ok(into_text_completion_stream(
            response.id,
            response.created,
            resolved_model,
            first_choice.text,
            first_choice.finish_reason.unwrap_or_else(|| "stop".into()),
        ));
    }

    Ok(TextCompletionOutput::Json(response))
}

async fn generate_cloud_chat_text(
    state: &ModelState,
    model: &str,
    messages: &[DomainConversationMessage],
    config: CloudChatRequestConfig,
) -> Result<TextGenerationResponse, AppCoreError> {
    match cloud::create_chat_completion(state, model, messages, config).await? {
        GeneratedChatOutput::Text(text) => Ok(text),
        GeneratedChatOutput::Stream(_) => Err(AppCoreError::Internal(
            "cloud chat completion unexpectedly returned a stream".into(),
        )),
    }
}

async fn generate_local_chat_text(
    state: &ModelState,
    model: &str,
    messages: &[DomainConversationMessage],
    config: local::LocalChatRequestConfig,
) -> Result<TextGenerationResponse, AppCoreError> {
    match local::create_chat_completion(state, model, messages, config).await? {
        GeneratedChatOutput::Text(text) => Ok(text),
        GeneratedChatOutput::Stream(_) => Err(AppCoreError::Internal(
            "local chat completion unexpectedly returned a stream".into(),
        )),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::models::{
        ChatReasoningEffort, ChatVerbosity, StructuredOutput, TextCompletionCommand,
    };

    fn make_command(role: &str, content: &str) -> ChatCompletionCommand {
        ChatCompletionCommand {
            model: "test".into(),
            messages: vec![DomainConversationMessage {
                role: role.into(),
                content: ConversationMessageContent::Text(content.into()),
                name: None,
                tool_call_id: None,
                tool_calls: Vec::new(),
            }],
            tools: Vec::new(),
            agent_trace: None,
            continue_generation: false,
            common: crate::domain::models::CommonChatParams {
                max_tokens: None,
                temperature: None,
                top_p: None,
                top_k: None,
                min_p: None,
                presence_penalty: None,
                repetition_penalty: None,
                n: 1,
                stream: false,
                stop: Vec::new(),
                stream_options: Default::default(),
            },
            local: crate::domain::models::LocalChatParams {
                gbnf: None,
                structured_output: None,
                session_key: None,
                reasoning_guidance_in_context: false,
                allow_local_image_paths: false,
            },
            cloud: crate::domain::models::CloudChatParams {
                reasoning_effort: None,
                verbosity: None,
                structured_output: None,
            },
            id: None,
        }
    }

    fn make_text_command(prompt: &str) -> TextCompletionCommand {
        TextCompletionCommand {
            model: "test".into(),
            prompt: prompt.into(),
            common: crate::domain::models::CommonChatParams {
                max_tokens: None,
                temperature: None,
                top_p: None,
                top_k: None,
                min_p: None,
                presence_penalty: None,
                repetition_penalty: None,
                n: 1,
                stream: false,
                stop: Vec::new(),
                stream_options: Default::default(),
            },
            local: crate::domain::models::LocalChatParams {
                gbnf: None,
                structured_output: None,
                session_key: None,
                reasoning_guidance_in_context: false,
                allow_local_image_paths: false,
            },
            cloud: crate::domain::models::CloudChatParams {
                reasoning_effort: None,
                verbosity: None,
                structured_output: None,
            },
        }
    }

    #[test]
    fn validate_max_tokens_zero() {
        let mut req = make_command("user", "hello");
        req.common.max_tokens = Some(0);
        assert_eq!(req.common.max_tokens, Some(0));
        let max_tokens = req.common.max_tokens.unwrap_or(sampling::DEFAULT_COMPLETION_MAX_TOKENS);
        assert_eq!(max_tokens, 0, "zero should stay invalid");
    }

    #[test]
    fn validate_large_max_tokens_is_preserved() {
        let mut req = make_command("user", "hello");
        req.common.max_tokens = Some(81_920);
        let max_tokens = req.common.max_tokens.unwrap_or(sampling::DEFAULT_COMPLETION_MAX_TOKENS);
        assert_eq!(max_tokens, 81_920);
    }

    #[test]
    fn validate_temperature_out_of_range() {
        let temperature = 3.0_f32;
        assert!(!(0.0..=2.0).contains(&temperature), "should be out of range");
    }

    #[test]
    fn no_user_message_returns_error() {
        let req = make_command("system", "you are a bot");
        let found = req.messages.iter().rev().find(|message| message.role == "user");
        assert!(found.is_none());
    }

    #[test]
    fn validate_chat_route_params_allows_local_reasoning_controls() {
        let mut req = make_command("user", "hello");
        req.cloud.reasoning_effort = Some(ChatReasoningEffort::High);
        req.cloud.verbosity = Some(ChatVerbosity::Low);

        assert!(validate_chat_route_params(false, &req).is_ok());
    }

    #[test]
    fn validate_text_route_params_allows_local_reasoning_controls() {
        let mut req = make_text_command("hello");
        req.cloud.reasoning_effort = Some(ChatReasoningEffort::Minimal);
        req.cloud.verbosity = Some(ChatVerbosity::High);

        assert!(validate_text_route_params(false, &req).is_ok());
    }

    #[test]
    fn apply_stop_sequences_truncates_at_first_match() {
        let (trimmed, matched) = apply_stop_sequences("hello STOP world", &["STOP".into()]);

        assert!(matched);
        assert_eq!(trimmed, "hello ");
    }

    #[test]
    fn cloud_structured_output_rejects_strict_false() {
        let result = validate_cloud_structured_output(Some(&StructuredOutput::JsonSchema(
            crate::domain::models::StructuredOutputJsonSchema {
                name: "example".into(),
                description: None,
                strict: Some(false),
                schema: serde_json::json!({ "type": "object" }),
            },
        )));

        assert!(matches!(result, Err(AppCoreError::BadRequestData { .. })));
    }

    #[test]
    fn local_route_allows_reasoning_controls() {
        let mut command = make_command("user", "hello");
        command.cloud.reasoning_effort = Some(crate::domain::models::ChatReasoningEffort::Low);
        command.cloud.verbosity = Some(crate::domain::models::ChatVerbosity::Medium);

        let result = validate_chat_route_params(false, &command);

        assert!(result.is_ok());
    }

    #[test]
    fn cloud_route_rejects_raw_gbnf() {
        let mut command = make_command("user", "hello");
        command.local.gbnf = Some("root ::= \"ok\"".into());

        let result = validate_chat_route_params(true, &command);

        assert!(matches!(result, Err(AppCoreError::BadRequestData { .. })));
    }

    /// A local catalog model on an available backend, for tests that script
    /// the runtime's stream. Returns the model id.
    async fn streaming_model(app: &crate::test_support::TestAppCore, file_name: &str) -> String {
        app.runtime.allow_backend(slab_types::RuntimeBackendId::GgmlLlama);
        let model_path = app.write_model_file(file_name);
        app.model
            .create_model(crate::test_support::ready_local_llama_command(file_name, &model_path))
            .await
            .expect("create model")
            .id
    }

    /// Every frame of a streaming chat completion for `model_id`.
    async fn stream_frames(app: &crate::test_support::TestAppCore, model_id: &str) -> Vec<String> {
        use futures::StreamExt;

        let mut command = make_command("user", "hello");
        command.model = model_id.to_owned();
        command.common.stream = true;
        let ChatCompletionOutput::Stream(mut stream) = ChatService::new(app.model_state.clone())
            .create_chat_completion(command)
            .await
            .expect("the stream starts")
        else {
            panic!("expected a stream");
        };
        let mut frames = Vec::new();
        while let Some(frame) = stream.next().await {
            frames.push(frame);
        }
        frames
    }

    /// The string at `pointer` in a stream frame that is a JSON object.
    fn frame_str(frame: &str, pointer: &str) -> Option<String> {
        let value = frame.parse::<serde_json::Value>().ok()?;
        value.pointer(pointer)?.as_str().map(str::to_owned)
    }

    /// RUN-05: the runtime cuts a generation off when the model under it is
    /// replaced, and its stream then just ends. No finish reason may be
    /// invented for the text that arrived — the stream ends with an error, so
    /// the truncated reply is not taken for a complete one.
    #[tokio::test]
    async fn local_stream_without_a_terminal_event_ends_with_an_error() {
        use crate::domain::ports::RuntimeTextGenerationChunk;

        let app = crate::test_support::TestAppCore::new().await;
        let model_id = streaming_model(&app, "cut-off-stream.gguf").await;
        app.runtime.set_scripted_stream(vec![
            RuntimeTextGenerationChunk { delta: "hel".to_owned(), ..Default::default() },
            RuntimeTextGenerationChunk { delta: "lo".to_owned(), ..Default::default() },
        ]);

        let frames = stream_frames(&app, &model_id).await;

        let text: String = frames
            .iter()
            .filter_map(|frame| frame_str(frame, "/choices/0/delta/content"))
            .collect();
        assert_eq!(text, "hello", "the text forwarded before the cut-off still arrives");
        let error = frames
            .iter()
            .find_map(|frame| frame_str(frame, "/error/message"))
            .expect("the stream ends with an error");
        assert!(error.contains("without a terminal event"), "{error}");
        assert!(
            frames.iter().all(|frame| frame_str(frame, "/choices/0/finish_reason").is_none()),
            "no finish reason is invented: {frames:?}"
        );
    }

    /// A stream the runtime finished properly — a terminal event, with or
    /// without a finish reason of its own — ends with a finish chunk and no
    /// error.
    #[tokio::test]
    async fn local_stream_with_a_terminal_event_finishes_normally() {
        use crate::domain::ports::RuntimeTextGenerationChunk;

        for (reason, expected) in [(Some("length"), "length"), (None, "stop")] {
            let app = crate::test_support::TestAppCore::new().await;
            let model_id = streaming_model(&app, "finished-stream.gguf").await;
            app.runtime.set_scripted_stream(vec![
                RuntimeTextGenerationChunk { delta: "hi".to_owned(), ..Default::default() },
                RuntimeTextGenerationChunk {
                    done: true,
                    finish_reason: reason.map(str::to_owned),
                    ..Default::default()
                },
            ]);

            let frames = stream_frames(&app, &model_id).await;

            assert!(
                frames.iter().all(|frame| frame_str(frame, "/error/message").is_none()),
                "no error for reason {reason:?}: {frames:?}"
            );
            let finish =
                frames.iter().find_map(|frame| frame_str(frame, "/choices/0/finish_reason"));
            assert_eq!(finish.as_deref(), Some(expected), "reason {reason:?}");
        }
    }

    fn load_command(model_id: &str) -> crate::domain::models::ModelLoadCommand {
        crate::domain::models::ModelLoadCommand {
            model_id: Some(model_id.to_owned()),
            backend_id: None,
            model_path: None,
            num_workers: None,
        }
    }

    /// The model files the runtime was asked to load, in order.
    fn loaded_paths(app: &crate::test_support::TestAppCore) -> Vec<std::path::PathBuf> {
        use slab_types::RuntimeBackendLoadSpec;

        app.runtime
            .loads()
            .into_iter()
            .map(|spec| match spec {
                RuntimeBackendLoadSpec::GgmlLlama(config) => config.model_path,
                other => panic!("unexpected load spec: {other:?}"),
            })
            .collect()
    }

    /// A streaming completion that names `model_id`.
    async fn streaming_command(model_id: &str) -> ChatCompletionCommand {
        let mut command = make_command("user", "hello");
        command.model = model_id.to_owned();
        command.common.stream = true;
        command
    }

    /// The runtime generates with whatever model the backend holds, so a
    /// request has to make the backend hold the model it names: one that was
    /// never loaded, or one other than the model that is.
    #[tokio::test]
    async fn local_chat_loads_the_model_it_names_before_generating() {
        let app = crate::test_support::TestAppCore::new().await;
        let never_loaded = streaming_model(&app, "never-loaded.gguf").await;
        let other = streaming_model(&app, "other-than-loaded.gguf").await;

        stream_frames(&app, &never_loaded).await;
        let paths = loaded_paths(&app);
        assert!(
            paths.iter().any(|path| path.ends_with("never-loaded.gguf")),
            "a model that was never loaded is loaded by the request that names it: {paths:?}"
        );

        stream_frames(&app, &other).await;
        let paths = loaded_paths(&app);
        assert!(
            paths.last().is_some_and(|path| path.ends_with("other-than-loaded.gguf")),
            "a request for another model loads that one over the resident model: {paths:?}"
        );
    }

    /// The weights have to be local: an inference request does not start a
    /// download.
    #[tokio::test]
    async fn local_chat_refuses_a_model_that_is_not_downloaded() {
        let app = crate::test_support::TestAppCore::new().await;
        app.runtime.allow_backend(slab_types::RuntimeBackendId::GgmlLlama);
        let model = app
            .model
            .create_model(crate::test_support::local_llama_command("not-downloaded"))
            .await
            .expect("create model");

        let error = ChatService::new(app.model_state.clone())
            .create_chat_completion(streaming_command(&model.id).await)
            .await
            .err()
            .expect("a model without weights cannot answer");

        assert!(
            matches!(&error, AppCoreError::BadRequest(message) if message.contains("download")),
            "the error says what is missing: {error}"
        );
        assert!(app.runtime.loads().is_empty(), "nothing is loaded for it");
    }

    /// The load is the explicit one, so a request for another model does not
    /// switch the backend over the requests generating on it.
    #[tokio::test]
    async fn local_chat_does_not_switch_models_over_a_running_request() {
        use slab_types::RuntimeBackendId;

        let app = crate::test_support::TestAppCore::new().await;
        let resident = streaming_model(&app, "busy-backend-x.gguf").await;
        let requested = streaming_model(&app, "busy-backend-y.gguf").await;
        app.model.load_model(load_command(&resident)).await.expect("load x");
        let _generating = app.auto_unload.acquire(RuntimeBackendId::GgmlLlama).await;

        let error = ChatService::new(app.model_state.clone())
            .create_chat_completion(streaming_command(&requested).await)
            .await
            .err()
            .expect("the backend is generating");

        assert!(
            matches!(&error, AppCoreError::Conflict(message) if message.contains("active inference")),
            "unexpected error: {error}"
        );
        assert_eq!(loaded_paths(&app).len(), 1, "y was not loaded over the running request");
    }
}
