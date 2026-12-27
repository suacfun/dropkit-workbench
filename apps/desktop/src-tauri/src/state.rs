use dropkit_engine::{
    Code, Problem, Result,
    model::{Plan, Policy, Request},
    paths,
    registry::Action,
    scheduler::{Scheduler, default_limit},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub compact: bool,
    pub scale: u16,
    pub notifications: bool,
    pub concurrency: usize,
    pub directory: Option<PathBuf>,
    pub policy: Policy,
    pub quality: u8,
    pub favorites: Vec<String>,
    pub presets: BTreeMap<String, Action>,
    pub workflows: Vec<Plan>,
    pub startup_page: String,
    pub start_maximized: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            theme: "system".into(),
            compact: false,
            scale: 100,
            notifications: false,
            concurrency: default_limit(),
            directory: None,
            policy: Policy::Number,
            quality: 85,
            favorites: vec![],
            presets: BTreeMap::new(),
            workflows: Vec::new(),
            startup_page: "home".into(),
            start_maximized: false,
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.language.as_str(), "system" | "zh-CN" | "en-US")
            || !matches!(self.theme.as_str(), "light" | "dark" | "system")
            || !(1..=8).contains(&self.concurrency)
            || !(1..=100).contains(&self.quality)
            || !(85..=150).contains(&self.scale)
            || self.presets.len() > 200
            || self.workflows.len() > 100
            || self.favorites.len() > 100
            || !matches!(
                self.startup_page.as_str(),
                "home" | "workflow" | "queue" | "history" | "settings" | "help"
            )
        {
            return Err(Problem::invalid("settings range"));
        }
        for p in self.presets.values() {
            p.validate()?
        }
        for p in &self.workflows {
            dropkit_engine::workflow::validate_portable(p)?
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct Grants {
    pub files: HashSet<PathBuf>,
    pub folders: HashSet<PathBuf>,
    pub outputs: HashSet<PathBuf>,
}
#[derive(Clone)]
pub struct Host {
    pub queue: Scheduler,
    pub grants: Arc<Mutex<Grants>>,
    pub settings: Arc<Mutex<Settings>>,
    pub preview: Arc<tokio::sync::Semaphore>,
    pub cache: PathBuf,
}
pub fn confirm(app: &AppHandle, msg: String) -> bool {
    app.dialog()
        .message(msg)
        .title("DropKit")
        .buttons(MessageDialogButtons::OkCancel)
        .blocking_show()
}
#[cfg(windows)]
fn system_chinese() -> bool {
    // SAFETY: no arguments or external buffers. The low 10 bits are the primary language.
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 4 }
}
#[cfg(not(windows))]
fn system_chinese() -> bool {
    std::env::var("LANG").unwrap_or_default().starts_with("zh")
}

impl Host {
    pub fn prefs(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
    pub fn zh(&self) -> bool {
        let l = self.prefs().language;
        l == "zh-CN" || (l == "system" && system_chinese())
    }
    pub fn grants(&self) -> std::sync::MutexGuard<'_, Grants> {
        self.grants.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn check(&self, p: &Path) -> Result<()> {
        if !self.grants().files.contains(p) {
            return Err(Problem::new(Code::Unauthorized, "select the input again"));
        }
        Ok(())
    }
    pub fn check_output(&self, p: Option<&Path>) -> Result<()> {
        if let Some(p) = p
            && !self.grants().outputs.contains(p)
        {
            return Err(Problem::new(Code::Unauthorized, "pick an output directory"));
        }
        Ok(())
    }
    pub fn grant(&self, files: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        if files.len() > 5000 {
            return Err(Problem::limit("5000 files"));
        }
        for path in &files {
            paths::validate_local(path)?;
        }
        self.queue.protect_inputs(&files);
        let mut g = self.grants();
        for p in &files {
            if p.is_dir() {
                g.folders.insert(p.clone());
            } else {
                g.files.insert(p.clone());
            }
        }
        Ok(files)
    }
    pub fn submit(
        &self,
        app: &AppHandle,
        r: Request,
        retry: Option<String>,
        secrets: dropkit_engine::control::Secrets,
    ) -> Result<String> {
        self.check_output(r.directory.as_deref())?;
        for p in &r.files {
            self.check(p)?;
        }
        dropkit_engine::execute::validate(&r)?;
        if r.plan.id != "single" {
            dropkit_engine::workflow::validate_portable(&r.plan)?
        }
        if r.plan.active().any(|a| match a {
            Action::PdfMerge(o)
            | Action::PdfSplit(o)
            | Action::PdfExtract(o)
            | Action::PdfReorder(o)
            | Action::PdfRotate(o) => o.plain_output || o.accept_signature,
            _ => false,
        }) {
            let message = if self.zh() {
                "本次操作会生成未加密的 PDF 副本，数字签名可能失效。请确认你有权导出，并检查输出位置。"
            } else {
                "This operation exports unencrypted PDF copies and may invalidate digital signatures. Confirm your authorization and check the destination."
            };
            if !confirm(app, message.into()) {
                return Err(Problem::new(Code::Cancelled, "PDF export declined"));
            }
        }
        if let Action::Rename(o) = r.plan.first()?
            && o.in_place
        {
            if r.plan.id != "single" || r.plan.steps.len() != 1 {
                return Err(Problem::invalid(
                    "in-place rename is not allowed in workflows",
                ));
            }
            let map = dropkit_engine::files::preview(&r)?;
            let sample = map
                .iter()
                .take(6)
                .map(|m| {
                    format!(
                        "{} → {}",
                        m.source.file_name().unwrap_or_default().to_string_lossy(),
                        m.target.file_name().unwrap_or_default().to_string_lossy()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let dir = map[0]
                .source
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .display();
            let msg = if self.zh() {
                format!(
                    "原地重命名 {} 个文件？将更改原件并在此目录保存恢复映射。\n{dir}\n{sample}",
                    map.len()
                )
            } else {
                format!(
                    "Rename {} original files in place? A recovery map will be written here.\n{dir}\n{sample}",
                    map.len()
                )
            };
            if !confirm(app, msg) {
                return Err(Problem::new(Code::Cancelled, "rename declined"));
            }
        }
        if r.policy == Policy::Overwrite {
            let target = r
                .directory
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "DropKit".into());
            let msg = if self.zh() {
                format!("允许本批次在 {target} 中覆盖同名输出文件？此操作无法撤销。")
            } else {
                format!(
                    "Replace conflicting outputs in {target} for this batch? This cannot be undone."
                )
            };
            if !confirm(app, msg) {
                return Err(Problem::new(Code::Cancelled, "overwrite declined"));
            }
        }
        self.queue.submit_with_secrets(r, retry, secrets)
    }
}
pub fn expand(dir: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    paths::validate_path(dir)?;
    if dir.parent().is_none() {
        return Err(Problem::new(Code::Unauthorized, "volume root"));
    }
    let mut stack = vec![dir.to_path_buf()];
    let mut files = Vec::new();
    let mut visited = 0;
    while let Some(p) = stack.pop() {
        paths::validate_path(&p)?;
        for item in p.read_dir()? {
            let item = item?;
            visited += 1;
            if visited > 20000 || files.len() >= 5000 {
                return Err(Problem::limit("folder scan"));
            }
            let ft = item.file_type()?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if item.metadata()?.file_attributes() & 0x400 != 0 {
                    continue;
                }
            }
            if ft.is_symlink() {
                continue;
            }
            if ft.is_file() {
                files.push(item.path())
            } else if ft.is_dir() && recursive {
                stack.push(item.path())
            }
        }
    }
    files.sort();
    Ok(files)
}
