//! A single dispatch lock serializes reservations, transitions and cancellation.
use crate::{
    Code, Problem, Result,
    control::Control,
    execute,
    model::{Failure, Outcome, Request, Status, Task, now},
    storage::Store,
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use uuid::Uuid;

type Notify = dyn Fn(Option<Status>) + Send + Sync;
/// Only changed tasks cross IPC. Membership is sent only when the list changes.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delta {
    pub cursor: u64,
    pub order: Option<Vec<String>>,
    pub updates: Vec<Task>,
    pub storage_error: Option<Problem>,
}

struct Slot {
    revision: u64,
    task: Task,
    control: Control,
    last: Option<Instant>,
}
struct State {
    revision: u64,
    membership: u64,
    store: Store,
    slots: VecDeque<Slot>,
    limit: usize,
    paused: bool,
    closing: bool,
    storage_error: Option<Problem>,
}
#[derive(Clone)]
pub struct Scheduler {
    state: Arc<Mutex<State>>,
    notify: Arc<Notify>,
    rt: tokio::runtime::Handle,
    sources: Arc<Mutex<std::collections::HashSet<String>>>,
}

pub fn default_limit() -> usize {
    std::thread::available_parallelism().map_or(1, |x| (x.get() / 4).clamp(1, 3))
}

#[cfg(windows)]
fn free_mb() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: dwLength matches the exclusive output buffer.
    if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        mem.ullAvailPhys / (1024 * 1024)
    } else {
        2048
    }
}
#[cfg(not(windows))]
fn free_mb() -> u64 {
    2048
}

impl State {
    fn pick(&self) -> Option<usize> {
        let running = self
            .slots
            .iter()
            .filter(|s| !s.task.status.done() && s.task.status != Status::Pending)
            .collect::<Vec<_>>();
        if self.paused
            || self.closing
            || self.storage_error.is_some()
            || running.len() >= self.limit
        {
            return None;
        }
        let cpu = running.iter().filter(|s| s.task.resources.cpu).count();
        let external = running.iter().filter(|s| s.task.resources.external).count();
        let reserved: u64 = running
            .iter()
            .map(|s| s.task.resources.memory_mb as u64)
            .sum();
        let budget = free_mb().saturating_sub(512).min(4096);
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                let r = s.task.resources;
                s.task.status == Status::Pending
                    && (!r.cpu || cpu < self.limit.min(2))
                    && (!r.external || external < 2)
                    && (running.is_empty() || reserved + r.memory_mb as u64 <= budget)
            })
            .max_by_key(|(i, s)| (s.task.request.priority, std::cmp::Reverse(*i)))
            .map(|x| x.0)
    }
    fn touch(&mut self, index: usize) {
        self.revision += 1;
        self.slots[index].revision = self.revision;
    }
    fn members_changed(&mut self) -> u64 {
        self.revision += 1;
        self.membership = self.revision;
        self.membership
    }
    fn persist(&mut self, index: usize) -> Result<()> {
        let task = &self.slots[index].task;
        self.store.save_many(std::slice::from_ref(task))?;
        self.touch(index);
        Ok(())
    }
}

