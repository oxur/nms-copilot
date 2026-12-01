//! MCP server integration for NMS Copilot.
//!
//! The server exposes the current [`GalaxyModel`] through [`tools`] and
//! [`resources`]. Registry futures read the shared model when polled;
//! constructing or listing a registry does not start a server, watcher, or
//! cache writer.
//!
//! # Transports and ownership
//!
//! `Transport::Stdio` is always available. `Transport::Http` and the owned
//! HTTP worker API require the `http` feature. The owned
//! `spawn_mcp_background_with_updates` API returns after binding and reports
//! the actual local address through `McpBackgroundHandle`. Shutdown and drop
//! request cancellation and block while joining the worker; call them outside
//! model guards.
//!
//! The older `spawn_mcp_background` and
//! `spawn_mcp_background_with_watch_config` wrappers are detached and return
//! `()`. Both block for readiness on Stdio and HTTP: HTTP signals after bind,
//! while Stdio signals before serving. Startup or readiness-channel failure
//! prints to stderr and exits with status 1; readiness does not guarantee
//! protocol initialization. Failure to create the OS thread can panic on the
//! caller, while runtime construction can panic in the worker and close
//! readiness. Watcher startup failure is logged and serving continues; watcher
//! events apply save deltas. The default wrapper uses a 500 ms debounce, while
//! the explicit wrapper forwards `Some(config)` unchanged and `None` disables
//! watching.
//! `run_headless` and `run_headless_with_watch_config` also return `()` and
//! block while serving on the caller thread. They print serve errors to stderr
//! and return; they do not use the background readiness exit path. Watcher
//! startup failure is logged and serving continues. Their runtime construction
//! uses `expect`, and entering the blocking runtime from an existing Tokio
//! runtime can panic. The default wrapper uses a 500 ms debounce; the explicit
//! wrapper forwards `Some(config)` unchanged and `None` disables watching.
//! These watcher compatibility paths apply save deltas and do not promise a
//! full-state reload or cache write.
//!
//! In contrast, `run_headless_with_updates` observes updates already applied by
//! the application and does not start a watcher, mutate the model, or write
//! cache. It drains observer events every 100 ms. Every event invalidates player
//! location; new systems, new planets, or changed names invalidate galaxy
//! statistics; new or modified bases invalidate bases. There is no replay,
//! event history, per-event snapshot, or bounded-queue guarantee, and shutdown
//! may drop queued events.
//!
//! Stdio is intended for headless use to avoid mixing protocol and REPL output.
//! The HTTP `/mcp-info` document is static metadata, not a live listener address
//! or health probe.

pub mod config;
pub mod resources;
pub mod save_scope;
pub mod tools;
pub use save_scope::SaveScopeContext;

#[cfg(feature = "http")]
use std::future::Future;
#[cfg(feature = "http")]
use std::io::Write;
#[cfg(feature = "http")]
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread;
#[cfg(feature = "http")]
use std::thread::JoinHandle;
use std::time::Duration;

use fabryk_mcp::{
    CompositeRegistry, DiscoverableRegistry, FabrykMcpServer, HealthTools, Notifier,
    ServerGuidance, ServiceHandle, ServiceState, ToolMeta, ToolRegistry,
};
use tokio::sync::RwLock;

use nms_core::SaveUpdate;
use nms_graph::GalaxyModel;

/// Dynamically routed active model used by the native REPL session.
///
/// Each operation captures one model generation. Existing fixed-scope
/// constructors remain available for callers that do not switch saves.
#[derive(Clone)]
pub struct ActiveModel {
    current: std::sync::Arc<std::sync::RwLock<ActiveModelState>>,
    revisions: tokio::sync::watch::Sender<u64>,
}

struct ActiveModelState {
    model: std::sync::Arc<RwLock<GalaxyModel>>,
    generation: u64,
    active_replica_id: Option<String>,
    active_path: Option<std::path::PathBuf>,
}

/// One atomic snapshot of the currently published model and save identity.
#[derive(Clone)]
pub struct ActiveSaveSnapshot {
    /// Model belonging to this published generation.
    pub model: std::sync::Arc<RwLock<GalaxyModel>>,
    /// Registered replica identity, when the active source is registered.
    pub replica_id: Option<String>,
    /// Physical source used only for internal inventory identity comparison.
    pub path: Option<std::path::PathBuf>,
    /// Generation from which the model and identity were captured.
    pub generation: u64,
}

/// Coordinator event tagged with the model generation that applied it.
#[derive(Debug, Clone)]
pub struct RoutedAppliedSaveUpdate {
    /// Model generation captured when this event was forwarded.
    pub generation: u64,
    /// The applied save observation.
    pub update: AppliedSaveUpdate,
}

#[cfg(test)]
mod active_model_tests {
    use super::ActiveModel;
    use nms_graph::GalaxyModel;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    #[test]
    fn test_active_model_replacement_advances_one_captured_generation() {
        let first = Arc::new(RwLock::new(GalaxyModel::new()));
        let route = ActiveModel::new(Arc::clone(&first));
        let in_flight = route.current();
        assert!(Arc::ptr_eq(&in_flight, &first));
        assert_eq!(route.generation(), 0);

        let second = Arc::new(RwLock::new(GalaxyModel::new()));
        route.replace(Arc::clone(&second));
        let next_read = route.current();
        assert!(Arc::ptr_eq(&next_read, &second));
        assert!(Arc::ptr_eq(&in_flight, &first));
        assert_eq!(route.generation(), 1);
    }

    #[test]
    fn test_queued_old_generation_event_is_rejected_after_replacement() {
        let route = ActiveModel::new(Arc::new(RwLock::new(GalaxyModel::new())));
        let old_generation = route.generation();
        let (sender, receiver) = std::sync::mpsc::channel();
        sender
            .send(super::RoutedAppliedSaveUpdate {
                generation: old_generation,
                update: super::AppliedSaveUpdate {
                    update: nms_core::SaveUpdate {
                        delta: nms_core::SaveDelta::empty(),
                        player_state: nms_core::PlayerState::new(
                            nms_core::GalacticAddress::new(0, 0, 0, 0, 0, 0),
                            0,
                            None,
                            None,
                            0,
                            0,
                            0,
                        ),
                        save_version: 0,
                    },
                    names_changed: false,
                    notifications: Vec::new(),
                },
            })
            .expect("queue old generation event");
        route.replace(Arc::new(RwLock::new(GalaxyModel::new())));
        let queued = receiver.recv().expect("read queued old event");
        assert_ne!(queued.generation, route.generation());
    }
}

#[cfg(test)]
mod notification_generation_tests {
    use super::{ActiveModel, UpdateNotification, emit_for_generation};
    use nms_graph::GalaxyModel;
    use std::sync::{Arc, Mutex};
    use tokio::sync::{RwLock, oneshot};

