use std::path::PathBuf;

use slab_llama::{LlamaError, runtime::LlamaRuntimeError};
use thiserror::Error;

pub use slab_llama::runtime::{SessionId, StreamChunk, StreamHandle};

#[derive(Debug, Error)]
pub enum GGMLLlamaEngineError {
    #[error("Lock poisoned while trying to {operation}")]
    LockPoisoned { operation: &'static str },

    #[error("Model path contains invalid UTF-8")]
    InvalidModelPathUtf8,

    #[error("Llama model not loaded")]
    ModelNotLoaded,

    #[error("Invalid llama worker count: {num_workers} (must be > 0)")]
    InvalidWorkerCount { num_workers: usize },

    #[error("Failed to initialize llama dynamic library at: {path}")]
    InitializeDynamicLibrary {
        path: PathBuf,
        #[source]
        source: libloading::Error,
    },

    #[error("Failed to load llama model from: {model_path}")]
    LoadModel {
        model_path: String,
        #[source]
        source: LlamaError,
    },

    #[error("Failed to load multimodal projector from: {mmproj_path}: {message}")]
    MultimodalLoad { mmproj_path: String, message: String },

    #[error("Session key '{key}' is already active")]
    SessionKeyBusy { key: String },

    #[error(transparent)]
    Runtime(#[from] LlamaRuntimeError),

    #[error("Inference stream error: {message}")]
    InferenceStreamError { message: String },

    // The reason is part of the message, not a `source`: the worker hands the
    // text on alone, so a chained cause would be lost on the way to the task.
    #[error("Failed to quantize {input_path} -> {output_path}: {source}")]
    Quantize { input_path: String, output_path: String, source: LlamaError },
}

#[derive(Debug, Error)]
pub(crate) enum GGMLLlamaWorkerError {
    #[error("contract error: {message}")]
    Contract { message: String },
    #[error("load failed: {message}")]
    Load { message: String },
    #[error("unload failed: {message}")]
    Unload { message: String },
    #[error("inference failed: {message}")]
    Inference { message: String },
    #[error("internal error: {message}")]
    Internal { message: String },
}

impl GGMLLlamaWorkerError {
    pub(crate) fn contract(message: impl Into<String>) -> Self {
        Self::Contract { message: message.into() }
    }

    pub(crate) fn load(message: impl Into<String>) -> Self {
        Self::Load { message: message.into() }
    }

    pub(crate) fn unload(message: impl Into<String>) -> Self {
        Self::Unload { message: message.into() }
    }

    pub(crate) fn inference(message: impl Into<String>) -> Self {
        Self::Inference { message: message.into() }
    }

    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self::Internal { message: message.into() }
    }
}
