//! LLM output normalization helpers for host [`LlmPort`](crate::port::LlmPort)
//! adapters.

use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::error::AgentError;
use crate::port::ParsedToolCall;

const COMMON_TOOL_CALL_OPEN: &str = "<tool_call>";
const COMMON_TOOL_CALL_CLOSE: &str = "</tool_call>";

/// Assembles provider stream chunks into visible text, reasoning text, and
/// structured tool calls.
#[derive(Default)]
pub struct AgentStreamAssembler {
    content: String,
    reasoning: String,
    finish_reason: Option<String>,
    usage: Option<crate::port::LlmUsage>,
    visibility: StreamVisibilityGate,
    /// Native `delta.tool_calls` fragments accumulated by stream index. Local
    /// models express tool calls as text markers; cloud providers stream them
    /// as structured deltas instead.
    tool_calls: Vec<NativeToolCallAccumulator>,
}

/// One native tool call being accumulated from stream deltas.
#[derive(Default, Clone)]
struct NativeToolCallAccumulator {
    id: Option<String>,
    name: Option<String>,
    arguments: String,
}

/// A visible delta emitted while assembling a provider stream.
pub enum AgentStreamDelta {
    Text(String),
    Reasoning(String),
}

/// Final normalized output from an assembled provider stream.
pub struct AgentStreamCompletion {
    pub content: String,
    pub content_already_streamed: bool,
    pub reasoning: String,
    pub unstreamed_text_delta: Option<String>,
    pub tool_calls: Vec<ParsedToolCall>,
    pub finish_reason: Option<String>,
    pub usage: Option<crate::port::LlmUsage>,
}

impl AgentStreamAssembler {
    /// Ingests one provider stream data payload.
    pub fn ingest_data(&mut self, data: &str) -> Result<Vec<AgentStreamDelta>, AgentError> {
        let Some(parsed) = parse_chat_stream_chunk(data)? else {
            return Ok(Vec::new());
        };

        let mut deltas = Vec::new();
        if let Some(reasoning_delta) = parsed.reasoning_delta {
            self.reasoning.push_str(&reasoning_delta);
            deltas.push(AgentStreamDelta::Reasoning(reasoning_delta));
        }
        if let Some(content_delta) = parsed.content_delta {
            self.content.push_str(&content_delta);
            if let Some(visible_delta) = self.visibility.visible_delta(&self.content) {
                deltas.push(AgentStreamDelta::Text(visible_delta));
            }
        }
        if parsed.finish_reason.is_some() {
            self.finish_reason = parsed.finish_reason;
        }
        if parsed.usage.is_some() {
            self.usage = parsed.usage;
        }
        for delta in parsed.tool_call_deltas {
            let index = delta.index as usize;
            if self.tool_calls.len() <= index {
                self.tool_calls.resize(index + 1, NativeToolCallAccumulator::default());
            }
            let accumulator = &mut self.tool_calls[index];
            if let Some(id) = delta.id.filter(|value| !value.is_empty()) {
                accumulator.id = Some(id);
            }
            if let Some(name) = delta.name.filter(|value| !value.is_empty()) {
                accumulator.name = Some(name);
            }
            if let Some(arguments) = delta.arguments {
                accumulator.arguments.push_str(&arguments);
            }
        }

        Ok(deltas)
    }

    /// Finishes the stream and returns normalized content and tool calls.
    pub fn finish(mut self) -> AgentStreamCompletion {
        let native_tool_calls = self.finalize_native_tool_calls();
        let parsed = if native_tool_calls.is_empty() {
            parse_rendered_tool_call_output(&self.content)
        } else {
            // Native structured calls win over any text-embedded fallback; any
            // streamed preamble text is kept alongside them, matching the
            // non-streaming path.
            RenderedToolCallOutput {
                content: (!self.content.trim().is_empty()).then(|| self.content.clone()),
                tool_calls: native_tool_calls,
            }
        };
        let should_hide_unparsed_buffer = parsed.tool_calls.is_empty()
            && unparsed_stream_buffer_should_remain_hidden(&self.content);
        let unstreamed_text_delta = if parsed.tool_calls.is_empty() && !should_hide_unparsed_buffer
        {
            self.visibility.flush(&self.content)
        } else {
            None
        };
        let content_already_streamed =
            self.visibility.has_emitted() || unstreamed_text_delta.is_some();

        AgentStreamCompletion {
            content: if should_hide_unparsed_buffer {
                self.visibility.emitted_prefix(&self.content)
            } else if parsed.tool_calls.is_empty() {
                self.content
            } else {
                parsed.content.unwrap_or_default()
            },
            content_already_streamed,
            reasoning: self.reasoning,
            unstreamed_text_delta,
            finish_reason: self
                .finish_reason
                .or_else(|| (!parsed.tool_calls.is_empty()).then_some("tool_calls".to_owned())),
            usage: self.usage,
            tool_calls: parsed.tool_calls,
        }
    }