    #[tokio::test]
    async fn test_route_replacement_cancels_in_flight_old_notification_before_next_send() {
        let route = ActiveModel::new(Arc::new(RwLock::new(GalaxyModel::new())));
        let old_generation = route.generation();
        let mut revisions = route.subscribe_revisions();
        let (started_tx, started_rx) = oneshot::channel();
        let (release_tx, release_rx) = oneshot::channel();
        let started_tx = Arc::new(Mutex::new(Some(started_tx)));
        let release_rx = Arc::new(Mutex::new(Some(release_rx)));
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let task_recorded = Arc::clone(&recorded);
        let task_started = Arc::clone(&started_tx);
        let task_release = Arc::clone(&release_rx);
        let old_task = tokio::spawn(async move {
            emit_for_generation(
                &mut revisions,
                old_generation,
                vec![
                    UpdateNotification::Resource("nms://old/in-flight"),
                    UpdateNotification::Resource("nms://old/after"),
                ],
                move |notification| {
                    let started = task_started.lock().unwrap().take();
                    let release = task_release.lock().unwrap().take();
                    let recorded = Arc::clone(&task_recorded);
                    async move {
                        if let Some(started) = started {
                            let _ = started.send(());
                        }
                        if let Some(release) = release {
                            let _ = release.await;
                        }
                        recorded.lock().unwrap().push(notification);
                    }
                },
            )
            .await
        });

        started_rx.await.expect("old notification entered its send");
        route.replace(Arc::new(RwLock::new(GalaxyModel::new())));
        let _ = release_tx.send(());
        assert!(!old_task.await.unwrap(), "old generation was cancelled");
        assert!(recorded.lock().unwrap().is_empty());

        let new_generation = route.generation();
        let mut new_revisions = route.subscribe_revisions();
        let new_recorded = Arc::clone(&recorded);
        assert!(
            emit_for_generation(
                &mut new_revisions,
                new_generation,
                vec![UpdateNotification::Resource("nms://new/current")],
                move |notification| {
                    let recorded = Arc::clone(&new_recorded);
                    async move { recorded.lock().unwrap().push(notification) }
                },
            )
            .await
        );
        assert_eq!(
            *recorded.lock().unwrap(),
            vec![UpdateNotification::Resource("nms://new/current")]
        );
    }
}

impl ActiveModel {
    /// Create a route initially pointing at `model`.
    pub fn new(model: std::sync::Arc<RwLock<GalaxyModel>>) -> Self {
        let (revisions, _) = tokio::sync::watch::channel(0);
        Self {
            current: std::sync::Arc::new(std::sync::RwLock::new(ActiveModelState {
                model,
                generation: 0,
                active_replica_id: None,
                active_path: None,
            })),
            revisions,
        }
    }

    /// Set the registered identity for the initially loaded generation.
    pub fn with_replica_id(self, replica_id: Option<String>) -> Self {
        self.with_selection(replica_id, None)
    }

    /// Set the registered identity and physical source for the initial generation.
    pub fn with_selection(
        self,
        replica_id: Option<String>,
        path: Option<std::path::PathBuf>,
    ) -> Self {
        if let Ok(mut current) = self.current.write() {
            current.active_replica_id = replica_id;
            current.active_path = path;
        }
        self
    }

    /// Capture the current model generation for one query or resource read.
    pub fn current(&self) -> std::sync::Arc<RwLock<GalaxyModel>> {
        self.current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .model
            .clone()
    }

    /// Capture the current model and its registered replica identity together.
    pub fn capture(&self) -> (std::sync::Arc<RwLock<GalaxyModel>>, Option<String>) {
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (current.model.clone(), current.active_replica_id.clone())
    }

    /// Capture the model, generation, and active physical source atomically.
    pub fn capture_save(&self) -> ActiveSaveSnapshot {
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        ActiveSaveSnapshot {
            model: current.model.clone(),
            replica_id: current.active_replica_id.clone(),
            path: current.active_path.clone(),
            generation: current.generation,
        }
    }

    /// Publish a prepared model generation in one short synchronous critical section.
    pub fn replace(&self, model: std::sync::Arc<RwLock<GalaxyModel>>) {
        self.replace_with_replica_id(model, None);
    }

    /// Publish a model and its active replica identity as one generation.
    pub fn replace_with_replica_id(
        &self,
        model: std::sync::Arc<RwLock<GalaxyModel>>,
        replica_id: Option<String>,
    ) {
        self.replace_with_selection(model, replica_id, None);
    }

    /// Publish a model and its active registered/physical identity together.
    pub fn replace_with_selection(
        &self,
        model: std::sync::Arc<RwLock<GalaxyModel>>,
        replica_id: Option<String>,
        path: Option<std::path::PathBuf>,
    ) {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        current.model = model;
        current.active_replica_id = replica_id;
        current.active_path = path;
        current.generation = current.generation.wrapping_add(1);
        let generation = current.generation;
        self.revisions.send_replace(generation);
    }

    /// Return the current routed model generation number.
    pub fn generation(&self) -> u64 {
        self.current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .generation
    }

    fn subscribe_revisions(&self) -> tokio::sync::watch::Receiver<u64> {
        self.revisions.subscribe()
    }
}

/// One parsed update after the coordinator applied it to the shared model.
///
/// The event is published after the model update and the optional best-effort
/// cache-write attempt. It is not a cache-success receipt, a complete model
/// snapshot, or a record of the explicit discovery-name map. Fields are public
/// and this value can also be constructed independently of a coordinator.
#[derive(Debug, Clone)]
pub struct AppliedSaveUpdate {
    /// Complete player state, additive delta, and source version from one parse.
    ///
    /// The value pairs the supported player snapshot with the additive atlas
    /// delta observed by that same checked parse.
    pub update: SaveUpdate,
    /// Whether applying the observation changed a name on an existing entity.
    ///
    /// This can be `true` when `update.delta` is empty. A removed name-map
    /// entry alone does not clear a model name.
    pub names_changed: bool,
    /// Pre-apply movement and discovery notes in formatter order.
    ///
    /// The receiver preserves these strings literally; this field does not
    /// contain cache status or validate how the strings were produced.
    pub notifications: Vec<String>,
}

use resources::{BASES_URI, GALAXY_STATS_URI, NmsResources, PLAYER_LOCATION_URI};
use tools::NmsTools;

/// Transport used by the MCP server.
///
/// Stdio is available in every build. HTTP and the owned HTTP background API
/// require the `http` feature. Constructing this value does not start serving.
///
pub enum Transport {
    /// Serve MCP over standard input and output; intended for headless use.
    Stdio,
    /// Serve streamable HTTP at the requested socket address.
    #[cfg(feature = "http")]
    Http(
        /// Requested bind address; port 0 lets the operating system choose a port.
        SocketAddr,
    ),
}

/// Failure while starting or stopping an owned background MCP HTTP server.
///
/// Startup errors are returned before the readiness call succeeds. Errors
/// observed after readiness are written to stderr; explicit shutdown reports
/// worker panics.
///
/// # Examples
///
/// ```
/// use std::error::Error as _;
/// use nms_mcp::McpBackgroundError;
///
/// let error = McpBackgroundError::Runtime(std::io::Error::other("example"));
/// assert!(error.source().is_some());
/// assert!(McpBackgroundError::ReadinessClosed.source().is_none());
/// ```
///
/// `Spawn`, `Runtime`, `Bind`, and `LocalAddress` retain their underlying I/O
/// errors as sources. `ReadinessClosed` means the worker ended before reporting
/// startup. `WorkerPanicked` reports a panic found while joining it. Serve
/// errors after readiness are written to stderr by the worker.
///
#[cfg(feature = "http")]
#[derive(Debug)]
pub enum McpBackgroundError {
    /// The worker operating-system thread could not be created.
    Spawn(
        /// The operating-system thread creation error.
        std::io::Error,
    ),
    /// The worker could not construct its Tokio runtime.
    Runtime(
        /// The Tokio runtime construction error.
        std::io::Error,
    ),
    /// The requested listener address could not bind.
    Bind {
        /// Address the caller requested.
        address: SocketAddr,
        /// Error returned by the operating system.
        source: std::io::Error,
    },
    /// The listener bound, but its actual local address could not be read.
    LocalAddress {
        /// Address the caller requested.
        address: SocketAddr,
        /// Error returned while reading the actual bound address.
        source: std::io::Error,
    },
    /// The worker exited before sending its startup result.
    ReadinessClosed,
    /// The worker thread panicked while being joined.
    WorkerPanicked,
}

