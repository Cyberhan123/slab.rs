pub mod diffusion;
pub mod llama;
pub mod whisper;

use slab_candle::diffusion::CandleDiffusionError;
use slab_candle::llm::CandleLlmError;
use slab_candle::whisper::CandleWhisperError;
use slab_runtime_core::CoreError;
use slab_runtime_core::backend::ResourceManager;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CandleEngineError {
    #[error("candle/llama/error {0}")]
    Llama(#[from] CandleLlmError),

    #[error("candle/whisper/error {0}")]
    Whisper(#[from] CandleWhisperError),

    #[error("candle/diffusion/error {0}")]
    Diffusion(#[from] CandleDiffusionError),
}

macro_rules! impl_candle_from {
    ($($ty:path => $component:literal),+ $(,)?) => {
        $(
            impl From<$ty> for slab_runtime_core::CoreError {
                fn from(error: $ty) -> Self {
                    slab_runtime_core::CoreError::CandleEngine {
                        component: $component.to_owned(),
                        message: error.to_string(),
                    }
                }
            }
        )+
    };
}

impl_candle_from!(
    CandleEngineError => "candle",
);

#[derive(Debug, Clone, Default)]
pub struct CandleBackendConfig {
    pub enable_llama: bool,
    pub enable_whisper: bool,
    pub enable_diffusion: bool,
}

pub fn service_ids(config: &CandleBackendConfig) -> Vec<&'static str> {
    let mut service_ids = Vec::new();

    if config.enable_llama {
        service_ids.push("candle.llama");
    }

    if config.enable_whisper {
        service_ids.push("candle.whisper");
    }

    if config.enable_diffusion {
        service_ids.push("candle.diffusion");
    }

    service_ids
}

pub fn register(
    config: &CandleBackendConfig,
    resource_manager: &mut ResourceManager,
    worker_count: usize,
) -> Result<(), CoreError> {
    if config.enable_llama {
        resource_manager.register_backend("candle.llama", move |shared_rx, control_tx| {
            llama::spawn_backend_with_engine(shared_rx, control_tx, None);
        })?;
    }

    if config.enable_whisper {
        resource_manager.register_backend("candle.whisper", move |shared_rx, control_tx| {
            whisper::spawn_backend(shared_rx, control_tx, worker_count);
        })?;
    }

    if config.enable_diffusion {
        resource_manager.register_backend("candle.diffusion", move |shared_rx, control_tx| {
            diffusion::spawn_backend(shared_rx, control_tx, worker_count);
        })?;
    }

    Ok(())
}

#[cfg(test)]
pub(super) mod test_support {
    use slab_runtime_core::backend::{PeerControlBus, WorkerCommand};
    use tokio::sync::broadcast;

    pub(super) fn peer_control_bus() -> PeerControlBus {
        let (bc_tx, _) = broadcast::channel::<WorkerCommand>(8);
        PeerControlBus::new(bc_tx, 0)
    }
}