    /// Fold the accumulated native tool-call deltas into final calls. Entries
    /// without a tool name are dropped (nameless fragments cannot be executed).
    fn finalize_native_tool_calls(&self) -> Vec<ParsedToolCall> {
        self.tool_calls
            .iter()
            .enumerate()
            .filter(|(_, accumulator)| {
                accumulator.name.as_deref().is_some_and(|name| !name.is_empty())
            })
            .map(|(index, accumulator)| ParsedToolCall {
                id: accumulator.id.clone().unwrap_or_else(|| format!("call_{index}")),
                name: accumulator.name.clone().unwrap_or_default(),
                arguments: accumulator.arguments.clone(),
            })
            .collect()
    }
}

/// Tool calls parsed from a complete rendered model output.
#[derive(Default)]
pub struct RenderedToolCallOutput {
    pub content: Option<String>,
    pub tool_calls: Vec<ParsedToolCall>,
}

/// Parses strict structured tool-call outputs from a complete model response.
pub fn parse_rendered_tool_call_output(content: &str) -> RenderedToolCallOutput {
    if let Some(value) = parse_tool_json(content) {
        let tool_calls = parse_responses_tool_calls(&value);
        if !tool_calls.is_empty() {
            return RenderedToolCallOutput { content: None, tool_calls };
        }
    }

    parse_qwen_tool_call_output(content)
}

#[derive(Default)]
struct ParsedChatStreamChunk {
    content_delta: Option<String>,
    reasoning_delta: Option<String>,
    finish_reason: Option<String>,
    usage: Option<crate::port::LlmUsage>,
    tool_call_deltas: Vec<StreamToolCallDelta>,
}

/// One native `delta.tool_calls[]` entry from a chat stream chunk.
struct StreamToolCallDelta {
    index: u64,
    id: Option<String>,
    name: Option<String>,
    arguments: Option<String>,
}

fn parse_chat_stream_chunk(data: &str) -> Result<Option<ParsedChatStreamChunk>, AgentError> {
    let trimmed = data.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        return Ok(None);
    }

    let Ok(payload) = serde_json::from_str::<Value>(trimmed) else {
        return Ok(None);
    };

    if let Some(message) = stream_error_message(&payload) {
        return Err(AgentError::Llm(message));
    }

    Ok(Some(ParsedChatStreamChunk {
        content_delta: collect_text_delta(&payload, "content"),
        reasoning_delta: collect_text_delta(&payload, "reasoning_content"),
        finish_reason: stream_finish_reason(&payload),
        usage: stream_usage(&payload),
        tool_call_deltas: collect_tool_call_deltas(&payload),
    }))
}

fn stream_error_message(payload: &Value) -> Option<String> {
    let error = payload.get("error")?;
    error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .map(str::to_owned)
        .or_else(|| Some("LLM stream returned an error".to_owned()))
}

fn collect_text_delta(payload: &Value, field: &str) -> Option<String> {
    let text = payload
        .get("choices")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|choice| {
            choice.get("delta").and_then(|delta| delta.get(field)).and_then(Value::as_str)
        })
        .filter(|value| !value.is_empty())
        .collect::<String>();
    if text.is_empty() { None } else { Some(text) }
}

/// Collect the native `delta.tool_calls[]` entries of a stream chunk. Fields
/// arrive incrementally (id/name on the first fragment, argument fragments
/// appended across chunks) and are reassembled by the caller.
fn collect_tool_call_deltas(payload: &Value) -> Vec<StreamToolCallDelta> {
    payload
        .get("choices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|choice| choice.get("delta")?.get("tool_calls")?.as_array())
        .flatten()
        .filter_map(|tool_call| {
            let function = tool_call.get("function");
            Some(StreamToolCallDelta {
                index: tool_call.get("index").and_then(Value::as_u64)?,
                id: tool_call
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned),
                name: function
                    .and_then(|value| value.get("name"))
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned),
                arguments: function
                    .and_then(|value| value.get("arguments"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            })
        })
        .collect()
}

fn stream_finish_reason(payload: &Value) -> Option<String> {
    payload
        .get("choices")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|choice| choice.get("finish_reason").and_then(Value::as_str))
        .find(|value| !value.is_empty())
        .map(str::to_owned)
}

fn stream_usage(payload: &Value) -> Option<crate::port::LlmUsage> {
    let usage = payload.get("usage")?;
    Some(crate::port::LlmUsage {
        prompt_tokens: usage.get("prompt_tokens").and_then(Value::as_u64).unwrap_or_default()
            as u32,
        completion_tokens: usage
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_default() as u32,
        total_tokens: usage.get("total_tokens").and_then(Value::as_u64).unwrap_or_default() as u32,
        // kv-cache / provider prompt-cache hits ride the OpenAI-style details
        // block; 0 means "none reported" and stays `None` so the wire omits it.
        cached_tokens: usage
            .get("prompt_tokens_details")
            .and_then(|details| details.get("cached_tokens"))
            .and_then(Value::as_u64)
            .filter(|value| *value > 0)
            .and_then(|value| u32::try_from(value).ok()),
        estimated: usage.get("estimated").and_then(Value::as_bool).unwrap_or_default(),
    })
}