#[cfg(feature = "http")]
impl std::fmt::Display for McpBackgroundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(error) => write!(f, "could not spawn MCP worker: {error}"),
            Self::Runtime(error) => write!(f, "MCP runtime failed: {error}"),
            Self::Bind { address, source } => write!(f, "bind {address} failed: {source}"),
            Self::LocalAddress { address, source } => {
                write!(f, "could not read bound address for {address}: {source}")
            }
            Self::ReadinessClosed => write!(f, "MCP worker closed readiness before binding"),
            Self::WorkerPanicked => write!(f, "MCP worker panicked"),
        }
    }
}

#[cfg(feature = "http")]
impl std::error::Error for McpBackgroundError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn(error) => Some(error),
            Self::Runtime(error) => Some(error),
            Self::Bind { source, .. } | Self::LocalAddress { source, .. } => Some(source),
            Self::ReadinessClosed | Self::WorkerPanicked => None,
        }
    }
}

/// Owns an HTTP server worker and its stop signal.
///
/// Available with the `http` feature. The handle is returned only after the
/// listener binds, with the actual address (including an OS-selected port for
/// requested port 0). [`Self::shutdown`] requests stop, cancels active requests
/// and SSE streams, and blocks while joining. There is no fixed shutdown
/// deadline or universal I/O cancellation guarantee. Dropping the handle also
/// requests stop and joins, writing join errors to stderr. Call shutdown/drop
/// outside model guards.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use nms_mcp::{spawn_mcp_background_with_updates, McpBackgroundError};
/// use nms_graph::GalaxyModel;
/// use tokio::sync::RwLock;
///
/// # fn example() -> Result<(), McpBackgroundError> {
/// let model = Arc::new(RwLock::new(GalaxyModel::new()));
/// let address = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
/// let (_sender, updates) = std::sync::mpsc::channel();
/// let handle = spawn_mcp_background_with_updates(model, address, Some(updates))?;
/// println!("listening at {}", handle.local_addr());
/// handle.shutdown()?;
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "http")]
#[must_use = "dropping the handle stops and joins the MCP worker; call shutdown to observe failures"]
pub struct McpBackgroundHandle {
    address: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    worker: Option<JoinHandle<()>>,
}

#[cfg(feature = "http")]
impl std::fmt::Debug for McpBackgroundHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpBackgroundHandle")
            .field("address", &self.address)
            .field("running", &self.worker.is_some())
            .finish()
    }
}

#[cfg(feature = "http")]
impl McpBackgroundHandle {
    /// Return the actual local socket address selected by the listener.
    ///
    /// Port 0 in the requested address is replaced by the operating-system
    /// selected port. See [`spawn_mcp_background_with_updates`] for startup.
    ///
    pub fn local_addr(&self) -> SocketAddr {
        self.address
    }

    /// Request cancellation and join the worker thread.
    ///
    /// This blocking operation cancels active requests and SSE streams. Call
    /// it outside application model guards.
    ///
    /// # Examples
    ///
    /// See [`spawn_mcp_background_with_updates`] for creating the owner and
    /// explicitly shutting it down.
    ///
    /// # Errors
    ///
    /// Returns [`McpBackgroundError::WorkerPanicked`] if joining finds a worker
    /// panic. Startup failures are returned by
    /// [`spawn_mcp_background_with_updates`]; post-ready serve errors are
    /// written to stderr by the worker.
    ///
    pub fn shutdown(mut self) -> Result<(), McpBackgroundError> {
        self.stop_worker();
        self.join_worker()
    }

    fn stop_worker(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }

    fn join_worker(&mut self) -> Result<(), McpBackgroundError> {
        match self.worker.take() {
            Some(worker) => worker
                .join()
                .map_err(|_| McpBackgroundError::WorkerPanicked),
            None => Ok(()),
        }
    }
}

#[cfg(feature = "http")]
impl Drop for McpBackgroundHandle {
    fn drop(&mut self) {
        self.stop_worker();
        if let Err(error) = self.join_worker() {
            let _ = writeln!(
                std::io::stderr().lock(),
                "MCP background worker failed during drop: {error}"
            );
        }
    }
}

#[derive(Default)]
enum ServerControl {
    #[default]
    Unmanaged,
    #[cfg(feature = "http")]
    Owned {
        ready: Option<std::sync::mpsc::SyncSender<Result<SocketAddr, McpBackgroundError>>>,
        stop: tokio::sync::oneshot::Receiver<()>,
    },
}

#[cfg(feature = "http")]
impl ServerControl {
    fn signal_ready(&mut self, address: SocketAddr) {
        if let Self::Owned { ready, .. } = self
            && let Some(ready) = ready.take()
        {
            let _ = ready.send(Ok(address));
        }
    }

    fn signal_error(&mut self, error: McpBackgroundError) {
        if let Self::Owned { ready, .. } = self
            && let Some(ready) = ready.take()
        {
            let _ = ready.send(Err(error));
        }
    }
}

/// Start an owned HTTP observer for updates already applied by the application.
///
/// Available with the `http` feature. This starts a worker and Tokio runtime,
/// binds the requested address, and returns after readiness with the actual
/// address available from [`McpBackgroundHandle::local_addr`]. It observes the
/// supplied receiver; it does not watch or parse save files, mutate the model,
/// or write cache. The application coordinator remains the update producer.
///
/// The receiver is drained every 100 ms. Events have no replay, history,
/// per-event snapshot, flush deadline, or bounded-queue/backpressure guarantee;
/// shutdown drops queued events. Resource reads query the current model
/// independently, so notifications invalidate a resource without preserving an
/// event snapshot. Shutdown blocks while active requests/SSE streams are
/// cancelled and the worker is joined. Call it outside model guards.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use nms_mcp::{spawn_mcp_background_with_updates, McpBackgroundError};
/// use nms_graph::GalaxyModel;
/// use tokio::sync::RwLock;
/// # fn example() -> Result<(), McpBackgroundError> {
/// let model = Arc::new(RwLock::new(GalaxyModel::new()));
/// let address = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
/// let (_sender, updates) = std::sync::mpsc::channel();
/// let owner = spawn_mcp_background_with_updates(model, address, Some(updates))?;
/// println!("listening at {}", owner.local_addr());
/// owner.shutdown()?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
/// Returns [`McpBackgroundError::Spawn`], [`McpBackgroundError::Runtime`],
/// [`McpBackgroundError::Bind`], [`McpBackgroundError::LocalAddress`], or
/// [`McpBackgroundError::ReadinessClosed`] for startup failure, and
/// [`McpBackgroundError::WorkerPanicked`] if joining finds a panic. I/O-backed
/// variants retain their source. Serve errors after readiness are written to
/// stderr by the worker.
///
#[cfg(feature = "http")]
pub fn spawn_mcp_background_with_updates(
    model: Arc<RwLock<GalaxyModel>>,
    address: SocketAddr,
    updates: Option<Receiver<AppliedSaveUpdate>>,
) -> Result<McpBackgroundHandle, McpBackgroundError> {
    spawn_mcp_background_with_active_model_updates(ActiveModel::new(model), address, updates)
}

