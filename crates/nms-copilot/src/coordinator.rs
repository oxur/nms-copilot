//! Application-owned live-save coordination from checked watcher observations.
//!
//! [`LiveSaveCoordinator::start`] takes a model that the application has
//! already loaded, starts one watcher for that coordinator instance, and runs a
//! worker that applies each observation before optional cache persistence and
//! read-only publication. The worker does not seed the model, write an initial
//! cache, or emit an initial update. Creating another coordinator creates
//! another watcher; this type does not enforce a process-wide singleton.
//!
//! For each accepted observation, the worker formats notes against the
//! pre-update model, applies the complete player update and additive atlas
//! delta, ensures the player system, applies explicit discovery-name
//! observations, and snapshots the cache using that update's source version
//! when a cache path was supplied. It releases the model write lock before the
//! serialized cache write. Cache failures are reported to stderr; they do not
//! roll back the model or prevent the observer event from being published.
//! With no cache path, the worker skips cache extraction and writing.
//!
//! [`AppliedSaveUpdate`] contains the parsed [`SaveUpdate`], whether an
//! existing discovery name changed, and notes formatted before application.
//! It does not contain the discovery-name map or a cache-write receipt. A
//! name-only observation can therefore publish an event with an empty delta
//! and no notes while changing what later model reads return.
//!
//! Each call to [`LiveSaveCoordinator::subscribe`] creates an unbounded
//! standard-channel receiver. It receives publications made after
//! registration, with no initial snapshot or replay; an update already in
//! flight may be published after registration. Publication follows the
//! serialized application and cache attempt. Sending does not wait for a
//! receiver to consume an event; each subscriber gets a clone, and unbounded
//! queues can accumulate memory when receivers are slow. Callers must drain
//! receivers. Events are not a query snapshot or a durable history. The stream
//! carries applied events only, not watcher parse errors or worker panics.
//!
//! Dropping the coordinator signals its worker and joins it; the worker then
//! drops and joins its watcher. Work already being applied or written finishes
//! before `drop` returns, but queued observations are not promised to flush.
//! Parser and disk I/O have no hard shutdown deadline. Release model guards
//! before dropping the coordinator. A worker panic is joined and reported to
//! stderr rather than returned from `drop`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use nms_cache::CacheData;
use nms_core::SaveUpdate;
use nms_core::delta::DiscoveryNames;
use nms_graph::GalaxyModel;
use nms_watch::{WatchConfig, WatchObservationHandle};
use tokio::sync::RwLock;

pub use nms_mcp::AppliedSaveUpdate;

/// Failure to start a live-save coordinator.
///
/// The variants retain the watcher-setup or operating-system thread-creation
/// error so callers can inspect its typed payload. The display text adds a
/// coordinator-specific prefix. This type does not expose a nested source
/// chain.
///
/// # Examples
///
/// ```
/// use nms_copilot::coordinator::CoordinatorStartError;
/// use nms_watch::WatchError;
/// use std::error::Error;
/// use std::io;
/// use std::path::{Path, PathBuf};
///
/// let missing = CoordinatorStartError::Watch(WatchError::SaveNotFound(
///     PathBuf::from("missing.json"),
/// ));
/// assert_eq!(
///     missing.to_string(),
///     "could not start save update coordinator: save file not found: missing.json",
/// );
/// assert!(missing.source().is_none());
/// let CoordinatorStartError::Watch(WatchError::SaveNotFound(path)) = &missing else {
///     return Err(io::Error::new(io::ErrorKind::Other, "unexpected watch error").into());
/// };
/// assert_eq!(path, Path::new("missing.json"));
///
/// let worker = CoordinatorStartError::Worker(io::Error::new(
///     io::ErrorKind::PermissionDenied,
///     "denied",
/// ));
/// assert_eq!(worker.to_string(), "could not start coordinator worker: denied");
/// assert!(worker.source().is_none());
/// let CoordinatorStartError::Worker(error) = &worker else {
///     return Err(io::Error::new(io::ErrorKind::Other, "unexpected worker error").into());
/// };
/// assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
/// # Ok::<(), Box<dyn Error>>(())
/// ```
#[derive(Debug)]
pub enum CoordinatorStartError {
    /// The checked save watcher or native file notification setup failed.
    Watch(
        /// Missing path, initial parse, or watcher-setup error from `nms-watch`.
        nms_watch::WatchError,
    ),
    /// The coordinator's application worker could not be created.
    Worker(
        /// Operating-system error returned while spawning the worker thread.
        std::io::Error,
    ),
}

impl fmt::Display for CoordinatorStartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Watch(error) => write!(
                formatter,
                "could not start save update coordinator: {error}"
            ),
            Self::Worker(error) => write!(formatter, "could not start coordinator worker: {error}"),
        }
    }
}

impl std::error::Error for CoordinatorStartError {}

/// Owns one application watcher and serialized update worker.
///
/// The worker applies observations and can write the optional live cache.
///
/// Ownership is per value; starting another coordinator starts another
/// watcher. The application currently chooses to own one for its selected
/// save. The supplied model must already be loaded. Startup checks and watches
/// the save but does not apply an initial observation or write a cache.
///
/// On each accepted observation, the worker applies the complete player state
/// and additive atlas delta, ensures the player system, applies explicit names,
/// and optionally snapshots the model with the observed save version. It
/// rebuilds the supplied model's default per-galaxy KNN-10 edges once when that
/// update adds systems or ensures a missing player system. An update that adds
/// no system preserves the existing edges, including a caller-selected
/// topology. It releases the model lock before attempting the serialized cache
/// write, then publishes an [`AppliedSaveUpdate`] even if that best-effort write
/// fails.
/// With no cache path, it does not extract or write cache data. The coordinator
/// does not update a REPL [`crate::session::SessionState`].
///
/// Subscribers use unbounded channels and receive no initial snapshot or
/// replay. Sending does not wait for receivers to consume; the worker clones
/// each event for the registered senders, and slow receivers can accumulate
/// queued copies and memory use. There is no fixed queue or memory bound, so
/// callers must drain their receivers. A subscription made while an update is
/// in flight can receive that update after registration. Watcher parse errors
/// and worker panics are not published as events.
///
/// Dropping the value signals shutdown and joins the application worker; the
/// worker then drops and joins the watcher. In-flight application and disk
/// writing finish before `drop` returns, but queued observations are not
/// promised to flush. Parser or disk I/O has no hard completion deadline.
/// Release model guards before dropping the coordinator. A worker panic is
/// joined and reported to stderr rather than returned from `drop`.
///
/// # Panics
///
/// Dropping the coordinator can panic if writing the joined-worker-panic
/// warning to stderr fails.
pub struct LiveSaveCoordinator {
    shutdown: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    observers: Arc<Mutex<Vec<mpsc::Sender<AppliedSaveUpdate>>>>,
}

impl fmt::Debug for LiveSaveCoordinator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LiveSaveCoordinator")
            .field("worker_running", &self.worker.is_some())
            .finish_non_exhaustive()
    }
}

