//! Runs conversions and tools in the background, a few at a time, and keeps every window up to
//! date through the `jobs` event.

use forma_core::tools::{Outcome, ToolRequest};
use forma_core::{Ctx, Error, Format};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub source: Option<PathBuf>,
    pub progress: f64,
    pub status: Status,
    pub outputs: Vec<PathBuf>,
    pub error: Option<String>,
    pub needs_ffmpeg: bool,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: u64,
    pub title: String,
    pub kind: String,
    pub items: Vec<Item>,
    pub started: u64,
    pub finished: Option<u64>,
}

impl Batch {
    fn running(&self) -> bool {
        self.items
            .iter()
            .any(|i| matches!(i.status, Status::Queued | Status::Running))
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct Jobs {
    app: AppHandle,
    batches: Mutex<Vec<Batch>>,
    cancels: Mutex<HashMap<u64, CancellationToken>>,
    gate: Mutex<Arc<Semaphore>>,
    next: AtomicU64,
    last_emit: Mutex<Instant>,
}

impl Jobs {
    pub fn new(app: AppHandle, parallel: usize) -> Self {
        Jobs {
            app,
            batches: Mutex::new(Vec::new()),
            cancels: Mutex::new(HashMap::new()),
            gate: Mutex::new(Arc::new(Semaphore::new(parallel.max(1)))),
            next: AtomicU64::new(1),
            last_emit: Mutex::new(Instant::now() - Duration::from_secs(1)),
        }
    }

    pub fn set_parallel(&self, n: usize) {
        *self.gate.lock() = Arc::new(Semaphore::new(n.max(1)));
    }

    pub fn snapshot(&self) -> Vec<Batch> {
        self.batches.lock().clone()
    }

    fn emit(&self, force: bool) {
        {
            let mut last = self.last_emit.lock();
            if !force && last.elapsed() < Duration::from_millis(90) {
                return;
            }
            *last = Instant::now();
        }
        let _ = self.app.emit("jobs", self.snapshot());
    }

    fn update(&self, batch: u64, item: usize, force: bool, f: impl FnOnce(&mut Item)) {
        {
            let mut batches = self.batches.lock();
            if let Some(b) = batches.iter_mut().find(|b| b.id == batch) {
                if let Some(i) = b.items.get_mut(item) {
                    f(i);
                }
                if !b.running() && b.finished.is_none() {
                    b.finished = Some(now());
                }
            }
        }
        self.emit(force);
    }

    fn start_batch(&self, title: String, kind: &str, items: Vec<Item>) -> (u64, CancellationToken) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let token = CancellationToken::new();
        self.cancels.lock().insert(id, token.clone());
        let mut batches = self.batches.lock();
        batches.insert(
            0,
            Batch {
                id,
                title,
                kind: kind.into(),
                items,
                started: now(),
                finished: None,
            },
        );
        // Keep the activity list bounded.
        while batches.len() > 60 {
            let gone = batches.pop().map(|b| b.id);
            if let Some(g) = gone {
                self.cancels.lock().remove(&g);
            }
        }
        drop(batches);
        crate::windows::show_island(&self.app);
        self.emit(true);
        (id, token)
    }

    fn item(name: String, source: Option<PathBuf>) -> Item {
        Item {
            name,
            source,
            progress: 0.0,
            status: Status::Queued,
            outputs: Vec::new(),
            error: None,
            needs_ffmpeg: false,
            text: None,
        }
    }

    fn settings(&self) -> forma_core::Settings {
        self.app
            .state::<crate::State>()
            .settings
            .lock()
            .engine
            .clone()
    }

    fn finish(&self, id: u64, index: usize, result: forma_core::Result<Outcome>) {
        self.update(id, index, true, |it| match result {
            Ok(o) => {
                it.status = Status::Done;
                it.progress = 1.0;
                it.outputs = o.outputs;
                it.text = o.text;
            }
            Err(Error::Cancelled) => it.status = Status::Cancelled,
            Err(e) => {
                it.status = Status::Failed;
                it.needs_ffmpeg = matches!(e, Error::NeedsFfmpeg);
                it.error = Some(e.to_string());
            }
        });
    }

    fn spawn(
        self: &Arc<Self>,
        id: u64,
        index: usize,
        token: CancellationToken,
        work: impl FnOnce(Ctx) -> tauri::async_runtime::JoinHandle<forma_core::Result<Outcome>>
        + Send
        + 'static,
    ) {
        let jobs = self.clone();
        let gate = self.gate.lock().clone();
        tauri::async_runtime::spawn(async move {
            let _permit = tokio::select! {
                p = gate.acquire_owned() => p.ok(),
                _ = token.cancelled() => None,
            };
            if token.is_cancelled() {
                jobs.finish(id, index, Err(Error::Cancelled));
                return;
            }
            jobs.update(id, index, true, |it| it.status = Status::Running);
            let progress_jobs = jobs.clone();
            let ctx = Ctx::new(jobs.settings(), token, move |p| {
                progress_jobs.update(id, index, false, |it| it.progress = p)
            });
            let result = match work(ctx).await {
                Ok(r) => r,
                Err(e) => Err(Error::msg(format!("The job stopped unexpectedly: {e}"))),
            };
            jobs.finish(id, index, result);
        });
    }

    pub fn convert(self: &Arc<Self>, files: Vec<PathBuf>, target: Format) -> u64 {
        let items = files
            .iter()
            .map(|f| Self::item(forma_core::error::file_name(f), Some(f.clone())))
            .collect();
        let (id, token) = self.start_batch(format!("To {}", target.label()), "convert", items);
        for (i, f) in files.into_iter().enumerate() {
            self.spawn(id, i, token.clone(), move |ctx| {
                tauri::async_runtime::spawn(async move {
                    forma_core::convert::convert(&f, target, &ctx)
                        .await
                        .map(Outcome::from)
                })
            });
        }
        id
    }

    pub fn tool(self: &Arc<Self>, request: ToolRequest) -> u64 {
        let inputs = request.inputs();
        let name = match inputs.as_slice() {
            [one] => forma_core::error::file_name(one),
            many => format!("{} files", many.len()),
        };
        let (id, token) = self.start_batch(
            request.title().to_string(),
            &request.id(),
            vec![Self::item(name, inputs.first().cloned())],
        );
        let app = self.app.clone();
        self.spawn(id, 0, token, move |ctx| {
            tauri::async_runtime::spawn(async move {
                let is_checksum = matches!(request, ToolRequest::Checksum { .. });
                let out = forma_core::tools::run(request, &ctx).await;
                if let (true, Ok(Outcome { text: Some(t), .. })) = (is_checksum, &out) {
                    use tauri_plugin_clipboard_manager::ClipboardExt;
                    let _ = app.clipboard().write_text(t.clone());
                }
                out
            })
        });
        id
    }

    pub fn cancel(&self, id: Option<u64>) {
        let cancels = self.cancels.lock();
        match id {
            Some(id) => {
                if let Some(t) = cancels.get(&id) {
                    t.cancel();
                }
            }
            None => cancels.values().for_each(|t| t.cancel()),
        }
    }

    pub fn clear(&self) {
        let mut batches = self.batches.lock();
        batches.retain(|b| b.running());
        let keep: Vec<u64> = batches.iter().map(|b| b.id).collect();
        drop(batches);
        self.cancels.lock().retain(|k, _| keep.contains(k));
        self.emit(true);
    }

    pub fn any_running(&self) -> bool {
        self.batches.lock().iter().any(Batch::running)
    }
}
