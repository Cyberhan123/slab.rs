use std::time::{SystemTime, UNIX_EPOCH};

use minijinja::value::{Value as MiniJinjaValue, ValueKind, from_args};
use minijinja::{Environment, Error, ErrorKind, UndefinedBehavior};
use serde_json::{Map, Value};

use crate::domain::models::{
    ChatReasoningEffort, ConversationMessage as DomainConversationMessage,
};
use crate::error::AppCoreError;

pub(super) fn build_prompt(
    messages: &[DomainConversationMessage],
    chat_template_source: Option<&str>,
    reasoning_effort: Option<ChatReasoningEffort>,
    tools: &[slab_proto::openai::FunctionTool],
) -> Result<String, AppCoreError> {
    // The `None` effort means "disable thinking" — only the boolean
    // `enable_thinking` carries that; no effort string is exposed for it.
    let effort_str = reasoning_effort
        .filter(|value| !matches!(value, ChatReasoningEffort::None))
        .map(|value| value.as_str());
    match chat_template_source.map(str::trim).filter(|value| !value.is_empty()) {
        Some(source) => render_minijinja_template(
            source,
            messages,
            reasoning_effort.map(|value| !matches!(value, ChatReasoningEffort::None)),
            effort_str,
            tools,
            TEMPLATE_FUEL,
        ),
        None => Ok(render_raw_chat(messages, tools)),
    }
}

/// The most template instructions one render may run.
///
/// The template comes from the model file, and one that cannot finish would
/// hold the request's thread for good. The Qwen3.5 template takes about 75
/// instructions per plain message and about 100 per message of a tool-using
/// history, so this leaves room for ten thousand messages; a test pins that a
/// history of several hundred stays below a tenth of it.
const TEMPLATE_FUEL: u64 = 1_000_000;

pub(super) fn default_stop_sequences(chat_template_source: Option<&str>) -> Vec<String> {
    let Some(source) = chat_template_source.map(str::trim).filter(|value| !value.is_empty()) else {
        return raw_chat_stop_sequences();
    };

    let mut stop_sequences = Vec::new();
    if source.contains("<|im_start|>") && source.contains("<|im_end|>") {
        push_unique(&mut stop_sequences, "<|im_end|>");
        push_unique(&mut stop_sequences, "<|endoftext|><|im_start|>");
        push_unique(&mut stop_sequences, "<|endoftext|>\n<|im_start|>");
    }
    if source.contains("<|eot_id|>") {
        push_unique(&mut stop_sequences, "<|eot_id|>");
    }
    if source.contains("</s>") {
        push_unique(&mut stop_sequences, "</s>");
    }

    stop_sequences
}

pub(super) fn trailing_stop_markers(chat_template_source: Option<&str>) -> Vec<String> {
    let Some(source) = chat_template_source.map(str::trim).filter(|value| !value.is_empty()) else {
        return Vec::new();
    };

    let mut markers = Vec::new();
    if source.contains("<|im_start|>") && source.contains("<|im_end|>") {
        push_unique(&mut markers, "<|endoftext|>");
    }

    markers
}

/// Returns `true` when the Jinja chat template natively references the
/// `enable_thinking` variable.  When this is the case the template itself
/// controls thinking behaviour (e.g. Qwen3, DeepSeek-R1) and external
/// reasoning-guidance system messages should be skipped to avoid confusing
/// the model.
///
/// `pub(crate)`: the model catalog also uses this as the "supports reasoning
/// effort tiers" capability signal for the harness model/list surface.
pub(crate) fn template_supports_thinking(chat_template_source: Option<&str>) -> bool {
    chat_template_source
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .is_some_and(|source| source.contains("enable_thinking"))
}

