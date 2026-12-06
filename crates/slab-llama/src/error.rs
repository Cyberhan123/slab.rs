use std::ffi::NulError;
use std::str::Utf8Error;

/// Errors that can occur when using the llama API.
#[derive(Debug, thiserror::Error)]
pub enum LlamaError {
    /// Failed to initialize or load something (null pointer returned).
    #[error("llama.cpp returned a null pointer")]
    NullPointer,

    /// A null byte was detected in a user-provided string.
    #[error("null byte in user-provided string: {0}")]
    NullByteInString(#[from] NulError),

    /// Invalid UTF-8 detected in a string from llama.cpp.
    #[error("invalid UTF-8 in string from llama.cpp: {0}")]
    InvalidUtf8(#[from] Utf8Error),

    /// Failed to load the model (llama returned null).
    #[error("failed to load the llama model")]
    ModelLoadFailed,

    /// Failed to create a context (llama returned null).
    #[error("failed to create llama context")]
    ContextCreateFailed,

    /// Tokenization failed (returned negative token count).
    #[error("tokenization failed with code {0}")]
    TokenizeFailed(i32),

    /// Decode failed.
    #[error("decode failed with code {0}")]
    DecodeFailed(i32),

    /// The context cannot hold `needed` more tokens after the `n_past` already
    /// in the cache.
    ///
    /// The signal of the inference loop's capacity check, raised before decode.
    /// It does not leave the worker: a prompt that does not fit is reported as
    /// [`LlamaError::PromptExceedsContext`], and a generation that runs out of
    /// context ends cleanly.
    #[error(
        "context capacity exceeded: needed {needed} tokens, {n_past} already in cache, context_length={context_length}"
    )]
    ContextCapacityExceeded { needed: usize, n_past: usize, context_length: usize },

    /// The prompt of a request has more tokens than the context holds. Raised
    /// while the prompt is fed, so nothing was generated yet.
    #[error(
        "the prompt has {prompt_tokens} tokens but the model's context window holds only {context_length}; load the model with a larger context or shorten the prompt"
    )]
    PromptExceedsContext { prompt_tokens: usize, context_length: usize },

    /// Other sessions on the same context hold the cells this prompt needs.
    /// Every sequence on a context with a unified KV cache draws from the same
    /// cells, so a prompt can be refused with room left in its own conversation.
    #[error(
        "other conversations on this context hold {held_by_others} of the model's {context_length}-token context window, leaving no room for the {needed} tokens this conversation needs"
    )]
    SharedContextExhausted { needed: usize, held_by_others: usize, context_length: usize },

    /// Token-to-piece conversion failed.
    #[error("token to piece conversion failed with code {0}")]
    TokenToPieceFailed(i32),

    /// Chat template application failed.
    #[error("chat template application failed with code {0}")]
    ChatTemplateApplyFailed(i32),

    /// Model quantization failed. `log` holds the warning and error lines
    /// llama.cpp logged while it ran: the only place it says why.
    #[error("llama model quantization failed: {log}")]
    QuantizeFailed { log: String },

    /// Batch is full - cannot add more tokens.
    #[error("batch is full, cannot add more tokens")]
    BatchFull,

    /// Failed to load a LoRA adapter (llama returned null).
    #[error("failed to load LoRA adapter")]
    LoraAdapterLoadFailed,

    /// Failed to set LoRA adapters on a context.
    #[error("failed to set LoRA adapters with code {0}")]
    SetAdaptersFailed(i32),

    /// A state operation failed (returned 0 bytes).
    #[error("llama state operation failed")]
    StateFailed,

    /// A LoRA adapter metadata lookup failed (key not found or index out of range).
    #[error("LoRA adapter metadata lookup failed")]
    AdapterMetaFailed,
}