/// Start HTTP serving against a model route that can publish prepared save generations.
#[cfg(feature = "http")]
pub fn spawn_mcp_background_with_active_model_updates(
    model: ActiveModel,
    address: SocketAddr,
    updates: Option<Receiver<AppliedSaveUpdate>>,
) -> Result<McpBackgroundHandle, McpBackgroundError> {
    spawn_mcp_background_with_event_updates(model, address, updates, None, None)
}

/// Start HTTP serving with generation-tagged coordinator events.
#[cfg(feature = "http")]
pub fn spawn_mcp_background_with_routed_updates(
    model: ActiveModel,
    address: SocketAddr,
    updates: Option<Receiver<RoutedAppliedSaveUpdate>>,
) -> Result<McpBackgroundHandle, McpBackgroundError> {
    spawn_mcp_background_with_event_updates(model, address, None, updates, None)
}

/// Start HTTP serving with request-local registered save scopes.
#[cfg(feature = "http")]
pub fn spawn_mcp_background_with_routed_updates_and_save_scope(
    model: ActiveModel,
    address: SocketAddr,
    updates: Option<Receiver<RoutedAppliedSaveUpdate>>,
    save_scope: SaveScopeContext,
) -> Result<McpBackgroundHandle, McpBackgroundError> {
    spawn_mcp_background_with_event_updates(model, address, None, updates, Some(save_scope))
}

#[cfg(feature = "http")]
fn spawn_mcp_background_with_event_updates(
    model: ActiveModel,
    address: SocketAddr,
    updates: Option<Receiver<AppliedSaveUpdate>>,
    routed_updates: Option<Receiver<RoutedAppliedSaveUpdate>>,
    save_scope: Option<SaveScopeContext>,
) -> Result<McpBackgroundHandle, McpBackgroundError> {
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
    let service = ServiceHandle::new("mcp-http");
    let worker = thread::Builder::new()
        .name("nms-mcp-http".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = ready_tx.send(Err(McpBackgroundError::Runtime(error)));
                    return;
                }
            };
            runtime.block_on(async move {
                let control = ServerControl::Owned {
                    ready: Some(ready_tx),
                    stop: stop_rx,
                };
                if let Err(error) = run_mcp_server(
                    model,
                    Transport::Http(address),
                    None,
                    McpUpdateReceivers {
                        legacy: updates,
                        routed: routed_updates,
                    },
                    McpRunOptions {
                        ready_tx: None,
                        control,
                        service_handle: service,
                        save_scope,
                    },
                )
                .await
                {
                    let _ = writeln!(std::io::stderr().lock(), "MCP server error: {error}");
                }
            })
        })
        .map_err(McpBackgroundError::Spawn)?;

    match ready_rx.recv() {
        Ok(Ok(bound_address)) => Ok(McpBackgroundHandle {
            address: bound_address,
            stop: Some(stop_tx),
            worker: Some(worker),
        }),
        Ok(Err(error)) => {
            worker
                .join()
                .map_err(|_| McpBackgroundError::WorkerPanicked)?;
            Err(error)
        }
        Err(_) => {
            worker
                .join()
                .map_err(|_| McpBackgroundError::WorkerPanicked)?;
            Err(McpBackgroundError::ReadinessClosed)
        }
    }
}

/// Start the MCP server on a background thread with its own tokio runtime.
///
/// The server shares the given model with the REPL. HTTP serves concurrently;
/// stdio is intended for headless use. This detached compatibility wrapper
/// returns `()` and uses a 500 ms watcher debounce when `save_path` is `Some`.
/// Watcher startup failure is logged and serving continues; watcher deltas are
/// applied to the model. Both Stdio and HTTP calls wait for readiness; HTTP
/// signals after bind, while Stdio signals before serving. Startup or
/// readiness-channel failure prints to stderr and exits with status 1; this
/// does not guarantee protocol initialization. Use
/// [`spawn_mcp_background_with_watch_config`] for explicit watcher settings.
///
/// # Panics
///
/// May panic on the caller if the operating-system worker thread cannot be created.
/// Runtime construction can panic in the worker; a closed readiness channel then
/// causes the waiting caller to exit with status 1.
pub fn spawn_mcp_background(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    save_path: Option<std::path::PathBuf>,
) {
    spawn_mcp_background_with_watch_config(model, transport, default_watch_config(save_path));
}

/// Start the MCP server on a background thread with an explicit watcher setting.
///
/// This detached compatibility wrapper returns `()`; `Some(config)` is
/// forwarded unchanged to the save watcher, whose handle remains alive while
/// serving, and `None` disables file watching. Watcher startup failure is
/// logged and serving continues. Watcher events apply save deltas. Both Stdio
/// and HTTP calls wait for readiness; HTTP signals after bind, while Stdio
/// signals before serving. Startup or readiness-channel failure prints to
/// stderr and exits with status 1; this does not guarantee protocol
/// initialization. No full-state reload or cache write is promised.
///
/// # Panics
///
/// May panic on the caller if the operating-system worker thread cannot be created.
/// Runtime construction can panic in the worker; a closed readiness channel then
/// causes the waiting caller to exit with status 1.
pub fn spawn_mcp_background_with_watch_config(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    watch_config: Option<nms_watch::WatchConfig>,
) {
    let mcp_service = ServiceHandle::new("mcp-http");
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);

    let service_for_thread = mcp_service.clone();
    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let watcher = start_watcher(watch_config);

            if let Err(e) = run_mcp_server(
                ActiveModel::new(model),
                transport,
                watcher,
                McpUpdateReceivers::default(),
                McpRunOptions {
                    ready_tx: Some(ready_tx),
                    control: ServerControl::Unmanaged,
                    service_handle: service_for_thread,
                    save_scope: None,
                },
            )
            .await
            {
                log::error!("MCP server error: {e}");
            }
        });
    });

    // Block until the server signals it is ready (or failed to bind)
    match ready_rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            eprintln!("MCP server failed to start: {e}");
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("MCP server thread exited before signalling readiness");
            std::process::exit(1);
        }
    }
}

/// Run the MCP server in headless mode with a default-debounce watcher.
///
/// This wrapper blocks on the caller thread and returns `()` after serving.
/// It uses a 500 ms watcher debounce when `save_path` is `Some`; watcher
/// startup failure is logged and serving continues. Watcher deltas are applied
/// to the model. Serve errors are printed to stderr and the function returns;
/// it does not use the background readiness exit path. Use
/// [`run_headless_with_watch_config`] for explicit watcher settings. No
/// full-state reload or cache write is promised.
///
/// # Panics
///
/// Runtime construction through `expect` can panic. Entering this blocking
/// runtime from an existing Tokio runtime can also panic.
pub fn run_headless(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    save_path: Option<std::path::PathBuf>,
) {
    run_headless_with_watch_config(model, transport, default_watch_config(save_path));
}

/// Run the MCP server in headless mode with an explicit watcher setting.
///
/// This compatibility API returns `()` and blocks while serving on the caller
/// thread. `Some(config)` is forwarded unchanged and its watcher handle remains
/// alive while serving; `None` disables watching. Watcher startup failure is
/// logged and serving continues. Watcher events apply save deltas. Serve errors
/// are printed to stderr and the function returns; HTTP bind/readiness failure
/// follows this same serving-error path and does not exit the process. No
/// full-state reload or cache write is promised.
///
/// # Panics
///
/// Runtime construction through `expect` can panic. Entering this blocking
/// runtime from an existing Tokio runtime can also panic.
pub fn run_headless_with_watch_config(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    watch_config: Option<nms_watch::WatchConfig>,
) {
    let mcp_service = ServiceHandle::new("mcp");
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async {
        let watcher = start_watcher(watch_config);

        if let Err(e) = run_mcp_server(
            ActiveModel::new(model),
            transport,
            watcher,
            McpUpdateReceivers::default(),
            McpRunOptions {
                ready_tx: None,
                control: ServerControl::Unmanaged,
                service_handle: mcp_service,
                save_scope: None,
            },
        )
        .await
        {
            eprintln!("MCP server error: {e}");
        }
    });
}