/// Renders `source` for `messages`, letting the template run at most `fuel`
/// instructions. A template that runs out of them is reported as invalid.
fn render_minijinja_template(
    source: &str,
    messages: &[DomainConversationMessage],
    enable_thinking: Option<bool>,
    reasoning_effort: Option<&str>,
    tools: &[slab_proto::openai::FunctionTool],
    fuel: u64,
) -> Result<String, AppCoreError> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_fuel(Some(fuel));
    env.set_unknown_method_callback(|_, value, method, args| {
        if value.kind() != ValueKind::String {
            return Err(Error::from(ErrorKind::UnknownMethod));
        }

        let Some(text) = value.as_str() else {
            return Err(Error::from(ErrorKind::UnknownMethod));
        };
        let (needle,): (&str,) = from_args(args)?;
        match method {
            "startswith" => Ok(MiniJinjaValue::from(text.starts_with(needle))),
            "endswith" => Ok(MiniJinjaValue::from(text.ends_with(needle))),
            _ => Err(Error::from(ErrorKind::UnknownMethod)),
        }
    });
    env.add_function("raise_exception", |message: String| -> Result<String, Error> {
        Err(Error::new(ErrorKind::InvalidOperation, message))
    });
    env.add_function("strftime_now", |format: String| -> Result<String, Error> {
        render_strftime_now(&format)
            .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, "unsupported time format"))
    });
    env.add_template("chat_template", source).map_err(|error| {
        AppCoreError::BadRequest(format!("configured chat_template failed to parse: {error}"))
    })?;

    let has_assistant_prefill = messages.last().is_some_and(|message| message.role == "assistant");
    let template_messages = normalize_template_messages(messages);
    let template = env.get_template("chat_template").map_err(|error| {
        AppCoreError::BadRequest(format!("configured chat_template failed to load: {error}"))
    })?;
    let eos_token = infer_eos_token(source);
    // Wrap each function tool in the canonical `Tool` enum so the internal
    // `type` tag is emitted on the wire. The bare `FunctionTool` struct no
    // longer carries a `type` field (slab-proto Tool serde Option 2 fix), so
    // serializing it directly would omit `"type":"function"`.
    let template_tools = serde_json::to_value(
        tools
            .iter()
            .map(|t| slab_proto::openai::Tool::FunctionTool(Box::new(t.clone())))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| Value::Array(Vec::new()));

    // The context is assembled as a JSON map with CONDITIONAL key insertion:
    // `enable_thinking` / `reasoning_effort` appear only when set, keeping
    // `{% if x is defined %}` semantics exact (a null value would make
    // `is defined` true and change Qwen3.5-class templates). Strict undefined
    // behaviour makes the EXTRA `reasoning_effort` key safe for templates that
    // never read it — the forward-compat hook for gpt-oss-harmony /
    // Qwen3.8-style templates that consume it natively.
    let mut render_context = serde_json::Map::new();
    render_context.insert(
        "messages".to_owned(),
        serde_json::to_value(&template_messages).map_err(|error| {
            AppCoreError::Internal(format!("template messages failed to serialize: {error}"))
        })?,
    );
    render_context.insert("add_generation_prompt".to_owned(), Value::Bool(!has_assistant_prefill));
    render_context.insert("continue_final_message".to_owned(), Value::Bool(has_assistant_prefill));
    render_context.insert("bos_token".to_owned(), Value::String(String::new()));
    render_context.insert("eos_token".to_owned(), Value::String(eos_token.to_owned()));
    render_context.insert("unk_token".to_owned(), Value::String(String::new()));
    render_context.insert("pad_token".to_owned(), Value::String(String::new()));
    render_context.insert("tools".to_owned(), template_tools);
    render_context.insert("documents".to_owned(), Value::Array(Vec::new()));
    if let Some(enable_thinking) = enable_thinking {
        render_context.insert("enable_thinking".to_owned(), Value::Bool(enable_thinking));
    }
    if let Some(reasoning_effort) = reasoning_effort {
        render_context
            .insert("reasoning_effort".to_owned(), Value::String(reasoning_effort.to_owned()));
    }

    template.render(render_context).map_err(|error| {
        if error.kind() == ErrorKind::OutOfFuel {
            return AppCoreError::BadRequest(format!(
                "configured chat_template is invalid: it ran past its {fuel}-instruction budget"
            ));
        }
        AppCoreError::BadRequest(format!("configured chat_template failed to render: {error}"))
    })
}

use slab_utils::thinking_markers::{THINK_CLOSE_TAG, THINK_OPEN_MARKER};

fn infer_eos_token(source: &str) -> &'static str {
    if source.contains("<|im_end|>") {
        "<|im_end|>"
    } else if source.contains("<|eot_id|>") {
        "<|eot_id|>"
    } else if source.contains("</s>") {
        "</s>"
    } else {
        ""
    }
}

fn push_unique(values: &mut Vec<String>, value: &str) {
    if !values.iter().any(|item| item == value) {
        values.push(value.to_owned());
    }
}

