//! Polls `<horizon>/horizon-mod-data/journeymap_webmap/` for live WASM mod snapshots and regions.

use journeymap_webmap_core::{PendingAction, RegionSnapshot, SnapshotEnvelope, WebMapState};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const EPOCH_MS_THRESHOLD: u64 = 1_000_000_000_000;

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(EPOCH_MS_THRESHOLD, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[derive(Debug)]
pub struct DataDirWatcher {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl DataDirWatcher {
    #[must_use]
    pub fn start(data_dir: PathBuf, state: Arc<RwLock<WebMapState>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("jm-webmap-watcher".to_string())
            .spawn(move || {
                let mut mtimes: HashMap<PathBuf, SystemTime> = HashMap::new();
                while !stop_flag.load(Ordering::Relaxed) {
                    sync_once(&data_dir, &state, &mut mtimes);
                    thread::sleep(Duration::from_millis(120));
                }
            })
            .ok();
        Self { stop, handle }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for DataDirWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn file_modified_changed(path: &Path, cache: &mut HashMap<PathBuf, SystemTime>) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let Ok(mtime) = meta.modified() else {
        return false;
    };
    if cache.get(path).copied() == Some(mtime) {
        return false;
    }
    cache.insert(path.to_path_buf(), mtime);
    true
}

pub fn sync_once(
    data_dir: &Path,
    state: &Arc<RwLock<WebMapState>>,
    mtimes: &mut HashMap<PathBuf, SystemTime>,
) {
    let state_path = data_dir.join("state.json");
    if file_modified_changed(&state_path, mtimes)
        && let Ok(bytes) = std::fs::read(&state_path)
        && let Ok(env) = serde_json::from_slice::<SnapshotEnvelope>(&bytes)
        && let Ok(mut guard) = state.write()
    {
        guard.world_dir = Some(data_dir.to_path_buf());
        guard.apply_snapshot(env);
    }

    let regions_root = data_dir.join("regions");
    if regions_root.is_dir()
        && let Ok(dims) = std::fs::read_dir(&regions_root)
    {
        for dim_entry in dims.flatten() {
            let dim_dir = dim_entry.path();
            if !dim_dir.is_dir() {
                continue;
            }
            if let Ok(files) = std::fs::read_dir(&dim_dir) {
                for f in files.flatten() {
                    let p = f.path();
                    if p.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    if file_modified_changed(&p, mtimes)
                        && let Ok(bytes) = std::fs::read(&p)
                        && let Ok(mut region_snap) = serde_json::from_slice::<RegionSnapshot>(&bytes)
                        && let Ok(mut guard) = state.write()
                    {
                        if region_snap.updated_ms < EPOCH_MS_THRESHOLD {
                            region_snap.updated_ms = now_epoch_ms();
                        }
                        guard.apply_region_snapshot(region_snap);
                    }
                }
            }
        }
    }

    let log_path = data_dir.join("journeymap.log");
    if log_path.is_file()
        && let Ok(mut guard) = state.write()
    {
        guard.log_file = Some(log_path);
    }

    // Flush any queued /action/{type} requests for the WASM mod to consume.
    let pending: Vec<PendingAction> = if let Ok(mut guard) = state.write() {
        if guard.pending_actions.is_empty() {
            Vec::new()
        } else {
            std::mem::take(&mut guard.pending_actions)
        }
    } else {
        Vec::new()
    };

    if !pending.is_empty() {
        let cmd_path = data_dir.join("commands.json");
        let mut combined = std::fs::read(&cmd_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<PendingAction>>(&b).ok())
            .unwrap_or_default();
        combined.extend(pending);
        if let Ok(json) = serde_json::to_vec_pretty(&combined) {
            let tmp = data_dir.join("commands.json.tmp");
            if std::fs::write(&tmp, &json).is_ok() {
                let _ = std::fs::rename(&tmp, &cmd_path);
            }
        }
    }
}
