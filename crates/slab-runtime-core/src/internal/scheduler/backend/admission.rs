use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use flume::Sender;
use tokio::sync::{
    OwnedRwLockReadGuard, OwnedRwLockWriteGuard, OwnedSemaphorePermit, Semaphore, broadcast,
};

use crate::base::error::CoreError;
use crate::internal::scheduler::backend::protocol::{BackendRequest, WorkerCommand};
use crate::internal::scheduler::backend::runner::{SharedIngressRx, shared_ingress};

/// Inference lease: blocks management mutations and holds compute quota.
pub struct InferenceLease {
    #[allow(dead_code)]
    mgmt_guard: OwnedRwLockReadGuard<()>,
    #[allow(dead_code)]
    compute_permit: OwnedSemaphorePermit,
}

impl std::fmt::Debug for InferenceLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InferenceLease").finish()
    }
}

/// Management lease: exclusive configuration lock for initialize/load/unload.
pub struct ManagementLease {
    #[allow(dead_code)]
    mgmt_guard: OwnedRwLockWriteGuard<()>,
}

impl std::fmt::Debug for ManagementLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ManagementLease").finish()
    }
}

#[derive(Debug, Clone)]
struct BackendHandle {
    semaphore: Arc<Semaphore>,
    ingress_tx: Option<Sender<BackendRequest>>,
    #[cfg_attr(not(test), allow(dead_code))]
    control_tx: Option<broadcast::Sender<WorkerCommand>>,
    management_lock: Arc<tokio::sync::RwLock<()>>,
    next_seq: Arc<AtomicU64>,
}

impl BackendHandle {
    fn new(
        capacity: usize,
        ingress_tx: Option<Sender<BackendRequest>>,
        control_tx: Option<broadcast::Sender<WorkerCommand>>,
    ) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(capacity)),
            ingress_tx,
            control_tx,
            management_lock: Arc::new(tokio::sync::RwLock::new(())),
            next_seq: Arc::new(AtomicU64::new(1)),
        }
    }
}

/// Manages backend admission, queue handles, and per-backend management locks.
#[derive(Debug, Clone)]
pub struct ResourceManager {
    config: ResourceManagerConfig,
    backends: Arc<RwLock<HashMap<String, BackendHandle>>>,
}

#[derive(Debug, Clone)]
pub struct ResourceManagerConfig {
    pub backend_capacity: usize,
    pub ingress_channel_capacity: usize,
    pub control_channel_capacity: usize,
}

impl Default for ResourceManagerConfig {
    fn default() -> Self {
        Self { backend_capacity: 4, ingress_channel_capacity: 128, control_channel_capacity: 16 }
    }
}

impl ResourceManager {
    /// Create an empty `ResourceManager`.
    pub fn new() -> Self {
        Self::with_config(ResourceManagerConfig::default())
    }

    pub fn with_config(config: ResourceManagerConfig) -> Self {
        Self { config, backends: Arc::new(RwLock::new(HashMap::new())) }
    }

    /// Register a backend using runtime-owned channels and bootstrap callback.
    /// The workers are only spawned once the backend map is known to be usable,
    /// so a failure never leaves them running unregistered.
    pub fn register_backend<F>(
        &mut self,
        backend_id: impl Into<String>,
        spawn_backend: F,
    ) -> Result<(), CoreError>
    where
        F: FnOnce(SharedIngressRx, broadcast::Sender<WorkerCommand>),
    {
        let mut backends = self.backends.write().map_err(|_| poisoned_backend_map())?;

        let (ingress_tx, ingress_rx) =
            flume::bounded::<BackendRequest>(self.config.ingress_channel_capacity);
        let (control_tx, _) =
            broadcast::channel::<WorkerCommand>(self.config.control_channel_capacity);
        let shared_ingress_rx = shared_ingress(ingress_rx);
        spawn_backend(shared_ingress_rx, control_tx.clone());

        backends.insert(
            backend_id.into(),
            BackendHandle::new(self.config.backend_capacity, Some(ingress_tx), Some(control_tx)),
        );
        Ok(())
    }