fn raw_chat_stop_sequences() -> Vec<String> {
    // The raw fallback prompt renders `Role: ...` lines and ends with `Assistant:`.
    // Treat the next role marker as a stop boundary so echoed turns do not leak into output.
    let mut stop_sequences = Vec::new();
    for marker in ["\nSystem:", "\nUser:", "\nAssistant:", "\nTool:"] {
        push_unique(&mut stop_sequences, marker);
    }
    stop_sequences
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NormalizedAssistantContent {
    content: String,
    reasoning: Option<String>,
}

fn normalize_template_messages(messages: &[DomainConversationMessage]) -> Vec<Value> {
    let mut result: Vec<Value> = Vec::with_capacity(messages.len() + 1);

    // Local chat templates (llama.cpp / HF jinja) have no `developer` role and
    // require `system` only at index 0 — e.g. the Qwen3.5 template raises
    // `System message must be at the beginning` on any later system message.
    // Coalesce every system + developer fragment into a single leading system
    // block so the template sees exactly one system message, preserving the
    // original order of the fragments. Trailing developer messages (e.g. hook
    // observations appended via `append_observations`) are folded in too.
    let system_blob: Vec<String> = messages
        .iter()
        .filter(|message| matches!(message.role.as_str(), "system" | "developer"))
        .map(|message| message.rendered_text())
        .filter(|text| !text.trim().is_empty())
        .collect();
    if !system_blob.is_empty() {
        let mut object = Map::new();
        object.insert("role".to_owned(), Value::String("system".to_owned()));
        object.insert("content".to_owned(), Value::String(system_blob.join("\n\n")));
        object.insert("tool_calls".to_owned(), Value::Array(Vec::new()));
        result.push(Value::Object(object));
    }

    for message in messages {
        if matches!(message.role.as_str(), "system" | "developer") {
            continue;
        }
        result.push(normalize_template_message(message));
    }
    result
}

fn normalize_template_message(message: &DomainConversationMessage) -> Value {
    let mut object = Map::new();
    let mut content = serde_json::to_value(&message.content)
        .unwrap_or_else(|_| Value::String(message.rendered_text()));

    if message.role == "assistant"
        && let Some(text) = content.as_str()
        && let Some(normalized) = normalize_assistant_content(text)
    {
        content = Value::String(normalized.content);
        if let Some(reasoning) = normalized.reasoning {
            object.insert("reasoning_content".to_owned(), Value::String(reasoning));
        }
    }

    // Local chat templates (llama.cpp / HF jinja) have no `developer` role —
    // fold it into `system` so the model renders it correctly. `developer`
    // remains a first-class internal role everywhere else; the cloud provider
    // boundary also flattens it to `system` (see `domain::services::llm::cloud`
    // — genai 0.6.5 exposes no `Developer` chat role variant).
    let role = if message.role == "developer" { "system".to_owned() } else { message.role.clone() };
    object.insert("role".to_owned(), Value::String(role));
    object.insert("content".to_owned(), content);

    if let Some(name) = message.name.as_ref() {
        object.insert("name".to_owned(), Value::String(name.clone()));
    }
    if let Some(tool_call_id) = message.tool_call_id.as_ref() {
        object.insert("tool_call_id".to_owned(), Value::String(tool_call_id.clone()));
    }
    let tool_calls = if message.tool_calls.is_empty() {
        Value::Array(Vec::new())
    } else {
        normalize_template_tool_calls(&message.tool_calls)
    };
    object.insert("tool_calls".to_owned(), tool_calls);

    Value::Object(object)
}

fn normalize_template_tool_calls(tool_calls: &[slab_types::chat::ConversationToolCall]) -> Value {
    let mut value = serde_json::to_value(tool_calls).unwrap_or_else(|_| Value::Array(Vec::new()));
    let Some(calls) = value.as_array_mut() else {
        return Value::Array(Vec::new());
    };

    for call in calls {
        let Some(arguments) = call.pointer_mut("/function/arguments") else {
            continue;
        };
        let Some(text) = arguments.as_str() else {
            continue;
        };
        *arguments = serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(Map::new()));
    }

    value
}