/// Run headless MCP using updates already applied by the application owner.
///
/// This observer never starts a watcher, parses saves, mutates the model, or
/// writes cache. It drains the receiver every 100 ms; every applied event
/// invalidates player location, new systems or planets and changed names
/// invalidate galaxy statistics, and new or modified bases invalidate bases.
/// There is no replay or per-event snapshot, and queued events can be dropped on
/// shutdown. This API returns `()` and blocks on this thread. Runtime
/// construction errors are printed to stderr and return without serving; serve
/// errors are printed to stderr and return.
///
/// # Panics
///
/// Entering this blocking runtime from an existing Tokio runtime can panic.
pub fn run_headless_with_updates(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    updates: Option<Receiver<AppliedSaveUpdate>>,
) {
    run_headless_with_updates_inner(model, transport, updates, None, None, None);
}

/// Run headless MCP with shared inventory scope and the loaded active replica.
pub fn run_headless_with_updates_and_save_scope(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    updates: Option<Receiver<AppliedSaveUpdate>>,
    save_scope: SaveScopeContext,
    active_replica_id: Option<String>,
    active_path: Option<std::path::PathBuf>,
) {
    run_headless_with_updates_inner(
        model,
        transport,
        updates,
        Some(save_scope),
        active_replica_id,
        active_path,
    );
}

fn run_headless_with_updates_inner(
    model: Arc<RwLock<GalaxyModel>>,
    transport: Transport,
    updates: Option<Receiver<AppliedSaveUpdate>>,
    save_scope: Option<SaveScopeContext>,
    active_replica_id: Option<String>,
    active_path: Option<std::path::PathBuf>,
) {
    let service = ServiceHandle::new("mcp");
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("MCP runtime initialization error: {error}");
            return;
        }
    };
    runtime.block_on(async {
        if let Err(error) = run_mcp_server(
            ActiveModel::new(model).with_selection(active_replica_id, active_path),
            transport,
            None,
            McpUpdateReceivers {
                legacy: updates,
                routed: None,
            },
            McpRunOptions {
                ready_tx: None,
                control: ServerControl::Unmanaged,
                service_handle: service,
                save_scope,
            },
        )
        .await
        {
            eprintln!("MCP server error: {error}");
        }
    });
}

fn default_watch_config(save_path: Option<std::path::PathBuf>) -> Option<nms_watch::WatchConfig> {
    save_path.map(|save_path| nms_watch::WatchConfig {
        save_path,
        ..Default::default()
    })
}

/// Start the watcher with the caller's exact configuration, if enabled.
///
/// Returns the owned watcher handle if watching started successfully.
fn start_watcher(watch_config: Option<nms_watch::WatchConfig>) -> Option<nms_watch::WatchHandle> {
    let watch_config = watch_config?;
    let path = watch_config.save_path.clone();
    match nms_watch::start_watching(watch_config) {
        Ok(handle) => {
            log::info!("File watcher started for {}", path.display());
            Some(handle)
        }
        Err(e) => {
            log::warn!("File watcher failed to start: {e}");
            None
        }
    }
}

/// Run the MCP server (async, expects to be called from a tokio runtime).
///
/// If a watcher receiver is provided, starts a background task that applies
/// deltas to the model and pushes notifications to connected MCP clients.
///
/// When `ready_tx` is provided (REPL mode), the sender is signalled once
/// the HTTP listener is bound so the caller can unblock. The `service_handle`
/// tracks startup state via fabryk-core's service lifecycle.
struct McpRunOptions {
    ready_tx: Option<std::sync::mpsc::SyncSender<Result<(), String>>>,
    control: ServerControl,
    service_handle: ServiceHandle,
    save_scope: Option<SaveScopeContext>,
}

async fn run_mcp_server(
    model: ActiveModel,
    transport: Transport,
    mut watcher: Option<nms_watch::WatchHandle>,
    updates: McpUpdateReceivers,
    options: McpRunOptions,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let McpRunOptions {
        ready_tx,
        control,
        service_handle,
        save_scope,
    } = options;
    #[cfg(feature = "http")]
    let mut control = control;
    #[cfg(not(feature = "http"))]
    let _ = control;
    service_handle.set_state(ServiceState::Starting);

    let nms_tools = if let Some(save_scope) = save_scope {
        NmsTools::with_active_model_and_save_scope(model.clone(), save_scope)
    } else {
        NmsTools::with_active_model(model.clone())
    };
    let tool_count = nms_tools.tool_count() + 1; // +1 for health
    let health = HealthTools::new("nms-copilot", env!("CARGO_PKG_VERSION"), tool_count);

    let composite = CompositeRegistry::new().add(nms_tools).add(health);
    let guidance = build_guidance();
    let nms_resources = NmsResources::with_active_model(model.clone());
    let discoverable = DiscoverableRegistry::from_guidance(composite, &guidance);

    let server = FabrykMcpServer::new(discoverable)
        .with_name("nms-copilot")
        .with_version(env!("CARGO_PKG_VERSION"))
        .with_guidance(&guidance)
        .with_resources(nms_resources)
        .with_service(service_handle.clone());

    // Extract notifier before serving (serve consumes the server)
    let notifier = server.notifier();
    let mut revisions = model.subscribe_revisions();

    // Move only the receiver into the existing delta bridge. Keep the
    // WatchHandle here so its debouncer remains alive for the serving scope.
    let watcher_rx = watcher
        .as_mut()
        .map(|handle| std::mem::replace(&mut handle.receiver, std::sync::mpsc::channel().1));
    let mut delta_task = DeltaTaskGuard::default();
    let notifier_for_switches = notifier.clone();
    delta_task.2 = Some(tokio::spawn(async move {
        while revisions.changed().await.is_ok() {
            notifier_for_switches
                .resource_updated(PLAYER_LOCATION_URI)
                .await;
            notifier_for_switches
                .resource_updated(GALAXY_STATS_URI)
                .await;
            notifier_for_switches.resource_updated(BASES_URI).await;
        }
    }));
    if let Some(receiver) = watcher_rx {
        let model_for_watcher = model.current();
        let notifier_for_watcher = notifier.clone();
        delta_task.0 = Some(tokio::spawn(async move {
            apply_deltas_loop(receiver, model_for_watcher, notifier_for_watcher).await;
        }));
    }
    if let Some(receiver) = updates.legacy {
        let notifier_for_updates = notifier.clone();
        delta_task.1 = Some(tokio::spawn(async move {
            observe_applied_updates(receiver, notifier_for_updates).await;
        }));
    }
    if let Some(receiver) = updates.routed {
        let model_for_updates = model.clone();
        let notifier_for_updates = notifier.clone();
        delta_task.3 = Some(tokio::spawn(async move {
            observe_routed_updates(receiver, notifier_for_updates, model_for_updates).await;
        }));
    }

    let serve_result: Result<(), Box<dyn std::error::Error + Send + Sync>> = match transport {
        Transport::Stdio => {
            service_handle.set_state(ServiceState::Ready);
            if let Some(tx) = ready_tx {
                let _ = tx.send(Ok(()));
            }
            server.serve_stdio().await.map_err(Into::into)
        }
        #[cfg(feature = "http")]
        Transport::Http(addr) => {
            // Build the HTTP service and bind the listener ourselves so we
            // can signal readiness before entering the serve loop.
            let service = server.into_http_service();
            let router = fabryk_mcp::axum::Router::new()
                .route("/mcp-info", fabryk_mcp::axum::routing::get(mcp_info))
                .merge(fabryk_mcp::health_router(vec![service_handle.clone()]))
                .nest_service("/mcp", service);

            let listener = match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => l,
                Err(e) => {
                    let msg = format!("bind {addr} failed: {e}");
                    service_handle.set_state(ServiceState::Failed(msg.clone()));
                    if let Some(tx) = ready_tx {
                        let _ = tx.send(Err(msg.clone()));
                    }
                    control.signal_error(McpBackgroundError::Bind {
                        address: addr,
                        source: e,
                    });
                    drop(watcher);
                    delta_task.abort_and_join().await;
                    return Err(msg.into());
                }
            };

            let bound_address = match listener.local_addr() {
                Ok(address) => address,
                Err(error) => {
                    let message = format!("local_addr for {addr} failed: {error}");
                    service_handle.set_state(ServiceState::Failed(message.clone()));
                    if let Some(tx) = ready_tx {
                        let _ = tx.send(Err(message.clone()));
                    }
                    control.signal_error(McpBackgroundError::LocalAddress {
                        address: addr,
                        source: error,
                    });
                    drop(watcher);
                    delta_task.abort_and_join().await;
                    return Err(message.into());
                }
            };

            // Bind succeeded — mark ready and unblock the caller
            service_handle.set_state(ServiceState::Ready);
            if let Some(tx) = ready_tx {
                let _ = tx.send(Ok(()));
            }
            control.signal_ready(bound_address);

            log::info!("NMS Copilot MCP server listening on http://{bound_address}");
            let serve =
                std::future::IntoFuture::into_future(fabryk_mcp::axum::serve(listener, router));
            tokio::pin!(serve);
            match &mut control {
                ServerControl::Owned { stop, .. } => {
                    tokio::select! {
                        result = &mut serve => result.map_err(Into::into),
                        _ = stop => Ok(()),
                    }
                }
                ServerControl::Unmanaged => serve.await.map_err(Into::into),
            }
        }
    };

    // Stop the producer before cancelling its async consumer. Early returns
    // above are covered by WatchHandle and DeltaTaskGuard drop semantics.
    drop(watcher);
    delta_task.abort_and_join().await;
    serve_result?;
    service_handle.set_state(ServiceState::Stopped);
    Ok(())
}