    fn handle(&self, backend_id: &str) -> Result<BackendHandle, CoreError> {
        self.backends
            .read()
            .map_err(|_| poisoned_backend_map())?
            .get(backend_id)
            .cloned()
            .ok_or_else(|| CoreError::DriverNotRegistered { driver_id: backend_id.to_owned() })
    }

    /// List registered backends in deterministic order.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn backend_ids(&self) -> Result<Vec<String>, CoreError> {
        let mut ids: Vec<String> =
            self.backends.read().map_err(|_| poisoned_backend_map())?.keys().cloned().collect();
        ids.sort();
        Ok(ids)
    }

    /// Clone backend ingress sender.
    pub fn ingress_tx(&self, backend_id: &str) -> Result<Sender<BackendRequest>, CoreError> {
        let handle = self.handle(backend_id)?;
        handle.ingress_tx.ok_or_else(|| CoreError::Busy { backend_id: backend_id.to_owned() })
    }

    /// Clone backend control sender.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn control_tx(
        &self,
        backend_id: &str,
    ) -> Result<broadcast::Sender<WorkerCommand>, CoreError> {
        let handle = self.handle(backend_id)?;
        handle.control_tx.ok_or_else(|| CoreError::Busy { backend_id: backend_id.to_owned() })
    }

    /// Monotonic management sequence id per backend stream.
    pub fn next_seq(&self, backend_id: &str) -> Result<u64, CoreError> {
        let handle = self.handle(backend_id)?;
        Ok(handle.next_seq.fetch_add(1, Ordering::Relaxed))
    }

    /// Wait for one of the backend's compute slots until `deadline`.
    async fn acquire_compute_permit(
        &self,
        handle: &BackendHandle,
        backend_id: &str,
        deadline: tokio::time::Instant,
    ) -> Result<OwnedSemaphorePermit, CoreError> {
        tokio::time::timeout_at(deadline, Arc::clone(&handle.semaphore).acquire_owned())
            .await
            .map_err(|_| CoreError::Timeout)?
            .map_err(|_| CoreError::Busy { backend_id: backend_id.to_owned() })
    }

    /// Acquire inference lease: read management lock + compute quota. One
    /// timeout covers both waits, in this order: a request that got a slot but
    /// cannot get the read lock in time — a load or unload holds the write lock
    /// for as long as it takes — gives the slot back with the error.
    pub async fn acquire_inference_lease(
        &self,
        backend_id: &str,
        timeout: Duration,
    ) -> Result<InferenceLease, CoreError> {
        let handle = self.handle(backend_id)?;
        let deadline = tokio::time::Instant::now() + timeout;
        let compute_permit = self.acquire_compute_permit(&handle, backend_id, deadline).await?;
        let mgmt_guard =
            tokio::time::timeout_at(deadline, Arc::clone(&handle.management_lock).read_owned())
                .await
                .map_err(|_| CoreError::Timeout)?;

        Ok(InferenceLease { mgmt_guard, compute_permit })
    }

    /// Acquire exclusive management lease for initialize/load/unload operations.
    /// Unlike the inference lease, the wait for the lock here has no timeout.
    pub async fn acquire_management_lease(
        &self,
        backend_id: &str,
    ) -> Result<ManagementLease, CoreError> {
        let handle = self.handle(backend_id)?;
        let mgmt_guard = Arc::clone(&handle.management_lock).write_owned().await;
        Ok(ManagementLease { mgmt_guard })
    }
}

/// The backend map is poisoned. Every entry point reports it the same way;
/// none of them panics or pretends nothing is registered.
fn poisoned_backend_map() -> CoreError {
    tracing::error!("backend map poisoned");
    CoreError::InternalPoisoned { lock_name: "backends".to_string() }
}