fn normalize_assistant_content(raw: &str) -> Option<NormalizedAssistantContent> {
    let open_start = raw.find(THINK_OPEN_MARKER)?;
    let after_open_marker = &raw[open_start..];
    let open_end_rel = after_open_marker.find('>')?;
    let reasoning_start = open_start + open_end_rel + 1;
    let close_rel = raw[reasoning_start..].find(THINK_CLOSE_TAG)?;
    let close_start = reasoning_start + close_rel;
    let close_end = close_start + THINK_CLOSE_TAG.len();

    let mut content = raw[..open_start].to_owned();
    content.push_str(&raw[close_end..]);

    let reasoning = raw[reasoning_start..close_start].trim();
    Some(NormalizedAssistantContent {
        content,
        reasoning: (!reasoning.is_empty()).then(|| reasoning.to_owned()),
    })
}

fn render_strftime_now(format: &str) -> Option<String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let datetime = chrono::DateTime::<chrono::Utc>::from_timestamp(now as i64, 0)?;
    Some(datetime.format(format).to_string())
}

fn render_raw_chat(
    messages: &[DomainConversationMessage],
    tools: &[slab_proto::openai::FunctionTool],
) -> String {
    let (history, assistant_prefill) = split_assistant_prefill(messages);
    let mut lines: Vec<String> = Vec::new();
    if !tools.is_empty() {
        lines.push(format!("System: {}", raw_tool_prompt(tools)));
    }
    lines.extend(
        history
            .iter()
            .map(|message| format!("{}: {}", display_role(&message.role), message.rendered_text())),
    );
    let mut assistant = String::from("Assistant:");
    if let Some(prefill) = assistant_prefill.as_deref()
        && !prefill.is_empty()
    {
        assistant.push(' ');
        assistant.push_str(prefill);
    }
    lines.push(assistant);
    lines.join("\n")
}

fn raw_tool_prompt(tools: &[slab_proto::openai::FunctionTool]) -> String {
    let wrapped: Vec<slab_proto::openai::Tool> =
        tools.iter().map(|t| slab_proto::openai::Tool::FunctionTool(Box::new(t.clone()))).collect();
    let tools_json = serde_json::to_string_pretty(&wrapped).unwrap_or_else(|_| "[]".to_owned());
    format!(
        "Tools are available as OpenAI Responses function tools.\n\
Available tools:\n{tools_json}\n\
When a tool is required, respond with one JSON object only and no markdown:\n\
{{\"output\":[{{\"type\":\"function_call\",\"call_id\":\"call_<unique>\",\"name\":\"tool_name\",\"arguments\":\"{{\\\"arg\\\":\\\"value\\\"}}\"}}]}}\n\
The `arguments` field must be a JSON string. If no tool is needed, answer normally."
    )
}

fn split_assistant_prefill(
    messages: &[DomainConversationMessage],
) -> (&[DomainConversationMessage], Option<String>) {
    match messages.last() {
        Some(message) if message.role == "assistant" => {
            (&messages[..messages.len().saturating_sub(1)], Some(message.rendered_text()))
        }
        _ => (messages, None),
    }
}