#[derive(Default)]
struct McpUpdateReceivers {
    legacy: Option<Receiver<AppliedSaveUpdate>>,
    routed: Option<Receiver<RoutedAppliedSaveUpdate>>,
}

/// Own the delta task so every early return cancels it instead of detaching it.
#[derive(Default)]
struct DeltaTaskGuard(
    Option<tokio::task::JoinHandle<()>>,
    Option<tokio::task::JoinHandle<()>>,
    Option<tokio::task::JoinHandle<()>>,
    Option<tokio::task::JoinHandle<()>>,
);

impl DeltaTaskGuard {
    async fn abort_and_join(mut self) {
        for task in [self.0.take(), self.1.take(), self.2.take(), self.3.take()]
            .into_iter()
            .flatten()
        {
            task.abort();
            let _ = task.await;
        }
    }
}

impl Drop for DeltaTaskGuard {
    fn drop(&mut self) {
        for task in [&self.0, &self.1, &self.2, &self.3].into_iter().flatten() {
            task.abort();
        }
    }
}

#[cfg(feature = "http")]
async fn mcp_info() -> fabryk_mcp::axum::Json<serde_json::Value> {
    fabryk_mcp::axum::Json(mcp_info_json())
}

/// Return static advertised metadata for the streamable-HTTP endpoint.
///
/// This document reports endpoint paths and a fixed curl template, not the
/// active listener address or live health state.
///
/// # Examples
///
/// ```
/// let info = nms_mcp::mcp_info_json();
/// assert_eq!(info["transport"], "streamable-http");
/// assert_eq!(info["endpoints"]["mcp"], "/mcp");
/// assert_eq!(info["endpoints"]["health"], "/health");
/// assert_eq!(info["endpoints"]["info"], "/mcp-info");
/// assert_eq!(info["session_header"], "Mcp-Session-Id");
/// ```
///
#[cfg(feature = "http")]
pub fn mcp_info_json() -> serde_json::Value {
    serde_json::json!({
        "name": "nms-copilot",
        "version": env!("CARGO_PKG_VERSION"),
        "transport": "streamable-http",
        "stateful": true,
        "endpoints": {
            "mcp": "/mcp",
            "health": "/health",
            "info": "/mcp-info"
        },
        "session_header": "Mcp-Session-Id",
        "required_headers": {
            "post": {
                "accept": "application/json, text/event-stream",
                "content_type": "application/json"
            },
            "get": {
                "accept": "text/event-stream"
            }
        },
        "lifecycle": [
            "POST initialize without Mcp-Session-Id",
            "Capture Mcp-Session-Id from the initialize response header",
            "POST notifications/initialized with Mcp-Session-Id",
            "POST tools/list or tools/call with Mcp-Session-Id"
        ],
        "curl_example": "curl -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' --data '{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-03-26\",\"capabilities\":{},\"clientInfo\":{\"name\":\"probe\",\"version\":\"1.0\"}}}' http://127.0.0.1:5055/mcp"
    })
}

#[cfg(all(test, feature = "http"))]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_info_json_documents_streamable_http() {
        let info = mcp_info_json();

        assert_eq!(info["name"], "nms-copilot");
        assert_eq!(info["transport"], "streamable-http");
        assert_eq!(info["stateful"], true);
        assert_eq!(info["endpoints"]["mcp"], "/mcp");
        assert_eq!(info["endpoints"]["health"], "/health");
        assert_eq!(info["endpoints"]["info"], "/mcp-info");
        assert_eq!(info["session_header"], "Mcp-Session-Id");
        assert_eq!(
            info["required_headers"]["post"]["accept"],
            "application/json, text/event-stream"
        );
    }
}