impl LiveSaveCoordinator {
    /// Start a checked watcher and one serialized application worker.
    ///
    /// The caller supplies an already loaded shared model. This call does not
    /// seed it from the save, write an initial cache, or publish an initial
    /// event. The watcher establishes its checked baseline before the worker
    /// starts. A second call creates a second independent coordinator instance.
    ///
    /// When `cache_path` is `None`, accepted updates skip cache extraction and
    /// writing. When it is `Some`, cache snapshots use each update's source
    /// version; later write failures are reported to stderr and do not undo the
    /// model update or suppress publication.
    ///
    /// # Examples
    ///
    /// This example is compiled without starting a watcher or touching a save
    /// file.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use nms_copilot::coordinator::LiveSaveCoordinator;
    /// use nms_copilot::watch::drain_applied_notifications;
    /// use nms_graph::GalaxyModel;
    /// use nms_watch::WatchConfig;
    /// use std::path::PathBuf;
    /// use std::sync::Arc;
    /// use std::time::Duration;
    /// use tokio::sync::RwLock;
    ///
    /// // Applications normally load their model before starting live updates.
    /// let model = Arc::new(RwLock::new(GalaxyModel::new()));
    /// let watch = WatchConfig {
    ///     save_path: PathBuf::from("save.json"),
    ///     debounce: Duration::from_millis(500),
    /// };
    /// let coordinator = LiveSaveCoordinator::start(model, watch, None)?;
    /// let receiver = coordinator.subscribe();
    /// let current_notes = drain_applied_notifications(&receiver);
    /// drop(receiver);
    /// drop(coordinator);
    /// # let _ = current_notes;
    /// # Ok(())
    /// # }
    /// ```
    /// # Errors
    ///
    /// Returns [`CoordinatorStartError::Watch`] if the save path is missing,
    /// the initial checked parse fails, or watcher/native notification setup
    /// fails. Returns [`CoordinatorStartError::Worker`] if the operating system
    /// cannot create the coordinator worker thread.
    ///
    /// # Panics
    ///
    /// Initial parsing can propagate the parser's documented malformed
    /// compressed-size offset panic on 32-bit targets or invalid bundled-mapping
    /// panic. This is the initial parse performed by
    /// [`nms_watch::start_watching_observations`].
    ///
    pub fn start(
        model: Arc<RwLock<GalaxyModel>>,
        watch: WatchConfig,
        cache_path: Option<PathBuf>,
    ) -> Result<Self, CoordinatorStartError> {
        Self::start_with_identity_writer(
            model,
            watch,
            cache_path,
            None,
            true,
            nms_cache::write_cache,
        )
    }

    /// Start a coordinator pinned to a known registered native identity.
    ///
    /// Exact-path and provisional callers should use [`Self::start`]; a known
    /// registered replica uses this method to reject a replacement occupant.
    pub fn start_registered(
        model: Arc<RwLock<GalaxyModel>>,
        watch: WatchConfig,
        cache_path: Option<PathBuf>,
        native_identity: Option<nms_save::KnownNativeSaveIdentity>,
    ) -> Result<Self, CoordinatorStartError> {
        Self::start_with_identity_writer(
            model,
            watch,
            cache_path,
            native_identity,
            true,
            nms_cache::write_cache,
        )
    }

    /// Prepare a registered coordinator without applying queued observations
    /// or writing cache until [`Self::activate`] is called after publication.
    pub fn start_registered_paused(
        model: Arc<RwLock<GalaxyModel>>,
        watch: WatchConfig,
        cache_path: Option<PathBuf>,
        native_identity: Option<nms_save::KnownNativeSaveIdentity>,
    ) -> Result<Self, CoordinatorStartError> {
        Self::start_with_identity_writer(
            model,
            watch,
            cache_path,
            native_identity,
            false,
            nms_cache::write_cache,
        )
    }

    /// Release a prepared coordinator to process its queued watcher events.
    pub fn activate(&self) {
        self.active.store(true, Ordering::Release);
    }

    #[cfg(test)]
    fn start_with_writer<W>(
        model: Arc<RwLock<GalaxyModel>>,
        watch: WatchConfig,
        cache_path: Option<PathBuf>,
        writer: W,
    ) -> Result<Self, CoordinatorStartError>
    where
        W: Fn(&CacheData, &Path) -> Result<(), nms_cache::CacheError> + Send + 'static,
    {
        Self::start_with_identity_writer(model, watch, cache_path, None, true, writer)
    }

    fn start_with_identity_writer<W>(
        model: Arc<RwLock<GalaxyModel>>,
        watch: WatchConfig,
        cache_path: Option<PathBuf>,
        native_identity: Option<nms_save::KnownNativeSaveIdentity>,
        start_active: bool,
        writer: W,
    ) -> Result<Self, CoordinatorStartError>
    where
        W: Fn(&CacheData, &Path) -> Result<(), nms_cache::CacheError> + Send + 'static,
    {
        let watcher = nms_watch::start_watching_observations_pinned(watch, native_identity)
            .map_err(CoordinatorStartError::Watch)?;
        let observers = Arc::new(Mutex::new(Vec::<mpsc::Sender<AppliedSaveUpdate>>::new()));
        let observers_for_worker = Arc::clone(&observers);
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_for_worker = Arc::clone(&shutdown);
        let active = Arc::new(AtomicBool::new(start_active));
        let active_for_worker = Arc::clone(&active);
        let worker = thread::Builder::new()
            .name("nms-live-save-coordinator".into())
            .spawn(move || {
                run_worker(
                    model,
                    watcher,
                    cache_path,
                    observers_for_worker,
                    shutdown_for_worker,
                    active_for_worker,
                    writer,
                );
            })
            .map_err(CoordinatorStartError::Worker)?;
        Ok(Self {
            shutdown,
            active,
            worker: Some(worker),
            observers,
        })
    }

    /// Subscribe to applied updates published after registration.
    ///
    /// The unbounded receiver has no initial snapshot or replay. An update
    /// already in flight can be published after this method returns. Sending
    /// does not wait for the receiver to consume an event; each published event
    /// is cloned for registered subscribers, so a slow receiver can accumulate
    /// queued copies and memory use. There is no fixed queue or memory bound,
    /// and the owner must drain the receiver. Watcher parse errors and worker
    /// panics are not sent through this stream. The coordinator-owned sender
    /// for a subscriber whose receiver was dropped is removed on a later event
    /// publication; a worker panic does not promise immediate disconnection.
    pub fn subscribe(&self) -> mpsc::Receiver<AppliedSaveUpdate> {
        let (sender, receiver) = mpsc::channel();
        lock_observers(&self.observers).push(sender);
        receiver
    }
}

impl Drop for LiveSaveCoordinator {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            eprintln!("Warning: live-save coordinator worker panicked during shutdown");
        }
    }
}

