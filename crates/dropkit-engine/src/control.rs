use crate::{Code, Problem, Result};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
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
    pub(crate) protected: Arc<Vec<std::path::PathBuf>>,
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
            protected: Arc::default(),
            stamps: Arc::default(),
            id: None,
        }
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