fn display_role(role: &str) -> &str {
    match role {
        "user" => "User",
        "assistant" => "Assistant",
        "system" | "developer" => "System",
        "tool" | "function" => "Tool",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::build_prompt;
    use crate::domain::models::{
        ChatReasoningEffort, ConversationMessage as DomainConversationMessage,
        ConversationMessageContent,
    };
    use crate::error::AppCoreError;
    use serde_json::Value;
    use slab_proto::openai::FunctionTool;

    const QWEN35_TEMPLATE: &str =
        include_str!("../../../../../../models/llama/Qwen3.5-9B/configs/chat_template.jinja");

    fn message(role: &str, content: &str) -> DomainConversationMessage {
        DomainConversationMessage {
            role: role.to_owned(),
            content: ConversationMessageContent::Text(content.to_owned()),
            name: None,
            tool_call_id: None,
            tool_calls: Vec::new(),
        }
    }

    fn echo_tool() -> FunctionTool {
        let mut tool = FunctionTool::new(
            "echo".to_owned(),
            Some([("type".to_owned(), Value::String("object".to_owned()))].into_iter().collect()),
            Some(true),
        );
        tool.description = Some(Some("Echo a message".to_owned()));
        tool
    }

    #[test]
    fn raw_chat_fallback_transcribes_messages_without_heuristics() {
        let rendered =
            build_prompt(&[message("system", "hi"), message("user", "hello")], None, None, &[])
                .expect("raw fallback prompt");

        assert_eq!(rendered, "System: hi\nUser: hello\nAssistant:");
    }

    #[test]
    fn developer_role_folds_into_system_for_local_template() {
        // llama.cpp / HF jinja templates have no `developer` role; the minijinja
        // path must fold it into `system` before rendering.
        let template =
            "{% for message in messages %}[{{ message.role }}] {{ message.content }}\n{% endfor %}";
        let rendered = build_prompt(
            &[message("developer", "you are a coder"), message("user", "hi")],
            Some(template),
            None,
            &[],
        )
        .expect("rendered prompt");

        assert!(rendered.contains("[system] you are a coder"));
        assert!(!rendered.contains("developer"));
    }

    #[test]
    fn coalesces_system_and_developer_into_single_leading_system() {
        // Regression: multiple system/developer fragments must merge into a
        // single leading `system` message so HF jinja templates that require
        // system only at index 0 (e.g. Qwen3.5) don't raise. Trailing
        // developer messages (e.g. hook observations) are folded in too.
        let template =
            "{% for message in messages %}[{{ message.role }}] {{ message.content }}\n{% endfor %}";
        let rendered = build_prompt(
            &[
                message("system", "persona"),
                message("developer", "env"),
                message("developer", "perm"),
                message("user", "hi"),
                message("developer", "trailing-obs"),
            ],
            Some(template),
            None,
            &[],
        )
        .expect("coalesced prompt");

        assert_eq!(rendered.matches("[system]").count(), 1);
        // All system/developer text merged in original order.
        assert!(rendered.contains("[system] persona\n\nenv\n\nperm\n\ntrailing-obs"));
        assert!(rendered.contains("[user] hi"));
        assert!(!rendered.contains("[developer]"));
    }

    #[test]
    fn qwen35_template_renders_multi_fragment_context_without_system_collision() {
        // Mirrors the ContextInstructionHook startup batch: 1 system (persona)
        // + N developer fragments + a user turn. Before the fix this raised
        // `System message must be at the beginning` (chat_template:85).
        let rendered = build_prompt(
            &[
                message("system", "You are Slab."),
                message("developer", "<environment_context>cwd=/x</environment_context>"),
                message(
                    "developer",
                    "<permissions_instructions>mode=full</permissions_instructions>",
                ),
                message("user", "hello"),
            ],
            Some(QWEN35_TEMPLATE),
            Some(ChatReasoningEffort::None),
            &[],
        )
        .expect("qwen3.5 multi-fragment prompt should render");

        assert_eq!(rendered.matches("<|im_start|>system\n").count(), 1);
        let system_block = rendered
            .split("<|im_start|>system\n")
            .nth(1)
            .and_then(|rest| rest.split("<|im_end|>").next())
            .expect("system block present");
        assert!(system_block.contains("You are Slab."));
        assert!(system_block.contains("<environment_context>"));
        assert!(system_block.contains("<permissions_instructions>"));
    }

    #[test]
    fn minijinja_template_renders_hf_style_messages() {
        let template = "{% for message in messages %}[{{ message.role }}] {{ message.content }}\n{% endfor %}{% if add_generation_prompt %}[assistant] {% endif %}";
        let rendered = build_prompt(
            &[message("system", "hi"), message("user", "hello")],
            Some(template),
            None,
            &[],
        )
        .expect("template prompt");

        assert_eq!(rendered, "[system] hi\n[user] hello\n[assistant] ");
    }

    #[test]
    fn assistant_prefill_disables_generation_prompt_for_templates() {
        let template = "{% for message in messages %}[{{ message.role }}] {{ message.content }}\n{% endfor %}{% if add_generation_prompt %}[assistant]{% endif %}";
        let rendered = build_prompt(
            &[message("user", "hello"), message("assistant", "partial")],
            Some(template),
            None,
            &[],
        )
        .expect("template prompt");

        assert_eq!(rendered, "[user] hello\n[assistant] partial\n");
    }

    #[test]
    fn minijinja_template_normalizes_stored_reasoning_blocks_for_history() {
        let template = "{% for message in messages %}{% if message.role == 'assistant' %}{% if message.reasoning_content is defined and message.reasoning_content is string %}<think>{{ message.reasoning_content }}</think>{{ message.content }}{% else %}{{ message.content }}{% endif %}{% endif %}{% endfor %}";
        let rendered = build_prompt(
            &[message(
                "assistant",
                "<think status=\"done\">\n\nstep by step\n\n</think>\n\nfinal answer",
            )],
            Some(template),
            None,
            &[],
        )
        .expect("normalized template prompt");

        assert_eq!(rendered, "<think>step by step</think>\n\nfinal answer");
    }

    #[test]
    fn minijinja_template_omits_enable_thinking_when_unspecified() {
        let rendered = build_prompt(
            &[message("user", "hello")],
            Some("{% if enable_thinking is defined %}defined{% else %}undefined{% endif %}"),
            None,
            &[],
        )
        .expect("template prompt");

        assert_eq!(rendered, "undefined");
    }

    #[test]
    fn minijinja_template_sets_enable_thinking_when_reasoning_is_disabled() {
        let rendered = build_prompt(
            &[message("user", "hello")],
            Some(
                "{% if add_generation_prompt %}{% if enable_thinking is defined and not enable_thinking %}<think></think>{% else %}<think>{% endif %}{% endif %}",
            ),
            Some(ChatReasoningEffort::None),
            &[],
        )
        .expect("template prompt");

        assert_eq!(rendered, "<think></think>");
    }

    #[test]
    fn minijinja_template_exposes_reasoning_effort_only_when_set() {
        let template =
            "{% if reasoning_effort is defined %}{{ reasoning_effort }}{% else %}unset{% endif %}";

        let rendered = build_prompt(
            &[message("user", "hello")],
            Some(template),
            Some(ChatReasoningEffort::Medium),
            &[],
        )
        .expect("template prompt");
        assert_eq!(rendered, "medium");

        // The `None` variant is "disable thinking", not an effort level — no
        // string is exposed to the template.
        let rendered = build_prompt(
            &[message("user", "hello")],
            Some(template),
            Some(ChatReasoningEffort::None),
            &[],
        )
        .expect("template prompt");
        assert_eq!(rendered, "unset");

        let rendered = build_prompt(&[message("user", "hello")], Some(template), None, &[])
            .expect("template prompt");
        assert_eq!(rendered, "unset");
    }

    #[test]
    fn qwen35_template_keeps_auto_reasoning_prompt_open() {
        let rendered = build_prompt(&[message("user", "hello")], Some(QWEN35_TEMPLATE), None, &[])
            .expect("qwen3.5 prompt");

        assert!(rendered.ends_with("<|im_start|>assistant\n<think>\n"));
    }

    #[test]
    fn qwen35_template_prefills_open_think_when_reasoning_is_enabled() {
        let rendered = build_prompt(
            &[message("user", "hello")],
            Some(QWEN35_TEMPLATE),
            Some(ChatReasoningEffort::Medium),
            &[],
        )
        .expect("qwen3.5 prompt");

        assert!(rendered.ends_with("<|im_start|>assistant\n<think>\n"));
    }

    #[test]
    fn qwen35_template_closes_empty_think_block_when_reasoning_is_disabled() {
        let rendered = build_prompt(
            &[message("user", "hello")],
            Some(QWEN35_TEMPLATE),
            Some(ChatReasoningEffort::None),
            &[],
        )
        .expect("qwen3.5 prompt");

        assert!(rendered.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
    }

    #[test]
    fn qwen35_template_renders_assistant_history_without_tool_calls() {
        let rendered = build_prompt(
            &[
                message("user", "remember CTX"),
                message("assistant", "stored CTX"),
                message("user", "recall it"),
            ],
            Some(QWEN35_TEMPLATE),
            Some(ChatReasoningEffort::None),
            &[],
        )
        .expect("qwen3.5 prompt");

        assert!(rendered.contains("<|im_start|>assistant\nstored CTX<|im_end|>"));
        assert!(rendered.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
    }

    #[test]
    fn minijinja_template_exposes_empty_tool_calls_for_all_roles() {
        let template =
            "{% for message in messages %}{% if message.tool_calls %}tool{% endif %}{% endfor %}";
        let rendered = build_prompt(
            &[message("user", "hello"), message("assistant", "hi"), message("tool", "ok")],
            Some(template),
            None,
            &[],
        )
        .expect("template prompt");

        assert_eq!(rendered, "");
    }

    #[test]
    fn qwen35_template_receives_function_tools() {
        let tools = vec![echo_tool()];
        let rendered =
            build_prompt(&[message("user", "hello")], Some(QWEN35_TEMPLATE), None, &tools)
                .expect("qwen3.5 prompt");

        assert!(rendered.contains("<tools>"));
        assert!(rendered.contains(r#""type":"function""#));
        assert!(rendered.contains(r#""name":"echo""#));
        assert!(rendered.contains("<tool_call>"));
    }

    #[test]
    fn minijinja_template_infers_chatml_eos_token() {
        let rendered =
            build_prompt(&[message("user", "hello")], Some("{{ eos_token }}<|im_end|>"), None, &[])
                .expect("template prompt");

        assert_eq!(rendered, "<|im_end|><|im_end|>");
    }

    #[test]
    fn default_stop_sequences_detect_chatml_boundaries() {
        let stop = super::default_stop_sequences(Some("<|im_start|>assistant\n<|im_end|>\n"));
        let trailing = super::trailing_stop_markers(Some("<|im_start|>assistant\n<|im_end|>\n"));

        assert!(stop.contains(&"<|im_end|>".to_owned()));
        assert!(stop.contains(&"<|endoftext|><|im_start|>".to_owned()));
        assert!(trailing.contains(&"<|endoftext|>".to_owned()));
    }

    #[test]
    fn default_stop_sequences_detect_raw_chat_boundaries() {
        let stop = super::default_stop_sequences(None);

        assert!(stop.contains(&"\nUser:".to_owned()));
        assert!(stop.contains(&"\nAssistant:".to_owned()));
        assert!(stop.contains(&"\nSystem:".to_owned()));
        assert!(stop.contains(&"\nTool:".to_owned()));
    }

    #[test]
    fn a_template_that_never_stops_rendering_is_refused() {
        // A template from a broken or hostile model file. A single `range` is
        // capped by minijinja itself; nesting two is not. The render runs on a
        // thread of its own so that, should it never return, the test fails
        // instead of hanging.
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let outcome = build_prompt(
                &[message("user", "hello")],
                Some(
                    "{% for i in range(100000) %}{% for j in range(100000) %}{% endfor %}{% endfor %}",
                ),
                None,
                &[],
            );
            let _ = done_tx.send(outcome.map(|_| ()));
        });

        let outcome = done_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the template must stop rendering");
        let error = outcome.expect_err("a template that cannot finish must be refused");
        let AppCoreError::BadRequest(message) = error else {
            panic!("a template that cannot finish must be refused as a bad request, got {error:?}");
        };
        assert!(message.contains("budget"), "{message}");
    }

    #[test]
    fn the_real_qwen_template_with_a_long_history_stays_far_below_the_budget() {
        use slab_types::chat::{ConversationToolCall, ConversationToolFunction};

        // `TEMPLATE_FUEL` is a fixed number, so this pins what it was sized
        // for: several hundred messages on a real model's template, using tools
        // and with tools declared, which cost more per message than plain text.
        let text = |seed: usize| {
            format!("Message {seed}: the quick brown fox jumps over the lazy dog. ")
                .repeat(4)
                .trim()
                .to_owned()
        };
        let mut messages = vec![message("system", "You are Slab.")];
        for index in 0..125 {
            messages.push(message("user", &text(index)));
            messages.push(DomainConversationMessage {
                role: "assistant".to_owned(),
                content: ConversationMessageContent::Text(String::new()),
                name: None,
                tool_call_id: None,
                tool_calls: vec![ConversationToolCall {
                    id: Some(format!("call_{index}")),
                    r#type: "function".to_owned(),
                    function: ConversationToolFunction {
                        name: "echo".to_owned(),
                        arguments: r#"{"message":"hello"}"#.to_owned(),
                    },
                }],
            });
            messages.push(DomainConversationMessage {
                role: "tool".to_owned(),
                content: ConversationMessageContent::Text(format!("echo: {}", text(index))),
                name: None,
                tool_call_id: Some(format!("call_{index}")),
                tool_calls: Vec::new(),
            });
            messages.push(message("assistant", &text(index + 1000)));
        }
        messages.push(message("user", "and now?"));
        let tools: Vec<FunctionTool> = (0..60).map(|_| echo_tool()).collect();
        assert_eq!(messages.len(), 502);

        let rendered = super::render_minijinja_template(
            QWEN35_TEMPLATE,
            &messages,
            Some(false),
            None,
            &tools,
            super::TEMPLATE_FUEL / 10,
        )
        .expect("a history of several hundred messages must stay far below the budget");

        assert!(rendered.contains("<|im_start|>user\nand now?<|im_end|>"));
        assert!(rendered.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
    }
}