#[derive(Default)]
struct StreamVisibilityGate {
    emitted_len: usize,
}

impl StreamVisibilityGate {
    fn has_emitted(&self) -> bool {
        self.emitted_len > 0
    }

    fn emitted_prefix(&self, content: &str) -> String {
        // Defense in depth: the gate never emits think blocks, but the
        // hide-unparsed path reconstructs content from the emitted prefix —
        // strip anyway so a gate regression cannot leak thinking there.
        crate::turn::strip_think_blocks(&content[..self.emitted_len]).trim_end().to_owned()
    }

    /// Emit the newly visible text, never crossing a `<tool_call>` marker or
    /// an unterminated `<think …>` block, and silently skipping COMPLETE
    /// think blocks (the LLM-grade stream embeds reasoning; the visible
    /// stream must not — a provider that routes thinking through the content
    /// channel would otherwise leak it into the live message bubble).
    fn visible_delta(&mut self, content: &str) -> Option<String> {
        if self.emitted_len == 0 && stream_prefix_needs_buffering(content) {
            return None;
        }

        let mut delta = String::new();
        while self.emit_upto_limiter(content, &mut delta) || self.skip_complete_think_block(content)
        {
            // Emit text up to the next limiter; if the limiter is a complete
            // think block, skip it and keep scanning.
        }
        (!delta.is_empty()).then_some(delta)
    }

    fn flush(&mut self, content: &str) -> Option<String> {
        if self.emitted_len >= content.len() {
            return None;
        }

        // Finish-time tail: complete blocks are stripped and a truncated
        // unterminated block is dropped from its open tag onward.
        let delta = crate::turn::strip_think_blocks(&content[self.emitted_len..]);
        self.emitted_len = content.len();
        (!delta.is_empty()).then_some(delta)
    }

    /// Emit text from `emitted_len` up to the earliest limiter in the
    /// remainder (a `<tool_call>` marker, an unterminated think open tag, or
    /// a trailing partial marker a later chunk may complete). Returns whether
    /// anything was emitted.
    fn emit_upto_limiter(&mut self, content: &str, delta: &mut String) -> bool {
        let rest = &content[self.emitted_len..];
        let mut end = rest.len();
        if let Some(index) = rest.find(COMMON_TOOL_CALL_OPEN) {
            end = end.min(index);
        }
        if let Some(open) = crate::turn::find_think_open(rest) {
            end = end.min(open);
        }
        // A chunk boundary may split a marker (`<thi` / `<tool_c`): hold the
        // partial tail so a completed marker is never half-emitted. The think
        // variant includes the FULL `<think` marker: a bare `<think` with no
        // `>`/whitespace yet is matched by neither `find_think_open` nor the
        // exclusive partial scan, but the next chunk must be able to complete
        // it into a tag.
        let held_tail = slab_utils::thinking_markers::trailing_partial_marker_len(
            content,
            COMMON_TOOL_CALL_OPEN,
        )
        .max(trailing_partial_think_marker_len(content));
        end = end.min(rest.len().saturating_sub(held_tail));

        if end == 0 {
            return false;
        }
        delta.push_str(&rest[..end]);
        self.emitted_len += end;
        true
    }

    /// If the remainder starts with a COMPLETE `<think …>…</think>` block,
    /// advance past its close tag. Returns whether a block was skipped.
    fn skip_complete_think_block(&mut self, content: &str) -> bool {
        let rest = &content[self.emitted_len..];
        let Some(0) = crate::turn::find_think_open(rest) else {
            return false;
        };
        let after_open = &rest[crate::turn::THINK_OPEN_MARKER.len()..];
        let Some(tag_end) = after_open.find('>') else {
            return false;
        };
        let body = &after_open[tag_end + 1..];
        let Some(close) = body.find(crate::turn::THINK_CLOSE_TAG) else {
            return false;
        };
        self.emitted_len += crate::turn::THINK_OPEN_MARKER.len()
            + tag_end
            + 1
            + close
            + crate::turn::THINK_CLOSE_TAG.len();
        true
    }
}

fn stream_prefix_needs_buffering(buffer: &str) -> bool {
    let trimmed = buffer.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('{') || trimmed.starts_with('[') {
        return true;
    }

    let Some(rest) = trimmed.strip_prefix("```") else {
        return false;
    };
    let Some(newline) = rest.find('\n') else {
        return true;
    };
    let language = rest[..newline].trim();
    language.is_empty() || language.eq_ignore_ascii_case("json")
}

/// [`slab_utils::thinking_markers::trailing_partial_marker_len`] for the think
/// OPEN marker, inclusive of the full `<think` run: unlike `<tool_call>`, the
/// tag is not complete at the marker itself (it still needs `>` or
/// whitespace), so the whole marker is a holdable partial.
fn trailing_partial_think_marker_len(raw: &str) -> usize {
    let marker = crate::turn::THINK_OPEN_MARKER;
    let max = raw.len().min(marker.len());
    (1..=max).rev().find(|len| raw.ends_with(&marker[..*len])).unwrap_or(0)
}