fn lock_observers(
    observers: &Mutex<Vec<mpsc::Sender<AppliedSaveUpdate>>>,
) -> std::sync::MutexGuard<'_, Vec<mpsc::Sender<AppliedSaveUpdate>>> {
    // A panic while mutating the sender registry does not corrupt the senders
    // themselves; recovering the vector preserves delivery for later updates.
    observers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn run_worker<W>(
    model: Arc<RwLock<GalaxyModel>>,
    watcher: WatchObservationHandle,
    cache_path: Option<PathBuf>,
    observers: Arc<Mutex<Vec<mpsc::Sender<AppliedSaveUpdate>>>>,
    shutdown: Arc<AtomicBool>,
    active: Arc<AtomicBool>,
    writer: W,
) where
    W: Fn(&CacheData, &Path) -> Result<(), nms_cache::CacheError>,
{
    while !shutdown.load(Ordering::Acquire) {
        if !active.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        match watcher.receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(observation) => {
                let (notifications, names_changed, cache_data) = {
                    let mut guard = model.blocking_write();
                    apply_and_snapshot(
                        &mut guard,
                        &observation.update,
                        &observation.discovery_names,
                        cache_path.is_some(),
                    )
                };

                if let (Some(path), Some(data)) = (cache_path.as_deref(), cache_data.as_ref())
                    && let Err(error) = writer(data, path)
                {
                    eprintln!("Warning: could not update cache: {error}");
                }

                publish(
                    &observers,
                    AppliedSaveUpdate {
                        update: observation.update,
                        names_changed,
                        notifications,
                    },
                );
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(watcher);
}

/// Apply one full parsed event and take its cache snapshot while holding the
/// model write lock. The worker uses this exact path before releasing the lock
/// and performing serialized disk I/O.
fn apply_and_snapshot(
    model: &mut GalaxyModel,
    update: &SaveUpdate,
    discovery_names: &DiscoveryNames,
    cache_enabled: bool,
) -> (Vec<String>, bool, Option<CacheData>) {
    let notifications = crate::watch::notifications_for_delta(model, &update.delta);
    let system_count = model.system_count();
    model.apply_save_update(update);
    model.ensure_player_system();
    if model.system_count() > system_count {
        model.build_edges(nms_graph::EdgeStrategy::default());
    }
    let names_changed = model.apply_discovery_names(discovery_names);
    let cache_data =
        cache_enabled.then(|| nms_cache::extract_cache_data(model, update.save_version));
    (notifications, names_changed, cache_data)
}

fn publish(observers: &Mutex<Vec<mpsc::Sender<AppliedSaveUpdate>>>, event: AppliedSaveUpdate) {
    lock_observers(observers).retain(|sender| sender.send(event.clone()).is_ok());
}

#[cfg(test)]
mod tests {
    use super::*;
    use nms_core::address::GalacticAddress;
    use nms_core::player::PlayerState;
    use std::sync::mpsc;

    pub(super) fn save_json(units: u64) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "Version": 4720,
            "Platform": "Mac|Final",
            "ActiveContext": "Main",
            "CommonStateData": {"SaveName":"Coordinator", "TotalPlayTime":1},
            "BaseContext": {"GameMode":1, "PlayerStateData": {
                "UniverseAddress":{"RealityIndex":0,"GalacticAddress":{"VoxelX":0,"VoxelY":0,"VoxelZ":0,"SolarSystemIndex":1,"PlanetIndex":0}},
                "Units":units,"Nanites":8,"Specials":9,"PersistentPlayerBases":[]
            }},
            "ExpeditionContext": {"GameMode":6,"PlayerStateData": {
                "UniverseAddress":{"RealityIndex":0,"GalacticAddress":{"VoxelX":0,"VoxelY":0,"VoxelZ":0,"SolarSystemIndex":0,"PlanetIndex":0}},
                "Units":0,"Nanites":0,"Specials":0,"PersistentPlayerBases":[]
            }},
            "DiscoveryManagerData":{"DiscoveryData-v1":{"ReserveStore":0,"ReserveManaged":0,"Store":{"Record":[]}}}
        })).expect("serialize test save")
    }

    pub(super) fn save_json_full(
        version: u32,
        reality: u8,
        voxel_x: i16,
        units: u64,
        nanites: u64,
        quicksilver: u64,
        previous: Option<(u8, i16, i16, i16, u16, u8)>,
    ) -> Vec<u8> {
        let mut value: serde_json::Value =
            serde_json::from_slice(&save_json(units)).expect("parse fixture JSON");
        value["Version"] = serde_json::json!(version);
        value["BaseContext"]["PlayerStateData"]["UniverseAddress"]["RealityIndex"] =
            serde_json::json!(reality);
        value["BaseContext"]["PlayerStateData"]["UniverseAddress"]["GalacticAddress"]["VoxelX"] =
            serde_json::json!(voxel_x);
        value["BaseContext"]["PlayerStateData"]["Nanites"] = serde_json::json!(nanites);
        value["BaseContext"]["PlayerStateData"]["Specials"] = serde_json::json!(quicksilver);
        let previous = previous.unwrap_or((0, 0, 0, 0, 0, 0));
        value["BaseContext"]["PlayerStateData"]["PreviousUniverseAddress"] = serde_json::json!({
            "RealityIndex": previous.0,
            "GalacticAddress": {
                "VoxelX": previous.1,
                "VoxelY": previous.2,
                "VoxelZ": previous.3,
                "SolarSystemIndex": previous.4,
                "PlanetIndex": previous.5
            }
        });
        serde_json::to_vec(&value).expect("serialize complete state fixture")
    }

    #[derive(Debug, Clone, PartialEq)]
    struct CacheSystemSnapshot {
        address: GalacticAddress,
        name: Option<String>,
        discoverer: Option<String>,
        timestamp_secs: Option<i64>,
        planets: Vec<nms_core::system::Planet>,
        is_player_placeholder: bool,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct CacheSnapshot {
        version: u32,
        player: Option<PlayerState>,
        active_galaxy: u8,
        systems: Vec<CacheSystemSnapshot>,
        bases: Vec<nms_core::player::PlayerBase>,
    }

    fn cache_snapshot(data: &CacheData) -> CacheSnapshot {
        let mut systems: Vec<_> = data
            .systems
            .iter()
            .map(|system| CacheSystemSnapshot {
                address: system.address,
                name: system.name.clone(),
                discoverer: system.discoverer.clone(),
                timestamp_secs: system.timestamp_secs,
                planets: system.planets.clone(),
                is_player_placeholder: system.is_player_placeholder,
            })
            .collect();
        systems.sort_by_key(|system| {
            (
                system.address.reality_index,
                system.address.voxel_x(),
                system.address.voxel_y(),
                system.address.voxel_z(),
                system.address.solar_system_index(),
                system.address.planet_index(),
            )
        });
        let mut bases = data.bases.clone();
        bases.sort_by(|left, right| left.name.cmp(&right.name));
        CacheSnapshot {
            version: data.save_version,
            player: data.player_state.clone(),
            active_galaxy: data.active_galaxy,
            systems,
            bases,
        }
    }

    pub(super) fn assert_cache_snapshot_eq(left: &CacheData, right: &CacheData) {
        assert_eq!(cache_snapshot(left), cache_snapshot(right));
    }

    pub(super) struct ReleaseBarrier(pub(super) mpsc::Sender<()>);

    impl Drop for ReleaseBarrier {
        fn drop(&mut self) {
            let _ = self.0.send(());
            let _ = self.0.send(());
        }
    }

    pub(super) fn wait_for_event(
        receiver: &mpsc::Receiver<AppliedSaveUpdate>,
    ) -> AppliedSaveUpdate {
        receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("coordinator publishes watched update")
    }

    #[test]
    fn test_apply_and_snapshot_applies_complete_names_after_player_ensure() {
        let address = GalacticAddress::new(100, 0, 0, 7, 0, 0);
        let planet_address = GalacticAddress::new(100, 0, 0, 7, 1, 0);
        let id = nms_core::system::SystemId::from_address(&address);
        let mut model = GalaxyModel::new();
        model.insert_system(nms_core::system::System::new(
            address,
            None,
            None,
            None,
            vec![nms_core::system::Planet::new(
                1,
                None,
                None,
                false,
                None,
                Some(171),
            )],
        ));
        model.set_active_galaxy(9);
        let update = SaveUpdate {
            delta: nms_core::SaveDelta::empty(),
            player_state: PlayerState::new(planet_address, 0, None, None, 7, 8, 9),
            save_version: 4720,
        };
        let names = DiscoveryNames {
            system_names: std::collections::HashMap::from([(id, "Current".to_owned())]),
            planet_names: std::collections::HashMap::from([((id, 1), "Current Moon".to_owned())]),
        };

        let (notes, names_changed, cache) = apply_and_snapshot(&mut model, &update, &names, true);
        assert!(notes.is_empty());
        assert!(names_changed);
        assert_eq!(model.active_galaxy, 9);
        assert_eq!(model.system(&id).unwrap().name.as_deref(), Some("Current"));
        assert_eq!(
            model.planets.get(&(id, 1)).unwrap().name.as_deref(),
            Some("Current Moon")
        );
        let cache = cache.unwrap();
        let cached_system = cache
            .systems
            .iter()
            .find(|system| system.address == address)
            .unwrap();
        assert_eq!(cached_system.name.as_deref(), Some("Current"));
        assert_eq!(
            cached_system.planets[0].name.as_deref(),
            Some("Current Moon")
        );

        let (_, names_changed, repeated_cache) =
            apply_and_snapshot(&mut model, &update, &names, true);
        assert!(!names_changed);
        assert_cache_snapshot_eq(&cache, &repeated_cache.unwrap());
    }

    #[test]
    fn test_real_watcher_applies_complete_state_and_persists_matching_version() {
        let directory = tempfile::tempdir().expect("temporary save/cache directory");
        let save = directory.path().join("save.json");
        let cache = directory.path().join("cache.rkyv");
        std::fs::write(&save, save_json(7)).expect("write initial save");
        let parsed = nms_save::parse_save(&save_json(7)).expect("parse initial save");
        let model = Arc::new(RwLock::new(GalaxyModel::from_save(&parsed)));
        let coordinator = LiveSaveCoordinator::start(
            Arc::clone(&model),
            WatchConfig {
                save_path: save.clone(),
                debounce: Duration::from_millis(25),
            },
            Some(cache.clone()),
        )
        .expect("start live coordinator");
        let first = coordinator.subscribe();
        let second = coordinator.subscribe();
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(&save, save_json(70)).expect("write complete changed save");

        let event_a = wait_for_event(&first);
        let event_b = wait_for_event(&second);
        assert_eq!(event_a.update.save_version, 4720);
        assert_eq!(
            event_a.update.player_state,
            PlayerState::new(
                GalacticAddress::new(0, 0, 0, 1, 0, 0),
                0,
                None,
                None,
                70,
                8,
                9
            )
        );
        assert_eq!(event_a.update.player_state, event_b.update.player_state);
        assert_eq!(event_a.update.save_version, event_b.update.save_version);
        assert!(event_a.update.delta.is_empty());
        assert!(event_a.notifications.is_empty());

        let state = model.blocking_read().player_state.clone();
        assert_eq!(state, Some(event_a.update.player_state.clone()));
        let persisted = nms_cache::read_cache(&cache).expect("checked-read live cache");
        assert_eq!(persisted.save_version, event_a.update.save_version);
        assert_eq!(
            persisted.player_state,
            Some(event_a.update.player_state.clone())
        );
        assert_eq!(persisted.active_galaxy, 0);
        assert_eq!(persisted.systems.len(), 1);
        assert!(persisted.systems[0].is_player_placeholder);
        let current_id =
            nms_core::system::SystemId::from_address(&event_a.update.player_state.current_address);
        assert_eq!(
            nms_core::system::SystemId::from_address(&persisted.systems[0].address),
            current_id
        );
        assert!(persisted.bases.is_empty());
        drop(coordinator);
    }

    #[test]
    fn test_paused_registered_coordinator_defers_update_and_cache_until_activation() {
        let directory = tempfile::tempdir().expect("temporary save directory");
        let save = directory.path().join("save.json");
        let cache = directory.path().join("candidate-cache.rkyv");
        std::fs::write(&save, save_json(7)).expect("write initial save");
        let parsed = nms_save::parse_save(&save_json(7)).expect("parse initial save");
        let model = Arc::new(RwLock::new(GalaxyModel::from_save(&parsed)));
        let writes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let writes_for_worker = Arc::clone(&writes);
        let coordinator = LiveSaveCoordinator::start_with_identity_writer(
            Arc::clone(&model),
            WatchConfig {
                save_path: save.clone(),
                debounce: Duration::from_millis(20),
            },
            Some(cache.clone()),
            None,
            false,
            move |_data, _path| {
                writes_for_worker.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            },
        )
        .expect("prepare paused candidate coordinator");
        let updates = coordinator.subscribe();

        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(&save, save_json(70)).expect("write candidate update");
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(
            model.blocking_read().player_state.as_ref().unwrap().units,
            7
        );
        assert_eq!(writes.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(matches!(updates.try_recv(), Err(mpsc::TryRecvError::Empty)));

        coordinator.activate();
        let event = wait_for_event(&updates);
        assert_eq!(event.update.player_state.units, 70);
        assert_eq!(
            model.blocking_read().player_state.as_ref().unwrap().units,
            70
        );
        assert_eq!(writes.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(!cache.exists());
    }

    #[test]
    fn test_blocked_writer_releases_model_and_preserves_update_order() {
        let directory = tempfile::tempdir().expect("temporary save/cache directory");
        let save = directory.path().join("save.json");
        let cache = directory.path().join("cache.rkyv");
        std::fs::write(&save, save_json(7)).expect("write initial save");
        let parsed = nms_save::parse_save(&save_json(7)).expect("parse initial save");
        let model = Arc::new(RwLock::new(GalaxyModel::from_save(&parsed)));
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (written_tx, written_rx) = mpsc::channel();
        let writer = move |data: &CacheData, path: &Path| {
            let snapshot = cache_snapshot(data);
            started_tx.send(snapshot.clone()).unwrap();
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .map_err(|error| {
                    nms_cache::CacheError::Io(std::io::Error::other(format!(
                        "test writer barrier ended: {error}"
                    )))
                })?;
            written_tx.send(snapshot).unwrap();
            nms_cache::write_cache(data, path)
        };
        let coordinator = LiveSaveCoordinator::start_with_writer(
            Arc::clone(&model),
            WatchConfig {
                save_path: save.clone(),
                debounce: Duration::from_millis(25),
            },
            Some(cache.clone()),
            writer,
        )
        .expect("start coordinator with test barrier writer");
        let release_guard = ReleaseBarrier(release_tx.clone());
        let events = coordinator.subscribe();
        std::thread::sleep(Duration::from_millis(100));
        let first_state = PlayerState::new(
            GalacticAddress::new(1, 0, 0, 1, 0, 0),
            0,
            Some(GalacticAddress::new(8, 7, 6, 2, 3, 9)),
            None,
            70,
            80,
            90,
        );
        let second_state = PlayerState::new(
            GalacticAddress::new(2, 0, 0, 1, 0, 9),
            9,
            Some(GalacticAddress::new(9, 8, 7, 2, 4, 0)),
            None,
            700,
            800,
            900,
        );
        let expected_first = CacheSnapshot {
            version: 4721,
            player: Some(first_state.clone()),
            active_galaxy: 0,
            systems: vec![CacheSystemSnapshot {
                address: GalacticAddress::new(1, 0, 0, 1, 0, 0),
                name: None,
                discoverer: None,
                timestamp_secs: None,
                planets: vec![],
                is_player_placeholder: true,
            }],
            bases: vec![],
        };
        let expected_second = CacheSnapshot {
            version: 4722,
            player: Some(second_state.clone()),
            active_galaxy: 9,
            systems: vec![
                CacheSystemSnapshot {
                    address: GalacticAddress::new(1, 0, 0, 1, 0, 0),
                    name: None,
                    discoverer: None,
                    timestamp_secs: None,
                    planets: vec![],
                    is_player_placeholder: true,
                },
                CacheSystemSnapshot {
                    address: GalacticAddress::new(2, 0, 0, 1, 0, 9),
                    name: None,
                    discoverer: None,
                    timestamp_secs: None,
                    planets: vec![],
                    is_player_placeholder: true,
                },
            ],
            bases: vec![],
        };
        std::fs::write(
            &save,
            save_json_full(4721, 0, 1, 70, 80, 90, Some((9, 8, 7, 6, 2, 3))),
        )
        .expect("write first update");
        assert_eq!(
            started_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            expected_first
        );

        let (lock_tx, lock_rx) = mpsc::channel();
        let model_for_probe = Arc::clone(&model);
        std::thread::spawn(move || {
            let state = model_for_probe.blocking_read().player_state.clone();
            lock_tx.send(state).unwrap();
        });
        let lock_result = lock_rx.recv_timeout(Duration::from_secs(1));

        std::fs::write(
            &save,
            save_json_full(4722, 9, 2, 700, 800, 900, Some((0, 9, 8, 7, 2, 4))),
        )
        .expect("write second update while first cache write blocks");
        std::thread::sleep(Duration::from_millis(400));
        let blocked_event = events.try_recv();
        release_tx.send(()).expect("release first writer");
        assert_eq!(lock_result.unwrap(), Some(first_state.clone()));
        assert!(
            matches!(blocked_event, Err(mpsc::TryRecvError::Empty)),
            "second update must wait behind first serialized write"
        );
        assert_eq!(
            written_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            expected_first
        );
        let first = events
            .recv_timeout(Duration::from_secs(5))
            .expect("publish first update");
        assert_eq!(first.update.save_version, 4721);
        assert_eq!(first.update.player_state, first_state);
        assert_eq!(
            started_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            expected_second
        );
        release_tx.send(()).expect("release second writer");
        let second = events
            .recv_timeout(Duration::from_secs(5))
            .expect("publish second update");
        assert_eq!(second.update.save_version, 4722);
        assert_eq!(second.update.player_state, second_state);
        assert_eq!(
            written_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            expected_second
        );
        let persisted = nms_cache::read_cache(&cache).expect("checked-read final cache");
        assert_eq!(cache_snapshot(&persisted), expected_second);
        assert_eq!(
            model.blocking_read().player_state,
            Some(second.update.player_state)
        );
        drop(release_guard);
        drop(coordinator);
    }
}

#[cfg(test)]
mod additional_tests {
    use super::*;
    use nms_core::address::GalacticAddress;
    use nms_core::player::PlayerState;
    use nms_core::system::SystemId;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    pub(super) fn path_fixture(
        units: u64,
    ) -> (tempfile::TempDir, PathBuf, Arc<RwLock<GalaxyModel>>) {
        let directory = tempfile::tempdir().expect("temporary watcher directory");
        let path = directory.path().join("save.json");
        std::fs::write(&path, super::tests::save_json(units)).expect("write test save");
        let parsed =
            nms_save::parse_save(&super::tests::save_json(units)).expect("parse test save");
        (
            directory,
            path,
            Arc::new(RwLock::new(GalaxyModel::from_save(&parsed))),
        )
    }

    #[test]
    fn test_no_cache_path_never_invokes_writer() {
        let (_directory, path, model) = path_fixture(7);
        let count = Arc::new(AtomicUsize::new(0));
        let count_for_writer = Arc::clone(&count);
        let coordinator = LiveSaveCoordinator::start_with_writer(
            Arc::clone(&model),
            WatchConfig {
                save_path: path.clone(),
                debounce: Duration::from_millis(25),
            },
            None,
            move |_, _| {
                count_for_writer.fetch_add(1, AtomicOrdering::SeqCst);
                Ok(())
            },
        )
        .expect("start no-cache coordinator");
        let events = coordinator.subscribe();
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(&path, super::tests::save_json(77)).unwrap();
        assert_eq!(
            super::tests::wait_for_event(&events)
                .update
                .player_state
                .units,
            77
        );
        let guard = model.blocking_read();
        let current_id =
            SystemId::from_address(&guard.player_state.as_ref().unwrap().current_address);
        assert!(guard.is_player_placeholder(&current_id));
        assert_eq!(guard.system_count(), 1);
        drop(guard);
        assert_eq!(count.load(AtomicOrdering::SeqCst), 0);
        drop(coordinator);
    }

    #[test]
    fn test_failed_cache_write_does_not_stop_later_update_or_observers() {
        let (_directory, path, model) = path_fixture(7);
        let cache = path.with_extension("rkyv");
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_for_writer = Arc::clone(&calls);
        let writer_path = cache.clone();
        let coordinator = LiveSaveCoordinator::start_with_writer(
            Arc::clone(&model),
            WatchConfig {
                save_path: path.clone(),
                debounce: Duration::from_millis(25),
            },
            Some(cache.clone()),
            move |data, target| {
                if calls_for_writer.fetch_add(1, AtomicOrdering::SeqCst) == 0 {
                    return Err(nms_cache::CacheError::Io(std::io::Error::other(
                        "injected first write failure",
                    )));
                }
                assert_eq!(target, writer_path);
                nms_cache::write_cache(data, target)
            },
        )
        .expect("start writer-recovery coordinator");
        let events = coordinator.subscribe();
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(
            &path,
            super::tests::save_json_full(4721, 0, 1, 70, 80, 90, Some((9, 8, 7, 6, 2, 3))),
        )
        .unwrap();
        let first = super::tests::wait_for_event(&events);
        assert_eq!(first.update.save_version, 4721);
        assert_eq!(
            first.update.player_state,
            PlayerState::new(
                GalacticAddress::new(1, 0, 0, 1, 0, 0),
                0,
                Some(GalacticAddress::new(8, 7, 6, 2, 3, 9)),
                None,
                70,
                80,
                90,
            )
        );
        std::fs::write(
            &path,
            super::tests::save_json_full(4722, 9, 2, 700, 800, 900, Some((0, 9, 8, 7, 2, 4))),
        )
        .unwrap();
        let second = super::tests::wait_for_event(&events);
        assert_eq!(second.update.save_version, 4722);
        let expected = PlayerState::new(
            GalacticAddress::new(2, 0, 0, 1, 0, 9),
            9,
            Some(GalacticAddress::new(9, 8, 7, 2, 4, 0)),
            None,
            700,
            800,
            900,
        );
        assert_eq!(second.update.player_state, expected.clone());
        assert_eq!(calls.load(AtomicOrdering::SeqCst), 2);
        let persisted = nms_cache::read_cache(&cache).unwrap();
        assert_eq!(persisted.save_version, 4722);
        assert_eq!(persisted.player_state, Some(expected.clone()));
        assert_eq!(persisted.active_galaxy, 9);
        assert_eq!(
            model.blocking_read().player_state.as_ref().unwrap().units,
            700
        );
        assert_eq!(model.blocking_read().player_state, Some(expected));
        drop(coordinator);
    }

    #[test]
    fn test_malformed_initial_save_fails_without_model_mutation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("invalid-save.json");
        std::fs::write(&path, b"not a parsed save").unwrap();
        let parsed = nms_save::parse_save(&super::tests::save_json(17)).unwrap();
        let mut initial = GalaxyModel::from_save(&parsed);
        initial.ensure_player_system();
        initial.set_active_galaxy(7);
        let initial_player = initial.player_state.clone();
        let initial_systems = initial.systems.clone();
        let initial_planets = initial.planets.clone();
        let initial_bases = initial.bases.clone();
        let initial_names = initial.name_index.clone();
        let initial_biomes = initial.biome_index.clone();
        let initial_addresses = initial.address_to_id.clone();
        let model = Arc::new(RwLock::new(initial));
        let cache = directory.path().join("existing-cache.rkyv");
        let cache_bytes = b"untouched cache sentinel";
        std::fs::write(&cache, cache_bytes).unwrap();
        let result = LiveSaveCoordinator::start(
            Arc::clone(&model),
            WatchConfig {
                save_path: path,
                debounce: Duration::from_millis(20),
            },
            Some(cache.clone()),
        );
        assert!(matches!(result, Err(CoordinatorStartError::Watch(_))));
        let after = model.blocking_read();
        assert_eq!(after.player_state, initial_player);
        assert_eq!(after.systems, initial_systems);
        assert_eq!(after.planets, initial_planets);
        assert_eq!(after.bases, initial_bases);
        assert_eq!(after.name_index, initial_names);
        assert_eq!(after.biome_index, initial_biomes);
        assert_eq!(after.address_to_id, initial_addresses);
        assert_eq!(after.active_galaxy, 7);
        assert_eq!(std::fs::read(cache).unwrap(), cache_bytes);
    }

    #[test]
    fn test_idle_drop_closes_observer_and_stops_owned_watcher() {
        let (_directory, path, model) = path_fixture(7);
        let coordinator = LiveSaveCoordinator::start(
            model,
            WatchConfig {
                save_path: path,
                debounce: Duration::from_millis(20),
            },
            None,
        )
        .unwrap();
        let events = coordinator.subscribe();
        drop(coordinator);
        assert!(matches!(
            events.recv_timeout(Duration::from_secs(1)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }
}

#[cfg(test)]
mod observer_and_drop_tests {
    use super::*;
    use nms_core::address::GalacticAddress;
    use nms_core::player::PlayerState;

    #[test]
    fn test_observers_receive_order_without_backpressure_or_history() {
        let (_directory, path, model) = super::additional_tests::path_fixture(7);
        let coordinator = LiveSaveCoordinator::start(
            Arc::clone(&model),
            WatchConfig {
                save_path: path.clone(),
                debounce: Duration::from_millis(25),
            },
            None,
        )
        .expect("start observer coordinator");
        let first = coordinator.subscribe();
        let second = coordinator.subscribe();
        let undrained = coordinator.subscribe();
        let disconnected = coordinator.subscribe();
        drop(disconnected);
        std::thread::sleep(Duration::from_millis(100));

        let fixtures = [
            (4721, 70, 80, 90, 0, 1),
            (4722, 700, 800, 900, 0, 2),
            (4723, 7_000, 8_000, 9_000, 9, 3),
        ];
        for (index, (version, units, nanites, quicksilver, reality, x)) in
            fixtures.into_iter().enumerate()
        {
            let previous = (0, 9, 8, 7, 2, 4);
            std::fs::write(
                &path,
                super::tests::save_json_full(
                    version,
                    reality,
                    x,
                    units,
                    nanites,
                    quicksilver,
                    Some(previous),
                ),
            )
            .unwrap();
            let expected = PlayerState::new(
                GalacticAddress::new(x, 0, 0, 1, 0, reality),
                reality,
                Some(GalacticAddress::new(9, 8, 7, 2, 4, 0)),
                None,
                units,
                nanites,
                quicksilver,
            );
            for receiver in [&first, &second] {
                let event = super::tests::wait_for_event(receiver);
                assert_eq!(event.update.save_version, version);
                assert_eq!(event.update.player_state, expected);
            }
            assert_eq!(index, version as usize - 4721);
        }
        for (version, units, nanites, quicksilver, reality, x) in fixtures {
            let event = undrained.recv_timeout(Duration::from_secs(1)).unwrap();
            assert_eq!(event.update.save_version, version);
            assert_eq!(
                event.update.player_state,
                PlayerState::new(
                    GalacticAddress::new(x, 0, 0, 1, 0, reality),
                    reality,
                    Some(GalacticAddress::new(9, 8, 7, 2, 4, 0)),
                    None,
                    units,
                    nanites,
                    quicksilver,
                )
            );
        }
        let late = coordinator.subscribe();
        assert!(
            matches!(late.try_recv(), Err(mpsc::TryRecvError::Empty)),
            "late subscribers receive no history"
        );
        let registered = lock_observers(&coordinator.observers);
        assert_eq!(
            registered.len(),
            4,
            "only active subscribers remain registered"
        );
        drop(registered);
        drop(coordinator);
        assert!(matches!(
            first.recv_timeout(Duration::from_secs(1)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        assert!(matches!(
            second.recv_timeout(Duration::from_secs(1)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        assert!(matches!(
            late.recv_timeout(Duration::from_secs(1)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    #[test]
    fn test_drop_waits_for_inflight_cache_writer_and_update_publication() {
        let (_directory, path, model) = super::additional_tests::path_fixture(7);
        let cache = path.with_extension("rkyv");
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let coordinator = LiveSaveCoordinator::start_with_writer(
            Arc::clone(&model),
            WatchConfig {
                save_path: path.clone(),
                debounce: Duration::from_millis(25),
            },
            Some(cache.clone()),
            move |data, target| {
                started_tx.send(()).unwrap();
                release_rx
                    .recv_timeout(Duration::from_secs(5))
                    .map_err(|error| {
                        nms_cache::CacheError::Io(std::io::Error::other(format!(
                            "test writer barrier release timed out: {error}"
                        )))
                    })?;
                nms_cache::write_cache(data, target)
            },
        )
        .expect("start lifecycle coordinator");
        let release_guard = super::tests::ReleaseBarrier(release_tx.clone());
        let events = coordinator.subscribe();
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(&path, super::tests::save_json(70)).unwrap();
        started_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("first writer entered barrier");

        let (drop_tx, drop_rx) = mpsc::channel();
        let drop_thread = std::thread::spawn(move || {
            drop(coordinator);
            drop_tx.send(()).unwrap();
        });
        let drop_before_release = drop_rx.recv_timeout(Duration::from_millis(100));
        // Release before any assertions, so this test cannot strand Drop.
        release_tx.send(()).unwrap();
        drop(release_guard);
        assert!(
            matches!(drop_before_release, Err(mpsc::RecvTimeoutError::Timeout)),
            "coordinator drop joins the in-flight write"
        );
        drop_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("coordinator drop completes after writer release");
        drop_thread
            .join()
            .expect("coordinator drop thread completes");
        assert_eq!(
            events
                .recv_timeout(Duration::from_secs(1))
                .unwrap()
                .update
                .player_state
                .units,
            70
        );
        assert!(matches!(
            events.recv_timeout(Duration::from_secs(1)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        assert_eq!(
            nms_cache::read_cache(&cache)
                .unwrap()
                .player_state
                .unwrap()
                .units,
            70
        );
        assert_eq!(
            model.blocking_read().player_state.as_ref().unwrap().units,
            70
        );
    }
}

#[cfg(test)]
mod full_update_component_tests {
    use super::*;
    use nms_core::address::GalacticAddress;
    use nms_core::delta::{SaveDelta, SaveUpdate};
    use nms_core::player::{BaseType, PlayerBase, PlayerState};
    use nms_core::system::{Planet, System};
    use nms_graph::spatial::SystemId;

    fn address(x: i16, reality: u8) -> nms_core::address::GalacticAddress {
        nms_core::address::GalacticAddress::new(x, 0, 0, 1, 0, reality)
    }

    fn address_with_system(x: i16, solar_system_index: u16, reality: u8) -> GalacticAddress {
        GalacticAddress::new(x, 0, 0, solar_system_index, 0, reality)
    }

    fn atlas_system(name: &str, x: i16, reality: u8) -> System {
        System::new(
            address(x, reality),
            Some(name.into()),
            None,
            None,
            vec![Planet::new(
                0,
                None,
                None,
                false,
                Some(format!("{name} I")),
                None,
            )],
        )
    }

    fn base(name: &str, reality: u8) -> PlayerBase {
        PlayerBase::new(
            name.into(),
            BaseType::HomePlanetBase,
            address(10, reality),
            [1.0, 2.0, 3.0],
            Some("owner".into()),
        )
    }

    fn golden_atlas(player_state: PlayerState, selected: u8) -> GalaxyModel {
        let mut model = GalaxyModel::new();
        model.insert_system(System::new(
            address(1, 0),
            Some("Old Euclid".into()),
            None,
            None,
            vec![
                Planet::new(0, None, None, false, Some("Old Euclid I".into()), None),
                Planet::new(1, None, None, true, Some("New moon".into()), Some(55)),
            ],
        ));
        model.insert_system(atlas_system("Old Eissentam", 2, 9));
        model.insert_system(atlas_system("New Euclid", 5, 0));
        model.insert_base(base("Euclid Base", 0));
        model.insert_base(base("Eissentam Base", 9));
        model.insert_base(base("New Base", 0));
        model.player_state = Some(player_state);
        model.set_active_galaxy(selected);
        model.build_edges(nms_graph::EdgeStrategy::default());
        model
    }

    type EdgeRow = (String, String, u64);

    fn normalized_edge_rows(model: &GalaxyModel) -> Vec<EdgeRow> {
        let mut rows = model
            .graph
            .edge_indices()
            .map(|edge| {
                let (left, right) = model.graph.edge_endpoints(edge).unwrap();
                let mut left = format!("{:?}", model.graph.node_weight(left).unwrap());
                let mut right = format!("{:?}", model.graph.node_weight(right).unwrap());
                if left > right {
                    std::mem::swap(&mut left, &mut right);
                }
                (
                    left,
                    right,
                    model.graph.edge_weight(edge).unwrap().to_bits(),
                )
            })
            .collect::<Vec<_>>();
        rows.sort();
        rows
    }

    fn literal_edge_rows(edges: &[(SystemId, SystemId, f64)]) -> Vec<EdgeRow> {
        let mut rows = edges
            .iter()
            .map(|(left, right, weight)| {
                let mut left = format!("{left:?}");
                let mut right = format!("{right:?}");
                if left > right {
                    std::mem::swap(&mut left, &mut right);
                }
                (left, right, weight.to_bits())
            })
            .collect::<Vec<_>>();
        rows.sort();
        rows
    }

    fn assert_whole_atlas(actual: &GalaxyModel, expected: &GalaxyModel, exact_node_ids: bool) {
        assert_whole_atlas_with_edges(actual, expected, exact_node_ids, None);
    }

    fn assert_whole_atlas_with_edges(
        actual: &GalaxyModel,
        expected: &GalaxyModel,
        exact_node_ids: bool,
        expected_edge_rows: Option<Vec<EdgeRow>>,
    ) {
        assert_eq!(actual.systems, expected.systems);
        assert_eq!(actual.planets, expected.planets);
        assert_eq!(actual.bases, expected.bases);
        assert_eq!(actual.name_index, expected.name_index);
        assert_eq!(actual.biome_index, expected.biome_index);
        assert_eq!(actual.address_to_id, expected.address_to_id);
        assert_eq!(actual.player_state, expected.player_state);
        assert_eq!(actual.active_galaxy, expected.active_galaxy);
        let markers = |model: &GalaxyModel| {
            model
                .systems
                .keys()
                .filter(|id| model.is_player_placeholder(id))
                .copied()
                .collect::<std::collections::HashSet<_>>()
        };
        assert_eq!(markers(actual), markers(expected));
        let spatial_keys = |model: &GalaxyModel| {
            model
                .spatial
                .keys()
                .copied()
                .collect::<std::collections::HashSet<_>>()
        };
        assert_eq!(spatial_keys(actual), spatial_keys(expected));
        let spatial_rows = |model: &GalaxyModel| {
            let mut rows = model
                .spatial
                .iter()
                .flat_map(|(galaxy, tree)| {
                    tree.iter().map(|point| {
                        (
                            *galaxy,
                            point.id.reality_index(),
                            point.id.system_address(),
                            point.point.map(f64::to_bits),
                        )
                    })
                })
                .collect::<Vec<_>>();
            rows.sort();
            rows
        };
        assert_eq!(spatial_rows(actual), spatial_rows(expected));
        assert_eq!(actual.node_map.len(), expected.node_map.len());
        for id in expected.node_map.keys() {
            assert!(actual.node_map.contains_key(id), "node-map key {id:?}");
        }
        if exact_node_ids {
            assert_eq!(actual.node_map, expected.node_map);
        }
        assert!(
            actual
                .node_map
                .iter()
                .all(|(id, node)| actual.graph.node_weight(*node) == Some(id))
        );
        assert!(
            expected
                .node_map
                .iter()
                .all(|(id, node)| expected.graph.node_weight(*node) == Some(id))
        );
        assert_eq!(actual.graph.node_count(), expected.graph.node_count());
        assert_eq!(
            normalized_edge_rows(actual),
            expected_edge_rows.unwrap_or_else(|| normalized_edge_rows(expected))
        );
        for galaxy in [0, 9] {
            assert_eq!(
                actual.spatial[&galaxy].size(),
                expected.spatial[&galaxy].size()
            );
        }
    }

    fn assert_cache_roundtrip(
        data: &CacheData,
        expected: &GalaxyModel,
        version: u32,
        path: &Path,
        rebuilt_edges: &[(SystemId, SystemId, f64)],
    ) {
        let expected_data = nms_cache::extract_cache_data(expected, version);
        super::tests::assert_cache_snapshot_eq(data, &expected_data);
        nms_cache::write_cache(data, path).expect("write actual coordinator cache snapshot");
        let checked = nms_cache::read_cache(path).expect("checked-read written coordinator cache");
        super::tests::assert_cache_snapshot_eq(&checked, &expected_data);
        let rebuilt = nms_cache::rebuild_model(&checked);
        assert_whole_atlas_with_edges(
            &rebuilt,
            expected,
            false,
            Some(literal_edge_rows(rebuilt_edges)),
        );
        assert_eq!(rebuilt.player_state, expected.player_state);
        assert_eq!(rebuilt.active_galaxy, expected.active_galaxy);
        assert_eq!(checked.save_version, version);
    }

    #[test]
    fn test_added_system_default_edges_match_full_rebuild_consumers_and_topology() {
        let address = |voxel_x, solar_system_index, reality| {
            address_with_system(voxel_x, solar_system_index, reality)
        };
        let system =
            |name: &str, location| System::new(location, Some(name.into()), None, None, vec![]);
        let a = address(0, 1, 0);
        let b = address(4, 2, 0);
        let c = address(2, 3, 0);
        let foreign = address(2, 3, 9);
        let a_id = SystemId::from_address(&a);
        let b_id = SystemId::from_address(&b);
        let c_id = SystemId::from_address(&c);

        let mut incrementally_updated = GalaxyModel::new();
        incrementally_updated.insert_system(system("A", a));
        incrementally_updated.insert_system(system("B", b));
        incrementally_updated.insert_system(system("Foreign decoy", foreign));
        incrementally_updated.build_edges(nms_graph::EdgeStrategy::default());
        let update = SaveUpdate {
            delta: SaveDelta {
                new_systems: vec![system("C", c)],
                ..SaveDelta::empty()
            },
            player_state: PlayerState::new(a, 0, None, None, 7, 8, 9),
            save_version: 4720,
        };
        apply_and_snapshot(
            &mut incrementally_updated,
            &update,
            &DiscoveryNames::default(),
            false,
        );

        let mut rebuilt = GalaxyModel::new();
        rebuilt.insert_system(system("A", a));
        rebuilt.insert_system(system("B", b));
        rebuilt.insert_system(system("C", c));
        rebuilt.insert_system(system("Foreign decoy", foreign));
        rebuilt.player_state = Some(update.player_state.clone());
        rebuilt.build_edges(nms_graph::EdgeStrategy::default());

        let route_projection = |model: &GalaxyModel| {
            let route = model.shortest_path(a_id, c_id).expect("same-galaxy route");
            (
                route
                    .hops
                    .iter()
                    .map(|hop| (hop.system_id, hop.leg_distance_ly, hop.cumulative_ly))
                    .collect::<Vec<_>>(),
                route.total_distance_ly,
            )
        };
        assert_eq!(
            route_projection(&incrementally_updated),
            route_projection(&rebuilt)
        );
        assert_eq!(
            route_projection(&incrementally_updated),
            (vec![(a_id, 0.0, 0.0), (c_id, 800.0, 800.0)], 800.0),
            "same-galaxy direct fallback remains the literal 800ly A→C route"
        );
        assert_eq!(
            incrementally_updated
                .reachable_systems(a_id, 800.0)
                .expect("live radius query"),
            rebuilt
                .reachable_systems(a_id, 800.0)
                .expect("rebuilt radius query"),
            "map-based reachability remains equivalent even when graph topology differs"
        );
        assert_eq!(
            incrementally_updated
                .reachable_systems(a_id, 800.0)
                .unwrap(),
            vec![a_id, b_id, c_id],
            "the literal 800ly radius reaches A, C and B via spatial radius queries"
        );
        let full_rebuild_edges = normalized_edge_rows(&rebuilt);
        assert_eq!(
            full_rebuild_edges,
            literal_edge_rows(&[
                (a_id, b_id, 1_600.0),
                (a_id, c_id, 800.0),
                (b_id, c_id, 800.0),
            ]),
            "full default KNN-10 rebuild connects all three same-galaxy systems"
        );
        assert_eq!(
            normalized_edge_rows(&incrementally_updated),
            full_rebuild_edges,
            "application update graph must match a full rebuild"
        );
    }

    #[test]
    fn test_no_node_update_preserves_existing_custom_edges() {
        let a = address_with_system(0, 1, 0);
        let b = address_with_system(4, 2, 0);
        let a_id = SystemId::from_address(&a);
        let b_id = SystemId::from_address(&b);
        let mut model = GalaxyModel::new();
        model.insert_system(System::new(a, Some("A".into()), None, None, vec![]));
        model.insert_system(System::new(b, Some("B".into()), None, None, vec![]));
        model.build_edges(nms_graph::EdgeStrategy::WarpRange { max_ly: 1.0 });
        model.player_state = Some(PlayerState::new(a, 0, None, None, 7, 8, 9));
        let before = normalized_edge_rows(&model);
        assert!(before.is_empty());

        let update = SaveUpdate {
            delta: SaveDelta::empty(),
            player_state: PlayerState::new(a, 0, None, None, 70, 80, 90),
            save_version: 4721,
        };
        apply_and_snapshot(&mut model, &update, &DiscoveryNames::default(), false);

        assert_eq!(model.system_count(), 2);
        assert_eq!(model.player_state.as_ref().unwrap().units, 70);
        assert_eq!(normalized_edge_rows(&model), before);
        assert!(model.node_map.contains_key(&a_id));
        assert!(model.node_map.contains_key(&b_id));
    }

    #[test]
    fn test_typed_full_update_adds_atlas_and_preserves_complete_state_and_selection() {
        let mut model = GalaxyModel::new();
        let old_euclid = System::new(
            address(1, 0),
            Some("Old Euclid".into()),
            None,
            None,
            vec![Planet::new(
                0,
                None,
                None,
                false,
                Some("Old Euclid I".into()),
                None,
            )],
        );
        model.insert_system(old_euclid);
        model.insert_system(atlas_system("Old Eissentam", 2, 9));
        model.insert_base(base("Euclid Base", 0));
        model.insert_base(base("Eissentam Base", 9));
        model.set_active_galaxy(7);
        model.player_state = Some(PlayerState::new(
            address(1, 0),
            0,
            Some(address(3, 0)),
            Some(address(4, 9)),
            10,
            20,
            30,
        ));

        let added_system = atlas_system("New Euclid", 5, 0);
        let existing_id = SystemId::from_address(&address(1, 0));
        let added_planet = Planet::new(1, None, None, true, Some("New moon".into()), Some(55));
        let added_base = base("New Base", 0);
        let full_state = PlayerState::new(
            address(1, 0),
            0,
            Some(address(6, 0)),
            Some(address(7, 9)),
            101,
            202,
            303,
        );
        let update = SaveUpdate {
            delta: SaveDelta {
                new_systems: vec![added_system.clone()],
                new_planets: vec![(existing_id, added_planet.clone())],
                new_bases: vec![added_base.clone()],
                ..SaveDelta::empty()
            },
            player_state: full_state.clone(),
            save_version: 5011,
        };
        let (notes, names_changed, snapshot) =
            apply_and_snapshot(&mut model, &update, &DiscoveryNames::default(), true);
        assert!(!names_changed);
        assert_eq!(
            notes,
            vec![
                "  New system: New Euclid (1 planet)",
                "  New scan: \"New moon\" (?) in Old Euclid",
                "  New base: New Base",
            ]
        );
        assert_eq!(
            model.active_galaxy, 7,
            "same physical galaxy retains selection"
        );
        assert_eq!(model.player_state, Some(full_state.clone()));
        let expected_first = golden_atlas(full_state.clone(), 7);
        assert_whole_atlas(&model, &expected_first, true);
        assert_eq!(
            model
                .systems
                .get(&SystemId::from_address(&added_system.address)),
            Some(&added_system)
        );
        assert_eq!(model.planets.get(&(existing_id, 1)), Some(&added_planet));
        assert_eq!(model.bases.get("new base"), Some(&added_base));
        let snapshot = snapshot.expect("cache snapshot requested");
        let directory = tempfile::tempdir().expect("isolated cache round-trip directory");
        let cache_path = directory.path().join("first.rkyv");
        let old_id = SystemId::from_address(&address(1, 0));
        let new_id = SystemId::from_address(&address(5, 0));
        assert_cache_roundtrip(
            &snapshot,
            &expected_first,
            5011,
            &cache_path,
            &[(old_id, new_id, 1_600.0)],
        );

        let cross_state = PlayerState::new(
            address(2, 9),
            9,
            Some(address(8, 0)),
            Some(address(9, 9)),
            404,
            505,
            606,
        );
        let cross = SaveUpdate {
            delta: SaveDelta::empty(),
            player_state: cross_state.clone(),
            save_version: 5012,
        };
        let (_, names_changed, snapshot) =
            apply_and_snapshot(&mut model, &cross, &DiscoveryNames::default(), true);
        assert!(!names_changed);
        assert_eq!(
            model.active_galaxy, 9,
            "cross-galaxy update selects incoming galaxy"
        );
        assert_eq!(model.player_state, Some(cross_state.clone()));
        let expected_cross = golden_atlas(cross_state, 9);
        assert_whole_atlas(&model, &expected_cross, true);
        let snapshot = snapshot.unwrap();
        let cache_path = directory.path().join("cross.rkyv");
        assert_cache_roundtrip(
            &snapshot,
            &expected_cross,
            5012,
            &cache_path,
            &[(old_id, new_id, 1_600.0)],
        );
    }

    #[test]
    fn test_empty_delta_full_update_preserves_atlas_and_snapshots_complete_player_state() {
        let full_address = |ssi, planet, reality| {
            nms_core::address::GalacticAddress::new(0, 0, 0, ssi, planet, reality)
        };
        let state = PlayerState::new(
            full_address(2, 5, 0),
            0,
            Some(full_address(4, 0, 0)),
            Some(full_address(8, 0, 9)),
            901,
            902,
            903,
        );
        let initial_state = PlayerState::new(
            full_address(1, 0, 0),
            0,
            Some(full_address(6, 0, 0)),
            Some(full_address(7, 0, 9)),
            31,
            32,
            33,
        );
        let update = SaveUpdate {
            delta: SaveDelta::empty(),
            player_state: state.clone(),
            save_version: 5013,
        };

        let make_atlas = |player_state: PlayerState| {
            let mut model = GalaxyModel::new();
            let d1 = full_address(1, 0, 0);
            let i9 = full_address(2, 0, 9);
            model.insert_system(System::new(
                d1,
                Some("D1 Euclid".into()),
                None,
                None,
                vec![Planet::new(
                    0,
                    None,
                    None,
                    false,
                    Some("D1 Prime".into()),
                    None,
                )],
            ));
            model.insert_system(System::new(
                i9,
                Some("I9 Eissentam".into()),
                None,
                None,
                vec![Planet::new(
                    0,
                    None,
                    None,
                    false,
                    Some("I9 Prime".into()),
                    None,
                )],
            ));
            model.insert_base(base("D1 Base", 0));
            model.insert_base(base("I9 Base", 9));
            model.player_state = Some(player_state);
            model.set_active_galaxy(9);
            model
        };

        let mut without_cache = make_atlas(initial_state.clone());
        let (notes, names_changed, snapshot) = apply_and_snapshot(
            &mut without_cache,
            &update,
            &DiscoveryNames::default(),
            false,
        );
        assert!(!names_changed);
        assert!(notes.is_empty());
        assert!(snapshot.is_none());
        let mut expected_without_cache = make_atlas(state.clone());
        expected_without_cache.insert_player_placeholder(full_address(2, 0, 0));
        expected_without_cache.build_edges(nms_graph::EdgeStrategy::default());
        assert_whole_atlas(&without_cache, &expected_without_cache, false);
        assert_eq!(without_cache.player_state, Some(state.clone()));

        let mut with_cache = make_atlas(initial_state);
        let (notes, names_changed, snapshot) =
            apply_and_snapshot(&mut with_cache, &update, &DiscoveryNames::default(), true);
        assert!(!names_changed);
        assert!(notes.is_empty());
        assert_whole_atlas(&with_cache, &expected_without_cache, false);
        assert_eq!(with_cache.player_state, Some(state.clone()));
        let directory = tempfile::tempdir().expect("empty-delta cache round-trip directory");
        let cache_path = directory.path().join("empty-delta.rkyv");
        assert_cache_roundtrip(
            &snapshot.expect("cache-enabled full update snapshots the complete model"),
            &expected_without_cache,
            5013,
            &cache_path,
            &[(
                SystemId::from_address(&full_address(1, 0, 0)),
                SystemId::from_address(&full_address(2, 0, 0)),
                264.682_872_8,
            )],
        );
    }
}