/// Background loop: receive deltas from watcher, apply to model, notify clients.
async fn apply_deltas_loop(
    receiver: std::sync::mpsc::Receiver<nms_core::SaveDelta>,
    model: Arc<RwLock<GalaxyModel>>,
    notifier: Notifier,
) {
    // Bridge std::sync::mpsc to tokio::sync::mpsc
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    thread::spawn(move || {
        while let Ok(delta) = receiver.recv() {
            if tx.send(delta).is_err() {
                break;
            }
        }
    });

    while let Some(delta) = rx.recv().await {
        {
            let mut model = model.write().await;
            model.apply_delta(&delta);
        }

        // Notify connected MCP clients about changes
        if let Some(ref moved) = delta.player_moved {
            log::info!("Live update: player moved");
            notifier
                .log(
                    fabryk_mcp::model::LoggingLevel::Info,
                    "nms-copilot",
                    serde_json::json!({
                        "event": "player_moved",
                        "from": format!("{}", moved.from),
                        "to": format!("{}", moved.to),
                    }),
                )
                .await;
            notifier.resource_updated(PLAYER_LOCATION_URI).await;
        }

        if !delta.new_systems.is_empty() {
            let names: Vec<&str> = delta
                .new_systems
                .iter()
                .filter_map(|s| s.name.as_deref())
                .collect();
            log::info!("Live update: {} new system(s)", delta.new_systems.len());
            notifier
                .log(
                    fabryk_mcp::model::LoggingLevel::Info,
                    "nms-copilot",
                    serde_json::json!({
                        "event": "new_systems",
                        "count": delta.new_systems.len(),
                        "names": names,
                    }),
                )
                .await;
            notifier.resource_updated(GALAXY_STATS_URI).await;
        }

        if !delta.new_planets.is_empty() {
            log::info!("Live update: {} new planet(s)", delta.new_planets.len());
            notifier
                .log(
                    fabryk_mcp::model::LoggingLevel::Info,
                    "nms-copilot",
                    serde_json::json!({
                        "event": "new_planets",
                        "count": delta.new_planets.len(),
                    }),
                )
                .await;
            notifier.resource_updated(GALAXY_STATS_URI).await;
        }

        if !delta.new_bases.is_empty() {
            let names: Vec<&str> = delta.new_bases.iter().map(|b| b.name.as_str()).collect();
            log::info!("Live update: {} new base(s)", delta.new_bases.len());
            notifier
                .log(
                    fabryk_mcp::model::LoggingLevel::Info,
                    "nms-copilot",
                    serde_json::json!({
                        "event": "new_bases",
                        "count": delta.new_bases.len(),
                        "names": names,
                    }),
                )
                .await;
            notifier.resource_updated(BASES_URI).await;
        }

        if !delta.modified_bases.is_empty() {
            notifier.resource_updated(BASES_URI).await;
        }
    }
}