fn parse_tool_json(content: &str) -> Option<Value> {
    let trimmed = strip_json_fence(content.trim())?;
    serde_json::from_str::<Value>(trimmed).ok()
}

fn unparsed_stream_buffer_should_remain_hidden(content: &str) -> bool {
    let trimmed = content.trim_start();
    if slab_utils::thinking_markers::trailing_partial_marker_len(content, COMMON_TOOL_CALL_OPEN) > 0
    {
        return true;
    }
    if trimmed.contains(COMMON_TOOL_CALL_OPEN) {
        return true;
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return parse_tool_json(trimmed).is_none();
    }

    let Some(rest) = trimmed.strip_prefix("```") else {
        return false;
    };
    let Some(newline) = rest.find('\n') else {
        return true;
    };
    let language = rest[..newline].trim();
    (language.is_empty() || language.eq_ignore_ascii_case("json"))
        && parse_tool_json(trimmed).is_none()
}

fn strip_json_fence(content: &str) -> Option<&str> {
    let Some(rest) = content.strip_prefix("```") else {
        return Some(content);
    };
    let newline = rest.find('\n')?;
    let language = rest[..newline].trim();
    if !language.is_empty() && !language.eq_ignore_ascii_case("json") {
        return Some(content);
    }

    let body = rest[newline + 1..].trim();
    body.strip_suffix("```").map(str::trim)
}

fn parse_responses_tool_calls(value: &Value) -> Vec<ParsedToolCall> {
    if let Some(items) = value.get("output").and_then(Value::as_array) {
        return items.iter().filter_map(parse_responses_function_call).collect();
    }

    parse_responses_function_call(value).into_iter().collect()
}