impl Default for ResourceManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{ResourceManager, ResourceManagerConfig};
    use crate::base::error::CoreError;

    #[tokio::test]
    async fn inference_lease_waits_for_available_capacity() {
        let mut manager = ResourceManager::with_config(ResourceManagerConfig {
            backend_capacity: 1,
            ..ResourceManagerConfig::default()
        });
        manager.register_backend("serial-backend", |_shared_rx, _control_tx| {}).expect("register");

        let lease = manager
            .acquire_inference_lease("serial-backend", std::time::Duration::from_secs(1))
            .await
            .expect("first lease should succeed");

        let clone = manager.clone();
        let waiter = tokio::spawn(async move {
            clone.acquire_inference_lease("serial-backend", std::time::Duration::from_secs(1)).await
        });

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        drop(lease);

        let second = waiter
            .await
            .expect("waiter task should not panic")
            .expect("second lease should succeed after the first is released");
        drop(second);
    }

    #[tokio::test]
    async fn unknown_backend_returns_driver_not_registered() {
        let manager = ResourceManager::new();
        let err = manager
            .acquire_inference_lease("missing-backend", std::time::Duration::from_millis(10))
            .await
            .expect_err("missing backend should fail");

        assert!(matches!(err, CoreError::DriverNotRegistered { .. }));
    }

    #[tokio::test]
    async fn inference_lease_times_out_when_capacity_is_unavailable() {
        let mut manager = ResourceManager::with_config(ResourceManagerConfig {
            backend_capacity: 1,
            ..ResourceManagerConfig::default()
        });
        manager.register_backend("serial-backend", |_shared_rx, _control_tx| {}).expect("register");

        let lease = manager
            .acquire_inference_lease("serial-backend", std::time::Duration::from_secs(1))
            .await
            .expect("first lease should succeed");
        let err = manager
            .acquire_inference_lease("serial-backend", std::time::Duration::from_millis(5))
            .await
            .expect_err("second lease should time out while capacity is held");

        drop(lease);
        assert!(matches!(err, CoreError::Timeout));
    }

    #[tokio::test]
    async fn management_lease_blocks_inference_until_released() {
        let mut manager = ResourceManager::new();
        manager
            .register_backend("managed-backend", |_shared_rx, _control_tx| {})
            .expect("register");

        let lease = manager
            .acquire_management_lease("managed-backend")
            .await
            .expect("management lease should succeed");
        let clone = manager.clone();
        let waiter = tokio::spawn(async move {
            clone
                .acquire_inference_lease("managed-backend", std::time::Duration::from_secs(1))
                .await
        });

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(!waiter.is_finished(), "inference should wait for management lease");
        drop(lease);

        let inference = tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
            .await
            .expect("waiter should complete after management lease is released")
            .expect("waiter task should not panic")
            .expect("inference lease should succeed");
        drop(inference);
    }

    #[tokio::test]
    async fn inference_lease_blocks_management_until_released() {
        let mut manager = ResourceManager::new();
        manager
            .register_backend("managed-backend", |_shared_rx, _control_tx| {})
            .expect("register");

        let lease = manager
            .acquire_inference_lease("managed-backend", std::time::Duration::from_secs(1))
            .await
            .expect("inference lease should succeed");
        let clone = manager.clone();
        let waiter =
            tokio::spawn(async move { clone.acquire_management_lease("managed-backend").await });

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(!waiter.is_finished(), "management should wait for inference lease");
        drop(lease);

        let management = tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
            .await
            .expect("waiter should complete after inference lease is released")
            .expect("waiter task should not panic")
            .expect("management lease should succeed");
        drop(management);
    }

    #[test]
    fn next_seq_is_monotonic_per_backend() {
        let mut manager = ResourceManager::new();
        manager.register_backend("backend-a", |_shared_rx, _control_tx| {}).expect("register");
        manager.register_backend("backend-b", |_shared_rx, _control_tx| {}).expect("register");

        assert_eq!(manager.next_seq("backend-a").expect("seq"), 1);
        assert_eq!(manager.next_seq("backend-a").expect("seq"), 2);
        assert_eq!(manager.next_seq("backend-b").expect("seq"), 1);
        assert_eq!(manager.next_seq("backend-a").expect("seq"), 3);
    }

    /// A load holds the management lock for as long as it takes. A request that
    /// already has the only slot must not sit on it behind that lock: the wait
    /// for the read lock is bounded by the same timeout, and the slot is given
    /// back when it runs out.
    #[tokio::test]
    async fn inference_lease_waiting_for_the_management_lock_times_out() {
        let mut manager = ResourceManager::with_config(ResourceManagerConfig {
            backend_capacity: 1,
            ..ResourceManagerConfig::default()
        });
        manager.register_backend("serial-backend", |_shared_rx, _control_tx| {}).expect("register");
        let management =
            manager.acquire_management_lease("serial-backend").await.expect("management lease");

        let stuck = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            manager.acquire_inference_lease("serial-backend", std::time::Duration::from_millis(50)),
        )
        .await
        .expect("the wait for the read lock must be bounded");
        assert!(matches!(stuck, Err(CoreError::Timeout)), "{stuck:?}");

        drop(management);
        manager
            .acquire_inference_lease("serial-backend", std::time::Duration::from_millis(50))
            .await
            .expect("the slot was given back when the request gave up");
    }

    /// One timeout covers both waits. A request that spent part of it waiting
    /// for a slot does not get a fresh one for the lock behind a queued load.
    #[tokio::test]
    async fn inference_lease_times_out_once_for_the_slot_and_the_lock() {
        let mut manager = ResourceManager::with_config(ResourceManagerConfig {
            backend_capacity: 2,
            ..ResourceManagerConfig::default()
        });
        manager.register_backend("serial-backend", |_shared_rx, _control_tx| {}).expect("register");
        let budget = std::time::Duration::from_millis(100);
        let first =
            manager.acquire_inference_lease("serial-backend", budget).await.expect("slot 1");
        let second =
            manager.acquire_inference_lease("serial-backend", budget).await.expect("slot 2");

        // Both slots are taken, so the next request waits for one.
        let timeout = std::time::Duration::from_millis(400);
        let started = std::time::Instant::now();
        let waiter_manager = manager.clone();
        let waiter = tokio::spawn(async move {
            waiter_manager.acquire_inference_lease("serial-backend", timeout).await
        });
        tokio::task::yield_now().await;

        // A load queues up behind the two leases. Tokio's lock lets a waiting
        // writer ahead of readers that come after it.
        let load_manager = manager.clone();
        let load =
            tokio::spawn(
                async move { load_manager.acquire_management_lease("serial-backend").await },
            );
        tokio::task::yield_now().await;

        // Halfway through the request's budget a slot opens up. The request
        // takes it, and then waits for the read lock the load is ahead of.
        tokio::time::sleep(timeout / 2).await;
        drop(first);

        let result = tokio::time::timeout(timeout * 3, waiter)
            .await
            .expect("the waiter must come back")
            .expect("the waiter task must not panic");
        assert!(matches!(result, Err(CoreError::Timeout)), "{result:?}");
        let elapsed = started.elapsed();
        assert!(
            elapsed >= timeout && elapsed < timeout * 2,
            "the second wait shares the first one's budget: {elapsed:?}"
        );

        drop(second);
        tokio::time::timeout(budget * 10, load)
            .await
            .expect("the load gets the lock once the leases are gone")
            .expect("the load task must not panic")
            .expect("the management lease");
    }

    /// A poisoned backend map used to be three different failures: a panic on
    /// registration, an error on lookup, and an empty list as if nothing were
    /// registered. Every entry point now returns the same error.
    #[test]
    fn a_poisoned_backend_map_is_an_error_everywhere() {
        let mut manager = ResourceManager::new();
        manager.register_backend("backend", |_shared_rx, _control_tx| {}).expect("register");
        let poisoner = manager.clone();
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.backends.write().expect("lock");
            panic!("poison the backend map");
        })
        .join();

        fn assert_poisoned<T: std::fmt::Debug>(result: Result<T, CoreError>) {
            assert!(matches!(result, Err(CoreError::InternalPoisoned { .. })), "{result:?}");
        }
        assert_poisoned(manager.backend_ids());
        assert_poisoned(manager.register_backend("later", |_shared_rx, _control_tx| {}));
        assert_poisoned(manager.next_seq("backend"));
        assert_poisoned(manager.ingress_tx("backend"));
        assert_poisoned(manager.control_tx("backend"));

        let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");
        assert_poisoned(runtime.block_on(
            manager.acquire_inference_lease("backend", std::time::Duration::from_millis(10)),
        ));
        assert_poisoned(runtime.block_on(manager.acquire_management_lease("backend")));
    }
}