async fn observe_applied_updates(receiver: Receiver<AppliedSaveUpdate>, notifier: Notifier) {
    let mut interval = tokio::time::interval(Duration::from_millis(100));
    loop {
        interval.tick().await;
        loop {
            match receiver.try_recv() {
                Ok(event) => {
                    // Complete player state and source version can change even
                    // when the atlas delta is empty, so location is invalidated
                    // for every applied update.
                    notify_applied_update(&notifier, &event).await;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
            }
        }
    }
}

async fn observe_routed_updates(
    receiver: Receiver<RoutedAppliedSaveUpdate>,
    notifier: Notifier,
    model: ActiveModel,
) {
    let mut interval = tokio::time::interval(Duration::from_millis(100));
    let mut revisions = model.subscribe_revisions();
    loop {
        interval.tick().await;
        loop {
            match receiver.try_recv() {
                Ok(event) => {
                    if *revisions.borrow_and_update() != event.generation {
                        continue;
                    }
                    let notifications = routed_notifications(
                        &event.update.update.delta,
                        event.update.names_changed,
                    );
                    let notifier_for_emit = notifier.clone();
                    let _ = emit_for_generation(
                        &mut revisions,
                        event.generation,
                        notifications,
                        move |notification| {
                            let notifier = notifier_for_emit.clone();
                            async move { deliver_notification(&notifier, notification).await }
                        },
                    )
                    .await;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum UpdateNotification {
    Resource(&'static str),
    LocalInfo(String),
    Log {
        logger: &'static str,
        data: serde_json::Value,
    },
}

fn routed_notifications(
    delta: &nms_core::SaveDelta,
    names_changed: bool,
) -> Vec<UpdateNotification> {
    let mut notifications = vec![UpdateNotification::Resource(PLAYER_LOCATION_URI)];
    notifications.extend(delta_notifications(delta, names_changed));
    notifications
}

fn delta_notifications(
    delta: &nms_core::SaveDelta,
    names_changed: bool,
) -> Vec<UpdateNotification> {
    let mut notifications = Vec::new();
    if let Some(moved) = &delta.player_moved {
        notifications.push(UpdateNotification::LocalInfo(
            "Live update: player moved".to_owned(),
        ));
        notifications.push(UpdateNotification::Log {
            logger: "nms-copilot",
            data: serde_json::json!({
                "event": "player_moved",
                "from": format!("{}", moved.from),
                "to": format!("{}", moved.to),
            }),
        });
    }
    if !delta.new_systems.is_empty() {
        let names = delta
            .new_systems
            .iter()
            .filter_map(|system| system.name.clone())
            .collect::<Vec<_>>();
        notifications.push(UpdateNotification::LocalInfo(format!(
            "Live update: {} new system(s)",
            delta.new_systems.len()
        )));
        notifications.push(UpdateNotification::Log {
            logger: "nms-copilot",
            data: serde_json::json!({
                "event": "new_systems", "count": delta.new_systems.len(), "names": names
            }),
        });
    }
    if !delta.new_planets.is_empty() {
        notifications.push(UpdateNotification::LocalInfo(format!(
            "Live update: {} new planet(s)",
            delta.new_planets.len()
        )));
        notifications.push(UpdateNotification::Log {
            logger: "nms-copilot",
            data: serde_json::json!({
                "event": "new_planets", "count": delta.new_planets.len()
            }),
        });
    }
    if !delta.new_bases.is_empty() {
        let names = delta
            .new_bases
            .iter()
            .map(|base| base.name.clone())
            .collect::<Vec<_>>();
        notifications.push(UpdateNotification::LocalInfo(format!(
            "Live update: {} new base(s)",
            delta.new_bases.len()
        )));
        notifications.push(UpdateNotification::Log {
            logger: "nms-copilot",
            data: serde_json::json!({
                "event": "new_bases", "count": delta.new_bases.len(), "names": names
            }),
        });
    }
    if !delta.new_systems.is_empty() || !delta.new_planets.is_empty() || names_changed {
        notifications.push(UpdateNotification::Resource(GALAXY_STATS_URI));
    }
    if !delta.new_bases.is_empty() || !delta.modified_bases.is_empty() {
        notifications.push(UpdateNotification::Resource(BASES_URI));
    }
    notifications
}

async fn emit_for_generation<F, Fut>(
    revisions: &mut tokio::sync::watch::Receiver<u64>,
    generation: u64,
    notifications: Vec<UpdateNotification>,
    mut emit: F,
) -> bool
where
    F: FnMut(UpdateNotification) -> Fut,
    Fut: Future<Output = ()>,
{
    for notification in notifications {
        if *revisions.borrow() != generation {
            return false;
        }
        tokio::select! {
            biased;
            changed = revisions.changed() => {
                if changed.is_err() || *revisions.borrow_and_update() != generation {
                    return false;
                }
            }
            () = emit(notification) => {}
        }
    }
    true
}

async fn notify_applied_update(notifier: &Notifier, event: &AppliedSaveUpdate) {
    let notifications = routed_notifications(&event.update.delta, event.names_changed);
    for notification in notifications {
        deliver_notification(notifier, notification).await;
    }
}

async fn deliver_notification(notifier: &Notifier, notification: UpdateNotification) {
    match notification {
        UpdateNotification::Resource(uri) => {
            notifier.resource_updated(uri).await;
        }
        UpdateNotification::LocalInfo(message) => log::info!("{message}"),
        UpdateNotification::Log { logger, data } => {
            notifier
                .log(fabryk_mcp::model::LoggingLevel::Info, logger, data)
                .await;
        }
    }
}

fn build_guidance() -> ServerGuidance {
    ServerGuidance::for_domain("nms")
        .context(
            "Galactic copilot for No Man's Sky. Search planets, plan routes, \
             convert portal glyphs, and explore your galaxy with an AI.",
        )
        .subscribe(
            PLAYER_LOCATION_URI,
            "Live warp tracking \u{2014} know when the player moves",
        )
        .subscribe(
            GALAXY_STATS_URI,
            "Updated when new systems/planets are discovered",
        )
        .subscribe(BASES_URI, "Know when new bases are built or modified")
        .workflow("Subscribe to recommended resources for live updates")
        .workflow("Call where_am_i to establish the player's current location")
        .workflow("Use search_planets or whats_nearby to find destinations")
        .workflow("Use plan_route to plan navigation between targets")
        .workflow("Use convert_coordinates to provide portal glyphs for in-game use")
        .convention("Distances are in light-years")
        .convention("Portal glyphs are 12 hex digits rendered as emoji")
        .convention("System and planet names may be unnamed (shown as \"-\")")
        .tool_metas(vec![
            (
                "search_planets",
                ToolMeta {
                    summary: "Search planets by biome, distance, discoverer, or name.".into(),
                    when_to_use: "Looking for planets with a specific biome or property".into(),
                    returns: "Ranked list of matching planets with coordinates and \
                              portal glyphs"
                        .into(),
                    next: Some("Call plan_route to navigate to results".into()),
                    category: Some("search".into()),
                },
            ),
            (
                "plan_route",
                ToolMeta {
                    summary: "Plan an optimal route through target systems.".into(),
                    when_to_use: "Need to visit multiple systems efficiently with warp range \
                         constraints"
                        .into(),
                    returns: "Step-by-step itinerary with distances and portal glyphs".into(),
                    next: Some(
                        "Use convert_coordinates to get portal addresses for waypoints".into(),
                    ),
                    category: Some("navigation".into()),
                },
            ),
            (
                "where_am_i",
                ToolMeta {
                    summary: "Get the player's current location.".into(),
                    when_to_use: "Need to know the player's current system and coordinates".into(),
                    returns: "System name, coordinates, portal glyphs, galaxy".into(),
                    next: Some("Call whats_nearby for situational awareness".into()),
                    category: Some("location".into()),
                },
            ),
            (
                "whats_nearby",
                ToolMeta {
                    summary: "Find systems and planets near the player's current \
                              position."
                        .into(),
                    when_to_use: "Need situational awareness or looking for nearby options".into(),
                    returns: "Nearby systems with distances, biomes, and portal glyphs".into(),
                    next: Some(
                        "Call search_planets for filtered results or plan_route to \
                         navigate"
                            .into(),
                    ),
                    category: Some("search".into()),
                },
            ),
            (
                "show_system",
                ToolMeta {
                    summary: "Get detailed information about a star system.".into(),
                    when_to_use: "Need details about a specific system (planets, \
                                  discoverer, coordinates)"
                        .into(),
                    returns: "System details with all discovered planets and their \
                              biomes"
                        .into(),
                    next: None,
                    category: Some("detail".into()),
                },
            ),
            (
                "show_base",
                ToolMeta {
                    summary: "Get detailed information about a player base.".into(),
                    when_to_use: "Need details about a specific base (location, type, system)"
                        .into(),
                    returns: "Base details with portal glyphs and system context".into(),
                    next: None,
                    category: Some("detail".into()),
                },
            ),
            (
                "convert_coordinates",
                ToolMeta {
                    summary: "Convert between portal glyphs, signal booster, and \
                              galactic addresses."
                        .into(),
                    when_to_use: "Need to convert coordinates between formats for in-game use"
                        .into(),
                    returns: "All coordinate formats for the given address".into(),
                    next: None,
                    category: Some("utility".into()),
                },
            ),
            (
                "galaxy_stats",
                ToolMeta {
                    summary: "Get aggregate statistics about the explored galaxy.".into(),
                    when_to_use: "Want an overview of discoveries, biome distribution, \
                                  or progress"
                        .into(),
                    returns: "System/planet/base counts with biome breakdown".into(),
                    next: Some("Call search_planets to explore specific biomes".into()),
                    category: Some("overview".into()),
                },
            ),
        ])
}

#[cfg(test)]
mod watcher_lifecycle_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn watch_config(save_path: std::path::PathBuf) -> nms_watch::WatchConfig {
        nms_watch::WatchConfig {
            save_path,
            debounce: Duration::from_millis(500),
        }
    }

    fn save_bytes(reality_index: u8, voxel_x: i16) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "Version": 4720,
            "Platform": "Mac|Final",
            "ActiveContext": "Main",
            "CommonStateData": {"SaveName": "LiveWatch", "TotalPlayTime": 100},
            "BaseContext": {
                "GameMode": 1,
                "PlayerStateData": {
                    "UniverseAddress": {
                        "RealityIndex": reality_index,
                        "GalacticAddress": {
                            "VoxelX": voxel_x,
                            "VoxelY": 0,
                            "VoxelZ": 0,
                            "SolarSystemIndex": 1,
                            "PlanetIndex": 0
                        }
                    },
                    "Units": 7,
                    "Nanites": 8,
                    "Specials": 9,
                    "PersistentPlayerBases": []
                }
            },
            "ExpeditionContext": {
                "GameMode": 6,
                "PlayerStateData": {
                    "UniverseAddress": {
                        "RealityIndex": 0,
                        "GalacticAddress": {
                            "VoxelX": 0,
                            "VoxelY": 0,
                            "VoxelZ": 0,
                            "SolarSystemIndex": 0,
                            "PlanetIndex": 0
                        }
                    },
                    "Units": 0,
                    "Nanites": 0,
                    "Specials": 0,
                    "PersistentPlayerBases": []
                }
            },
            "DiscoveryManagerData": {
                "DiscoveryData-v1": {
                    "ReserveStore": 0,
                    "ReserveManaged": 0,
                    "Store": {"Record": []}
                }
            }
        }))
        .expect("JSON fixture serializes")
    }

    #[test]
    fn test_start_watcher_none_missing_and_malformed_falls_back_without_handle() {
        assert!(start_watcher(None).is_none());

        let dir = tempfile::tempdir().expect("temporary directory");
        let missing = dir.path().join("missing.json");
        assert!(start_watcher(Some(watch_config(missing))).is_none());

        let malformed = dir.path().join("malformed.json");
        std::fs::write(&malformed, b"not a save").expect("write malformed save");
        assert!(start_watcher(Some(watch_config(malformed))).is_none());
    }

    #[test]
    fn test_legacy_watch_config_preserves_path_and_default_debounce() {
        assert!(default_watch_config(None).is_none());
        let path = std::path::PathBuf::from("relative/../save.hg");

        let config = default_watch_config(Some(path.clone())).expect("path enables default watch");

        assert_eq!(config.save_path, path);
        assert_eq!(config.debounce, Duration::from_millis(500));
    }

    #[test]
    fn test_retained_watcher_receives_later_write_and_owner_drop_disconnects() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = dir.path().join("save.json");
        std::fs::write(&path, save_bytes(0, 0)).expect("write initial save");

        let mut owner = start_watcher(Some(watch_config(path.clone()))).expect("watcher starts");
        let receiver = std::mem::replace(&mut owner.receiver, std::sync::mpsc::channel().1);
        std::fs::write(&path, save_bytes(9, 0)).expect("write later save contents");

        let delta = receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("watcher observes the actual file replacement");
        let moved = delta.player_moved.expect("player moved to reality 9");
        assert_eq!(moved.from.reality_index, 0);
        assert_eq!(moved.to.reality_index, 9);
        assert_eq!(moved.to.voxel_x(), 0);

        drop(owner);
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                result => panic!("watch producer did not disconnect after owner drop: {result:?}"),
            }
        }
    }
}