#[derive(Deserialize)]
struct ResponsesFunctionToolCall {
    #[serde(rename = "type")]
    _call_type: ResponsesFunctionToolCallType,
    /// Required, but only as part of the shape: a parsed call never takes the
    /// id the model wrote, see [`parsed_call_id`].
    #[serde(rename = "call_id")]
    _call_id: String,
    name: String,
    arguments: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ResponsesFunctionToolCallType {
    FunctionCall,
}

fn parse_responses_function_call(value: &Value) -> Option<ParsedToolCall> {
    let call: ResponsesFunctionToolCall = serde_json::from_value(value.clone()).ok()?;
    let name = call.name.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    Some(ParsedToolCall {
        id: parsed_call_id(),
        name,
        arguments: normalize_arguments(call.arguments),
    })
}

fn parse_qwen_tool_call_output(content: &str) -> RenderedToolCallOutput {
    let stripped = strip_reasoning_prefix(content.trim());
    let Some(tool_call_start) = stripped.find(COMMON_TOOL_CALL_OPEN) else {
        return RenderedToolCallOutput::default();
    };
    let visible_prefix = stripped[..tool_call_start].trim_end();
    let mut rest = stripped[tool_call_start..].trim_start();
    let mut calls = Vec::new();

    while let Some(after_open) = rest.strip_prefix(COMMON_TOOL_CALL_OPEN) {
        let Some(close_start) = after_open.find(COMMON_TOOL_CALL_CLOSE) else {
            return RenderedToolCallOutput::default();
        };
        let block = &after_open[..close_start];
        let Some(call) = parse_qwen_tool_call_block(block.trim()) else {
            return RenderedToolCallOutput::default();
        };
        calls.push(call);
        rest = after_open[close_start + COMMON_TOOL_CALL_CLOSE.len()..].trim_start();
    }

    if calls.is_empty() || !rest.trim().is_empty() {
        return RenderedToolCallOutput::default();
    }

    RenderedToolCallOutput {
        content: (!visible_prefix.is_empty()).then(|| visible_prefix.to_owned()),
        tool_calls: calls,
    }
}

fn strip_reasoning_prefix(content: &str) -> &str {
    let Some(close_start) = content.find(crate::turn::THINK_CLOSE_TAG) else {
        return content.trim();
    };
    let after_reasoning = content[close_start + crate::turn::THINK_CLOSE_TAG.len()..].trim_start();
    if after_reasoning.contains(COMMON_TOOL_CALL_OPEN) || after_reasoning.starts_with('{') {
        after_reasoning
    } else {
        content.trim()
    }
}

fn parse_qwen_tool_call_block(block: &str) -> Option<ParsedToolCall> {
    if let Some(call) = parse_qwen_json_tool_call_block(block) {
        return Some(call);
    }

    let function_start = block.strip_prefix("<function=")?;
    let name_end = function_start.find('>')?;
    let name = function_start[..name_end].trim();
    if name.is_empty() {
        return None;
    }
    let function_body = function_start[name_end + 1..].trim();
    let function_body = function_body.strip_suffix("</function>")?.trim();
    let arguments = parse_qwen_parameters(function_body)?;

    Some(ParsedToolCall {
        id: parsed_call_id(),
        name: name.to_owned(),
        arguments: serde_json::to_string(&arguments).unwrap_or_else(|_| "{}".to_owned()),
    })
}

fn parse_qwen_json_tool_call_block(block: &str) -> Option<ParsedToolCall> {
    let value = serde_json::from_str::<Value>(block).ok()?;
    let object = value.as_object()?;
    let name = object.get("name").and_then(Value::as_str)?.trim();
    if name.is_empty() {
        return None;
    }
    let arguments = object.get("arguments").cloned().unwrap_or_else(|| Value::Object(Map::new()));
    let arguments = match arguments {
        Value::String(text) => normalize_arguments(text),
        other => serde_json::to_string(&other).ok()?,
    };
    Some(ParsedToolCall { id: parsed_call_id(), name: name.to_owned(), arguments })
}

/// The id of a tool call parsed from model text: always a fresh UUID. Models
/// repeat the ids they write (`call_1` in every turn is common), and the id is
/// what a pending approval and the unanswered-call repair are keyed by, so a
/// repeat would read as "already handled". The native tool calls of cloud
/// providers are different: they keep the provider's id, which the provider
/// expects back.
fn parsed_call_id() -> String {
    Uuid::new_v4().to_string()
}

fn parse_qwen_parameters(mut input: &str) -> Option<Value> {
    let mut arguments = Map::new();
    input = input.trim();
    while !input.is_empty() {
        let parameter_start = input.strip_prefix("<parameter=")?;
        let name_end = parameter_start.find('>')?;
        let name = parameter_start[..name_end].trim();
        if name.is_empty() {
            return None;
        }
        let value_start = &parameter_start[name_end + 1..];
        let value_end = value_start.find("</parameter>")?;
        let raw_value = value_start[..value_end].trim();
        let value = serde_json::from_str::<Value>(raw_value)
            .unwrap_or_else(|_| Value::String(raw_value.to_owned()));
        arguments.insert(name.to_owned(), value);
        input = value_start[value_end + "</parameter>".len()..].trim();
    }
    Some(Value::Object(arguments))
}

fn normalize_arguments(arguments: String) -> String {
    serde_json::from_str::<Value>(&arguments)
        .ok()
        .and_then(|value| serde_json::to_string(&value).ok())
        .unwrap_or_else(|| if arguments.trim().is_empty() { "{}".to_owned() } else { arguments })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_responses_function_call_output() {
        let parsed = parse_rendered_tool_call_output(
            r#"{"output":[{"type":"function_call","call_id":"call-1","name":"echo","arguments":"{\"message\":\"hello\"}"}]}"#,
        );

        assert_eq!(parsed.tool_calls.len(), 1);
        assert!(
            Uuid::parse_str(&parsed.tool_calls[0].id).is_ok(),
            "a parsed call has an id of its own"
        );
        assert_eq!(parsed.tool_calls[0].name, "echo");
        assert_eq!(parsed.tool_calls[0].arguments, r#"{"message":"hello"}"#);
        assert!(parsed.content.is_none());
    }

    // RUN-01: a model that repeats its call ids across turns must not be able
    // to make two internal tool calls share one id, so a parsed call never
    // adopts the id the model wrote.
    #[test]
    fn a_call_id_written_by_the_model_is_never_adopted() {
        for output in [
            r#"{"output":[{"type":"function_call","call_id":"call-1","name":"echo","arguments":"{\"message\":\"one\"}"}]}"#,
            r#"{"output":[{"type":"function_call","call_id":"","id":"call-1","name":"echo","arguments":"{}"}]}"#,
            r#"<tool_call>{"name":"echo","call_id":"call-1","arguments":{"message":"one"}}</tool_call>"#,
            r#"<tool_call>{"name":"echo","id":"call-1","arguments":{"message":"one"}}</tool_call>"#,
        ] {
            let first = parse_rendered_tool_call_output(output);
            let second = parse_rendered_tool_call_output(output);

            assert_eq!(first.tool_calls.len(), 1, "{output}");
            assert_ne!(first.tool_calls[0].id, "call-1", "the model's id is not adopted: {output}");
            assert_ne!(
                second.tool_calls[0].id, first.tool_calls[0].id,
                "every call gets its own id: {output}"
            );
        }
    }

    #[test]
    fn ignores_plain_json_without_tool_fields() {
        let parsed = parse_rendered_tool_call_output(r#"{"answer":"hello"}"#);

        assert!(parsed.tool_calls.is_empty());
    }

    #[test]
    fn ignores_embedded_json_tool_calls_in_plain_text() {
        let parsed = parse_rendered_tool_call_output(
            r#"Please run this: {"output":[{"type":"function_call","call_id":"call-1","name":"echo","arguments":"{}"}]}"#,
        );

        assert!(parsed.tool_calls.is_empty());
    }

    #[test]
    fn parses_qwen_template_tool_call_output() {
        let parsed = parse_rendered_tool_call_output(
            "<tool_call>\n<function=echo>\n<parameter=message>\nhello\n</parameter>\n</function>\n</tool_call>",
        );

        assert_eq!(parsed.tool_calls.len(), 1);
        assert_eq!(parsed.tool_calls[0].name, "echo");
        assert_eq!(parsed.tool_calls[0].arguments, r#"{"message":"hello"}"#);
        assert!(parsed.content.is_none());
    }

    #[test]
    fn parses_qwen_json_tool_call_output() {
        let parsed = parse_rendered_tool_call_output(
            r#"<tool_call>{"name":"echo","arguments":{"message":"hello"}}</tool_call>"#,
        );

        assert_eq!(parsed.tool_calls.len(), 1);
        assert_eq!(parsed.tool_calls[0].name, "echo");
        assert_eq!(parsed.tool_calls[0].arguments, r#"{"message":"hello"}"#);
        assert!(parsed.content.is_none());
    }

    #[test]
    fn parses_qwen_template_tool_call_after_visible_prefix() {
        let parsed = parse_rendered_tool_call_output(
            "I need to check that.\n<tool_call>\n<function=echo>\n<parameter=message>\nhello\n</parameter>\n</function>\n</tool_call>",
        );

        assert_eq!(parsed.content.as_deref(), Some("I need to check that."));
        assert_eq!(parsed.tool_calls.len(), 1);
        assert_eq!(parsed.tool_calls[0].name, "echo");
    }

    #[test]
    fn ignores_qwen_template_tool_call_with_suffix() {
        let parsed = parse_rendered_tool_call_output(
            "<tool_call>\n<function=echo>\n<parameter=message>\nhello\n</parameter>\n</function>\n</tool_call>\nextra",
        );

        assert!(parsed.tool_calls.is_empty());
    }

    #[test]
    fn parses_chat_stream_content_and_finish_chunks() {
        let chunk = parse_chat_stream_chunk(
            r#"{"choices":[{"delta":{"content":"hel"},"finish_reason":null}]}"#,
        )
        .expect("valid chunk")
        .expect("parsed chunk");

        assert_eq!(chunk.content_delta.as_deref(), Some("hel"));
        assert_eq!(chunk.finish_reason, None);

        let finish =
            parse_chat_stream_chunk(r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#)
                .expect("valid chunk")
                .expect("parsed chunk");

        assert_eq!(finish.finish_reason.as_deref(), Some("stop"));
    }

    #[test]
    fn stream_assembler_forwards_reasoning_and_text() {
        let mut assembler = AgentStreamAssembler::default();

        let first = assembler
            .ingest_data(r#"{"choices":[{"delta":{"reasoning_content":"plan "}}]}"#)
            .expect("reasoning chunk");
        let second = assembler
            .ingest_data(
                r#"{"choices":[{"delta":{"reasoning_content":"done","content":"answer"}}]}"#,
            )
            .expect("mixed chunk");
        let completion = assembler.finish();

        assert!(matches!(&first[0], AgentStreamDelta::Reasoning(delta) if delta == "plan "));
        assert!(matches!(&second[0], AgentStreamDelta::Reasoning(delta) if delta == "done"));
        assert!(matches!(&second[1], AgentStreamDelta::Text(delta) if delta == "answer"));
        assert_eq!(completion.reasoning, "plan done");
        assert_eq!(completion.content, "answer");
    }

    /// The terminal usage chunk carries the kv-cache / provider prompt-cache
    /// hit count in the OpenAI-style details block — the assembled completion
    /// must surface it so `TurnUsage.cached_tokens` is not always `None`.
    #[test]
    fn stream_usage_carries_cached_tokens() {
        let mut assembler = AgentStreamAssembler::default();
        assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"hi"},"finish_reason":null}]}"#)
            .expect("content chunk");
        assembler
            .ingest_data(
                r#"{"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":1024,"completion_tokens":8,"total_tokens":1032,"prompt_tokens_details":{"cached_tokens":512},"estimated":false}}"#,
            )
            .expect("usage chunk");
        let completion = assembler.finish();

        let usage = completion.usage.expect("usage assembled");
        assert_eq!(usage.prompt_tokens, 1024);
        assert_eq!(usage.cached_tokens, Some(512));
        assert!(!usage.estimated);

        // Zero / absent cached_tokens stays `None` (wire omits the field).
        let mut bare = AgentStreamAssembler::default();
        bare.ingest_data(
            r#"{"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":1,"total_tokens":11,"prompt_tokens_details":{"cached_tokens":0}}}"#,
        )
        .expect("bare usage chunk");
        let bare_completion = bare.finish();
        assert_eq!(bare_completion.usage.expect("bare usage").cached_tokens, None);
    }

    #[test]
    fn stream_assembler_assembles_native_tool_call_deltas() {
        let mut assembler = AgentStreamAssembler::default();

        // Cloud streams: content streams as text, tool calls arrive as
        // structured deltas (id/name first, argument fragments appended).
        assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"checking..."},"tool_calls":null}]}"#)
            .expect("content chunk");
        assembler
            .ingest_data(
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_9","function":{"name":"read_file","arguments":""}}]}}]}"#,
            )
            .expect("tool call head");
        assembler
            .ingest_data(
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"path\":\"a.txt\"}"}}]}}]}"#,
            )
            .expect("tool call arguments");
        // A second, parallel call finalized in one complete chunk.
        assembler
            .ingest_data(
                r#"{"choices":[{"delta":{"tool_calls":[{"index":1,"id":"call_10","function":{"name":"list","arguments":"{}"}}]}}]}"#,
            )
            .expect("second tool call");
        assembler
            .ingest_data(r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#)
            .expect("finish chunk");
        let completion = assembler.finish();

        assert_eq!(completion.content, "checking...");
        assert_eq!(completion.tool_calls.len(), 2);
        assert_eq!(completion.tool_calls[0].id, "call_9");
        assert_eq!(completion.tool_calls[0].name, "read_file");
        assert_eq!(completion.tool_calls[0].arguments, r#"{"path":"a.txt"}"#);
        assert_eq!(completion.tool_calls[1].name, "list");
        assert_eq!(completion.finish_reason.as_deref(), Some("tool_calls"));
    }

    #[test]
    fn stream_assembler_native_calls_win_over_text_embedded() {
        let mut assembler = AgentStreamAssembler::default();

        // Text that happens to contain a marker is NOT re-parsed as a tool
        // call when native structured calls are present.
        assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"<tool_call>"}}]}"#)
            .expect("text chunk");
        assembler
            .ingest_data(
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"echo","arguments":"{}"}}]}}]}"#,
            )
            .expect("native call");
        let completion = assembler.finish();

        assert_eq!(completion.tool_calls.len(), 1);
        assert_eq!(completion.tool_calls[0].name, "echo");
        assert_eq!(completion.finish_reason.as_deref(), Some("tool_calls"));
    }

    #[test]
    fn stream_assembler_holds_qwen_tool_call_until_complete() {
        let mut assembler = AgentStreamAssembler::default();

        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"<tool"}}]}"#)
                .expect("prefix")
                .is_empty()
        );
        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"_call>\n<function=echo>\n<parameter=message>\nhello\n</parameter>\n</function>\n</tool_call>"}}]}"#)
                .expect("complete tool call")
                .is_empty()
        );
        let completion = assembler.finish();

        assert_eq!(completion.tool_calls.len(), 1);
        assert_eq!(completion.tool_calls[0].name, "echo");
        assert_eq!(completion.tool_calls[0].arguments, r#"{"message":"hello"}"#);
        assert_eq!(completion.unstreamed_text_delta, None);
    }

    #[test]
    fn stream_assembler_holds_responses_json_until_finish() {
        let mut assembler = AgentStreamAssembler::default();

        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"{\"output\":[{\"type\":\"function_call\","}}]}"#)
                .expect("json prefix")
                .is_empty()
        );
        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"\"call_id\":\"call-1\",\"name\":\"echo\",\"arguments\":\"{\\\"message\\\":\\\"hello\\\"}\"}]}"}}]}"#)
                .expect("json suffix")
                .is_empty()
        );
        let completion = assembler.finish();

        assert_eq!(completion.tool_calls.len(), 1);
        assert!(
            Uuid::parse_str(&completion.tool_calls[0].id).is_ok(),
            "a streamed text call has an id of its own too"
        );
        assert_eq!(completion.tool_calls[0].name, "echo");
        assert_eq!(completion.unstreamed_text_delta, None);
    }

    #[test]
    fn stream_assembler_flushes_held_non_tool_json_on_finish() {
        let mut assembler = AgentStreamAssembler::default();

        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"{\"answer\":\"hello\"}"}}]}"#)
                .expect("json answer")
                .is_empty()
        );
        let completion = assembler.finish();

        assert!(completion.tool_calls.is_empty());
        assert_eq!(completion.unstreamed_text_delta.as_deref(), Some(r#"{"answer":"hello"}"#));
        assert_eq!(completion.content, r#"{"answer":"hello"}"#);
    }

    #[test]
    fn stream_assembler_keeps_incomplete_json_hidden_on_finish() {
        let mut assembler = AgentStreamAssembler::default();

        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"{\"output\":[{\"type\":\"function_call\""}}]}"#)
                .expect("json prefix")
                .is_empty()
        );
        let completion = assembler.finish();

        assert!(completion.tool_calls.is_empty());
        assert_eq!(completion.unstreamed_text_delta, None);
        assert_eq!(completion.content, "");
    }

    #[test]
    fn stream_assembler_keeps_incomplete_json_fence_hidden_on_finish() {
        let mut assembler = AgentStreamAssembler::default();

        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"```json\n{\"output\":[{\"type\":\"function_call\",\"name\":\"echo\"}]"}}]}"#)
                .expect("json fence")
                .is_empty()
        );
        let completion = assembler.finish();

        assert!(completion.tool_calls.is_empty());
        assert_eq!(completion.unstreamed_text_delta, None);
        assert_eq!(completion.content, "");
    }

    #[test]
    fn stream_assembler_keeps_incomplete_qwen_tool_call_hidden_on_finish() {
        let mut assembler = AgentStreamAssembler::default();

        let deltas = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"I need to check. <tool"}}]}"#)
            .expect("tool prefix");
        assert!(
            matches!(&deltas[0], AgentStreamDelta::Text(delta) if delta == "I need to check. ")
        );
        let completion = assembler.finish();

        assert!(completion.tool_calls.is_empty());
        assert_eq!(completion.unstreamed_text_delta, None);
        assert_eq!(completion.content, "I need to check.");
    }

    #[test]
    fn stream_assembler_streams_plain_text_before_qwen_tool_call() {
        let mut assembler = AgentStreamAssembler::default();

        let deltas = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"I need to check. <tool"}}]}"#)
            .expect("prefix");
        assert!(
            matches!(&deltas[0], AgentStreamDelta::Text(delta) if delta == "I need to check. ")
        );
        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"_call>\n<function=echo>\n<parameter=message>\nhello\n</parameter>\n</function>\n</tool_call>"}}]}"#)
                .expect("tool call")
                .is_empty()
        );
        let completion = assembler.finish();

        assert_eq!(completion.tool_calls.len(), 1);
        assert_eq!(completion.content, "I need to check.");
    }

    #[test]
    fn stream_assembler_holds_and_skips_complete_think_block() {
        let mut assembler = AgentStreamAssembler::default();

        // A provider routing thinking through the content channel: the block
        // must never surface as a visible delta, split at any chunk boundary.
        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"<thi"}}]}"#)
                .expect("partial open tag")
                .is_empty()
        );
        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"nk status=\"done\">\n\nsecret plan\n\n</thi"}}]}"#)
                .expect("block body")
                .is_empty()
        );
        let deltas = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"nk>\n\nfinal answer"}}]}"#)
            .expect("close and answer")
            .into_iter()
            .map(|delta| match delta {
                AgentStreamDelta::Text(text) => text,
                AgentStreamDelta::Reasoning(text) => text,
            })
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(deltas, "\n\nfinal answer");
        let completion = assembler.finish();

        // The LLM-grade content keeps the embedded block (next-turn prompt).
        assert_eq!(
            completion.content,
            "<think status=\"done\">\n\nsecret plan\n\n</think>\n\nfinal answer"
        );
        assert!(completion.content_already_streamed);
        assert_eq!(completion.unstreamed_text_delta, None);
    }

    #[test]
    fn stream_assembler_streams_text_around_think_blocks() {
        let mut assembler = AgentStreamAssembler::default();

        let first = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"A"}}]}"#)
            .expect("text before");
        assert!(matches!(&first[0], AgentStreamDelta::Text(delta) if delta == "A"));
        let held = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"<think>x</think>"}}]}"#)
            .expect("complete block");
        assert!(held.is_empty(), "block itself must not surface");
        let second = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"B<think>y</think>C"}}]}"#)
            .expect("text after");
        // One ingest call coalesces the text around the skipped block into a
        // single delta: "B" + skip + "C".
        assert!(matches!(&second[0], AgentStreamDelta::Text(delta) if delta == "BC"));
        assert_eq!(second.len(), 1);
    }

    #[test]
    fn stream_assembler_flush_drops_unterminated_think_tail() {
        let mut assembler = AgentStreamAssembler::default();

        let first = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"ok "}}]}"#)
            .expect("visible prefix");
        assert!(matches!(&first[0], AgentStreamDelta::Text(delta) if delta == "ok "));
        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"<think>truncated tail"}}]}"#)
                .expect("unterminated block")
                .is_empty()
        );
        let completion = assembler.finish();

        assert_eq!(completion.unstreamed_text_delta, None);
        // LLM-grade content keeps the raw tail; nothing more was streamed.
        assert_eq!(completion.content, "ok <think>truncated tail");
    }

    #[test]
    fn stream_assembler_think_gate_is_orthogonal_to_tool_call_gate() {
        let mut assembler = AgentStreamAssembler::default();

        let deltas = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"<think>reason</think>pre <tool"}}]}"#)
            .expect("think block then tool prefix")
            .into_iter()
            .map(|delta| match delta {
                AgentStreamDelta::Text(text) => text,
                AgentStreamDelta::Reasoning(text) => text,
            })
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(deltas, "pre ");
        assert!(
            assembler
                .ingest_data(
                    r#"{"choices":[{"delta":{"content":"_call>\n<function=echo>\n<parameter=message>\nhi\n</parameter>\n</function>\n</tool_call>"}}]}"#
                )
                .expect("tool call")
                .is_empty()
        );
        let completion = assembler.finish();

        assert_eq!(completion.tool_calls.len(), 1);
        assert_eq!(completion.tool_calls[0].name, "echo");
    }

    #[test]
    fn stream_assembler_flushes_non_json_code_fences_after_language() {
        let mut assembler = AgentStreamAssembler::default();

        assert!(
            assembler
                .ingest_data(r#"{"choices":[{"delta":{"content":"```"}}]}"#)
                .expect("fence prefix")
                .is_empty()
        );
        let deltas = assembler
            .ingest_data(r#"{"choices":[{"delta":{"content":"rust\nfn main() {}"}}]}"#)
            .expect("rust fence");

        assert!(
            matches!(&deltas[0], AgentStreamDelta::Text(delta) if delta == "```rust\nfn main() {}")
        );
    }
}
