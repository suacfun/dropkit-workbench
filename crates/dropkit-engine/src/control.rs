use crate::{Code, Problem, Result};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Mutex,
};
pub type Secrets = std::collections::HashMap<std::path::PathBuf, zeroize::Zeroizing<String>>;
type Listener = dyn Fn(usize, &str, Option<f64>) + Send + Sync;
/// 0 = running, 1 = cancelled, 2 = irreversible publication has begun.
#[derive(Clone)]
pub struct Control {
    state: Arc<AtomicU8>,
    listener: Arc<Listener>,
    pub step: usize,
    pub secrets: Arc<Secrets>,
    pub(crate) sequence: usize,
    pub(crate) sources: Arc<Mutex<HashSet<String>>>,
    pub(crate) destinations: Arc<Mutex<HashSet<String>>>,
    pub(crate) stamps: Arc<Vec<Result<crate::paths::Stamp>>>,
    pub(crate) id: Option<String>,
}
impl Default for Control {
    fn default() -> Self {
        Self::new(|_, _, _| {})
    }
}
impl Control {
    pub fn new(f: impl Fn(usize, &str, Option<f64>) + Send + Sync + 'static) -> Self {
        Self {
            state: Arc::default(),
            listener: Arc::new(f),
            step: 0,
            secrets: Arc::default(),
            sequence: 0,
            sources: Arc::default(),
            destinations: Arc::default(),
            stamps: Arc::default(),
            id: None,
        }
    }
    /// An explicit overwrite can replace a prior result, never another selected
    /// source or a sibling task's output in the same batch.
    pub(crate) fn publish(
        &self,
        tmp: &Path,
        dir: &Path,
        name: &str,
        req: &crate::model::Request,
    ) -> Result<Option<PathBuf>> {
        use crate::{model::Policy, paths};
        if req.policy != Policy::Overwrite {
            return paths::publish(tmp, dir, name, req.policy, &req.files);
        }
        paths::valid_leaf(name)?;
        paths::validate_path(dir)?;
        let dst = dir.join(name);
        let key = if dst.try_exists()? {
            paths::validate_path(&dst)?;
            paths::key(&dst.canonicalize()?)
        } else {
            paths::key(&dir.canonicalize()?.join(name))
        };
        let inputs = self.sources.lock().unwrap_or_else(|p| p.into_inner());
        if inputs.contains(&key)
            || inputs.contains(&paths::key(&dst))
            || !self
                .destinations
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(key)
        {
            return Err(Problem::new(
                Code::OutputConflict,
                "input or sibling result protected",
            ));
        }
        let result = paths::publish(tmp, dir, name, req.policy, &req.files);
        drop(inputs);
        result
    }
    pub fn password(&self, p: &std::path::Path) -> Option<&str> {
        self.secrets.get(p).map(|s| s.as_str())
    }
    pub fn cancel(&self) -> bool {
        self.state
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
    pub fn check(&self) -> Result<()> {
        if self.state.load(Ordering::SeqCst) == 1 {
            Err(Problem::new(Code::Cancelled, "cancelled"))
        } else {
            Ok(())
        }
    }
    pub fn update(&self, stage: &str, ratio: Option<f64>) -> Result<()> {
        self.check()?;
        (self.listener)(
            self.step,
            stage,
            ratio.filter(|x| x.is_finite()).map(|x| x.clamp(0., 1.)),
        );
        self.check()
    }
    pub fn commit(&self) -> Result<()> {
        self.state
            .compare_exchange(0, 2, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| ())
            .map_err(|_| Problem::new(Code::Cancelled, "publication blocked"))
    }
}