impl Scheduler {
    pub fn new(
        store: Store,
        limit: usize,
        notify: impl Fn(Option<Status>) + Send + Sync + 'static,
    ) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                revision: 0,
                membership: 0,
                store,
                slots: VecDeque::new(),
                limit: limit.clamp(1, 8),
                paused: false,
                closing: false,
                storage_error: None,
            })),
            notify: Arc::new(notify),
            rt: tokio::runtime::Handle::current(),
            sources: Default::default(),
        }
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn with_store<T>(&self, f: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        f(&self.lock().store)
    }
    pub fn active(&self) -> Vec<Task> {
        self.lock().slots.iter().map(|s| s.task.clone()).collect()
    }
    pub fn is_idle(&self) -> bool {
        self.lock().slots.is_empty()
    }
    pub fn delta(&self, after: u64) -> Delta {
        let s = self.lock();
        let reset = after == 0 || after > s.revision;
        Delta {
            cursor: s.revision,
            order: (reset || s.membership > after)
                .then(|| s.slots.iter().map(|slot| slot.task.id.clone()).collect()),
            updates: s
                .slots
                .iter()
                .filter(|slot| reset || slot.revision > after)
                .map(|slot| slot.task.clone())
                .collect(),
            storage_error: s.storage_error.clone(),
        }
    }
    pub fn retry_storage(&self) -> Result<()> {
        let mut s = self.lock();
        if s.storage_error.is_none() {
            return Ok(());
        }
        // Flush terminal results before dropping their slots. Already published
        // files are never encoded again during this recovery operation.
        let tasks = s
            .slots
            .iter()
            .map(|slot| slot.task.clone())
            .collect::<Vec<_>>();
        s.store.save_many(&tasks)?;
        s.slots.retain(|slot| !slot.task.status.done());
        let version = s.members_changed();
        for slot in &mut s.slots {
            slot.revision = version;
        }
        s.storage_error = None;
        drop(s);
        (self.notify)(None);
        self.dispatch();
        Ok(())
    }
    pub fn storage_error(&self) -> Option<Problem> {
        self.lock().storage_error.clone()
    }
    pub fn paused(&self) -> bool {
        self.lock().paused
    }
    pub fn pause(&self, paused: bool) {
        self.lock().paused = paused;
        (self.notify)(None);
        if !paused {
            self.dispatch()
        }
    }
    pub fn set_limit(&self, n: usize) -> Result<()> {
        if !(1..=8).contains(&n) {
            return Err(Problem::invalid("concurrency 1–8"));
        }
        self.lock().limit = n;
        self.dispatch();
        Ok(())
    }
    pub fn protect_inputs(&self, files: &[std::path::PathBuf]) {
        let keys = files.iter().map(|p| crate::paths::key(p));
        self.sources
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .extend(keys);
    }
    pub fn submit(&self, req: Request, retry_of: Option<String>) -> Result<String> {
        self.submit_with_secrets(req, retry_of, Default::default())
    }
    pub fn submit_with_secrets(
        &self,
        req: Request,
        retry_of: Option<String>,
        secrets: crate::control::Secrets,
    ) -> Result<String> {
        let secrets = Arc::new(secrets);
        execute::validate(&req)?;
        let spec = req.plan.first()?.spec();
        let resources = req.plan.resources();
        let id = if req.plan.id == "single" && req.plan.active().count() == 1 {
            spec.id
        } else {
            "workflow"
        };
        let batch_id = Uuid::new_v4().to_string();
        let mut prototype = req;
        let files = std::mem::take(&mut prototype.files);
        self.protect_inputs(&files);
        let canonical = files
            .iter()
            .filter_map(|p| p.canonicalize().ok())
            .collect::<Vec<_>>();
        self.protect_inputs(&canonical);
        let destinations = Arc::new(Mutex::new(std::collections::HashSet::new()));
        let selections = if spec.group {
            vec![files]
        } else {
            files.into_iter().map(|p| vec![p]).collect()
        };
        if serde_json::to_vec(&prototype)?
            .len()
            .saturating_mul(selections.len())
            > 32 * 1024 * 1024
        {
            return Err(Problem::limit("batch parameters"));
        }
        let mut stamps = Vec::with_capacity(selections.len());
        let tasks = selections
            .into_iter()
            .map(|files| {
                let baseline = files
                    .iter()
                    .map(|p| crate::paths::Stamp::read(p))
                    .collect::<Vec<_>>();
                let input_bytes = baseline
                    .iter()
                    .filter_map(|s| s.as_ref().ok())
                    .map(|m| m.bytes())
                    .sum();
                stamps.push(Arc::new(baseline));
                Task {
                    id: Uuid::new_v4().to_string(),
                    batch_id: batch_id.clone(),
                    tool_id: id.into(),
                    request: Request {
                        files,
                        ..prototype.clone()
                    },
                    status: Status::Pending,
                    progress: None,
                    stage: "pending".into(),
                    step: 0,
                    created_at: now(),
                    started_at: None,
                    finished_at: None,
                    error: None,
                    outcome: Outcome::default(),
                    input_bytes,
                    resources,
                    retry_of: retry_of.clone(),
                }
            })
            .collect::<Vec<_>>();
        {
            let mut s = self.lock();
            if s.closing || s.slots.len() + tasks.len() > 5000 {
                return Err(Problem::new(Code::Busy, "queue capacity"));
            }
            if let Some(e) = &s.storage_error {
                return Err(e.clone());
            }
            s.store.save_many(&tasks)?;
            let revision = s.members_changed();
            for (sequence, (t, baseline)) in tasks.into_iter().zip(stamps).enumerate() {
                let weak = Arc::downgrade(&self.state);
                let id = t.id.clone();
                let notify = self.notify.clone();
                let mut control = Control::new(move |step, stage, ratio| {
                    if let Some(state) = weak.upgrade() {
                        let mut s = state.lock().unwrap_or_else(|p| p.into_inner());
                        if let Some(index) = s.slots.iter().position(|e| e.task.id == id) {
                            let slot = &mut s.slots[index];
                            let send = slot.task.stage != stage
                                || slot.task.step != step
                                || slot.last.is_none_or(|last| {
                                    last.elapsed() >= Duration::from_millis(150)
                                });
                            if send {
                                slot.task.stage = stage.into();
                                slot.task.progress = ratio;
                                slot.task.step = step;
                                slot.last = Some(Instant::now());
                                s.touch(index);
                                drop(s);
                                notify(None);
                            }
                        }
                    }
                });
                control.sequence = sequence;
                control.secrets = secrets.clone();
                control.sources = self.sources.clone();
                control.destinations = destinations.clone();
                control.stamps = baseline;
                control.id = Some(t.id.clone());
                s.slots.push_back(Slot {
                    revision,
                    task: t,
                    control,
                    last: None,
                });
            }
        }
        (self.notify)(None);
        self.dispatch();
        Ok(batch_id)
    }
    fn dispatch(&self) {
        loop {
            let (task, mut control) = {
                let mut s = self.lock();
                let Some(i) = s.pick() else { return };
                let mut started = s.slots[i].task.clone();
                if let Err(e) = started
                    .transition(Status::Preparing)
                    .and_then(|_| s.store.save_many(std::slice::from_ref(&started)))
                {
                    // Pending is still the durable and visible state. A retry can
                    // reserve this slot again without violating transitions.
                    s.storage_error = Some(e);
                    drop(s);
                    (self.notify)(None);
                    return;
                }
                s.slots[i].task = started.clone();
                s.touch(i);
                (started, s.slots[i].control.clone())
            };
            let queue = self.clone();
            self.rt.spawn_blocking(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    control.check()?;
                    {
                        let mut s = queue.lock();
                        let i = s
                            .slots
                            .iter()
                            .position(|slot| slot.task.id == task.id)
                            .ok_or_else(|| Problem::invalid("slot"))?;
                        control.check()?;
                        if free_mb() < u64::from(task.resources.memory_mb) / 2 {
                            return Err(Problem::limit("available memory"));
                        }
                        s.slots[i].task.transition(Status::Running)?;
                        s.persist(i)?;
                    }
                    (queue.notify)(None);
                    execute::execute(&task.request, &mut control)
                }))
                .unwrap_or_else(|_| {
                    Err(Problem::new(
                        Code::InternalError,
                        "processor panic contained",
                    ))
                });
                queue.finish(&task.id, result);
            });
        }
    }
    fn finish(&self, id: &str, res: Result<Outcome>) {
        let mut s = self.lock();
        let Some(i) = s.slots.iter().position(|x| x.task.id == id) else {
            return;
        };
        let slot = &mut s.slots[i];
        let cancelled = slot.task.status == Status::Cancelling;
        let status = if cancelled {
            Status::Cancelled
        } else if res.is_err() {
            Status::Failed
        } else {
            Status::Completed
        };
        if let Err(e) = slot.task.transition(status) {
            s.storage_error = Some(e);
            return;
        }
        match res {
            Ok(out) => slot.task.outcome = out,
            Err(e) => slot.task.error = Some(e),
        }
        let stop = status == Status::Failed && slot.task.request.plan.failure == Failure::StopBatch;
        let batch = slot.task.batch_id.clone();
        if let Err(e) = s.persist(i) {
            s.touch(i);
            s.storage_error = Some(e)
        } else {
            s.slots.remove(i);
            s.members_changed();
        }
        drop(s);
        if stop && let Err(e) = self.cancel(&batch, true) {
            tracing::warn!(code=?e.code,"batch cancellation failed");
        }
        (self.notify)(Some(status));
        self.dispatch()
    }
    pub fn cancel(&self, id: &str, batch: bool) -> Result<usize> {
        let mut s = self.lock();
        let mut n = 0;
        let mut cancelled = Vec::new();
        let revision = s.revision + 1;
        for slot in &mut s.slots {
            let t = &mut slot.task;
            if (if batch { &t.batch_id } else { &t.id }) != id
                || t.status.done()
                || !slot.control.cancel()
            {
                continue;
            }
            let pending = t.status == Status::Pending;
            t.transition(Status::Cancelling)?;
            n += 1;
            if pending {
                t.transition(Status::Cancelled)?
            }
            slot.revision = revision;
            cancelled.push(t.clone());
        }
        if !cancelled.is_empty() {
            s.members_changed();
            if let Err(e) = s.store.save_many(&cancelled) {
                s.storage_error = Some(e.clone());
                drop(s);
                (self.notify)(None);
                return Err(e);
            }
            // An earlier terminal snapshot may still be waiting for a storage retry.
            if s.storage_error.is_none() {
                s.slots.retain(|t| !t.task.status.done());
            }
        }
        drop(s);
        (self.notify)((n > 0).then_some(Status::Cancelled));
        Ok(n)
    }
    pub fn set_priority(&self, id: &str, priority: i8) -> Result<()> {
        if !(-5..=5).contains(&priority) {
            return Err(Problem::invalid("priority"));
        }
        let mut s = self.lock();
        let i = s
            .slots
            .iter()
            .position(|x| x.task.id == id && x.task.status == Status::Pending)
            .ok_or_else(|| Problem::new(Code::Busy, "task already started"))?;
        let old = s.slots[i].task.request.priority;
        s.slots[i].task.request.priority = priority;
        if let Err(e) = s.persist(i) {
            s.slots[i].task.request.priority = old;
            return Err(e);
        }
        drop(s);
        (self.notify)(None);
        self.dispatch();
        Ok(())
    }
    pub fn shutdown(&self) -> Result<()> {
        let mut s = self.lock();
        s.closing = true;
        let batches = s
            .slots
            .iter()
            .map(|slot| slot.task.batch_id.clone())
            .collect::<std::collections::HashSet<_>>();
        drop(s);
        for b in batches {
            self.cancel(&b, true)?;
        }
        Ok(())
    }
}
