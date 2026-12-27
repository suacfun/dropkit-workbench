use crate::state::{Host, Settings, confirm, expand};
use dropkit_engine::{
    Code, Problem, Result, execute, images, inspect,
    model::{FileInfo, Request, Status, Task},
    paths,
    registry::{Spec, registry},
};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
type App<'a> = State<'a, Host>;
fn path(p: FilePath) -> Result<PathBuf> {
    p.into_path()
        .map_err(|_| Problem::invalid("local paths only"))
}
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| Problem::new(Code::InternalError, "worker failed"))?
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Init {
    pub settings: Settings,
    pub tools: Vec<Spec>,
    pub version: String,
    pub media: Option<dropkit_engine::media::Capabilities>,
}
#[tauri::command]
pub fn init(host: App) -> Init {
    Init {
        media: dropkit_engine::media::engine().ok().map(|e| e.caps.clone()),
        settings: host.prefs(),
        tools: registry(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}
#[tauri::command]
pub fn save(host: App, settings: Settings) -> Result<()> {
    settings.validate()?;
    host.check_output(settings.directory.as_deref())?;
    let mut saved = host.settings.lock().unwrap_or_else(|p| p.into_inner());
    host.queue
        .with_store(|db| db.config("settings", &settings))?;
    host.queue.set_limit(settings.concurrency)?;
    *saved = settings;
    Ok(())
}
#[tauri::command]
pub async fn pick(app: AppHandle, host: App<'_>, folder: bool) -> Result<Vec<PathBuf>> {
    let files = blocking(move || {
        let picker = app.dialog().file();
        if folder {
            picker
                .blocking_pick_folder()
                .into_iter()
                .map(path)
                .collect()
        } else {
            picker
                .blocking_pick_files()
                .unwrap_or_default()
                .into_iter()
                .map(path)
                .collect()
        }
    })
    .await?;
    host.grant(files)
}
#[tauri::command]
pub async fn output(app: AppHandle, host: App<'_>) -> Result<Option<PathBuf>> {
    let p = blocking(move || {
        app.dialog()
            .file()
            .blocking_pick_folder()
            .map(path)
            .transpose()
    })
    .await?;
    if let Some(d) = &p {
        paths::validate_path(d)?;
        host.grants().outputs.insert(d.clone());
    }
    Ok(p)
}
#[tauri::command]
pub async fn scan(host: App<'_>, dir: PathBuf, recursive: bool) -> Result<Vec<PathBuf>> {
    if !host.grants().folders.contains(&dir) {
        return Err(Problem::new(Code::Unauthorized, "folder grant"));
    }
    let files = blocking(move || expand(&dir, recursive)).await?;
    host.grant(files)
}
#[derive(Serialize)]
pub struct Selection {
    files: Vec<FileInfo>,
    folders: Vec<PathBuf>,
}
#[tauri::command]
pub async fn inspect_files(host: App<'_>, paths: Vec<PathBuf>) -> Result<Selection> {
    if paths.len() > 128 {
        return Err(Problem::limit("128 files per inspection"));
    }
    let mut files = Vec::new();
    let mut folders = Vec::new();
    {
        let g = host.grants();
        for p in paths {
            if g.folders.contains(&p) {
                folders.push(p)
            } else if g.files.contains(&p) {
                files.push(p)
            } else {
                return Err(Problem::new(Code::Unauthorized, "input grant"));
            }
        }
    }
    blocking(move || {
        Ok(Selection {
            files: files.iter().map(|p| inspect::describe(p)).collect(),
            folders,
        })
    })
    .await
}
#[tauri::command]
pub async fn preview(
    host: App<'_>,
    path: PathBuf,
    plan: Option<Plan>,
) -> Result<serde_json::Value> {
    host.check(&path)?;
    let permit = host
        .preview
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| Problem::new(Code::Busy, "preview"))?;
    let cache = host.cache.clone();
    blocking(move || {
        let _permit = permit;
        match plan {
            Some(plan) => execute::image_plan_preview(&path, plan, &Default::default()),
            None => Ok(serde_json::json!({"thumbnail": images::thumbnail_cached(&path, &cache)?})),
        }
    })
    .await
}
#[tauri::command]
pub async fn submit(
    app: AppHandle,
    host: App<'_>,
    request: Request,
    passwords: Option<std::collections::HashMap<PathBuf, String>>,
) -> Result<String> {
    let mut secrets = dropkit_engine::control::Secrets::new();
    for (p, password) in passwords.unwrap_or_default() {
        if password.len() > 512 || !request.files.contains(&p) {
            return Err(Problem::invalid("password entry"));
        }
        secrets.insert(p, password.into());
    }
    let h = host.inner().clone();
    blocking(move || h.submit(&app, request, None, secrets)).await
}
#[tauri::command]
pub async fn retry(
    app: AppHandle,
    host: App<'_>,
    id: String,
    policy: Option<dropkit_engine::model::Policy>,
) -> Result<String> {
    let h = host.inner().clone();
    blocking(move||{
 let mut t=h.queue.with_store(|db|db.get(&id))?;
 if let Some(p)=policy{t.request.policy=p}
 if !matches!(t.status,Status::Failed|Status::Cancelled|Status::Interrupted){return Err(Problem::invalid("retry state"))}
 if t.request.files.iter().any(|p|h.check(p).is_err())||h.check_output(t.request.directory.as_deref()).is_err(){
 let file=t.request.files[0].display();
 if !confirm(&app,if h.zh(){format!("重新授权历史任务的输入和输出？\n{file} … ({})",t.request.files.len())}else{format!("Allow this task to access its original files and destination again?\n{file} … ({})",t.request.files.len())}){return Err(Problem::new(Code::Cancelled,"retry declined"))}
 h.grant(t.request.files.clone())?;if let Some(p)=&t.request.directory{h.grants().outputs.insert(p.clone());}
 }
 h.submit(&app,t.request,Some(t.id),Default::default())
 }).await
}
#[tauri::command]
pub fn cancel(host: App, id: String, batch: bool) -> Result<usize> {
    host.queue.cancel(&id, batch)
}
#[tauri::command]
pub async fn active(host: App<'_>, after: u64) -> Result<dropkit_engine::scheduler::Delta> {
    let queue = host.queue.clone();
    blocking(move || Ok(queue.delta(after))).await
}
#[tauri::command]
pub async fn retry_storage(host: App<'_>) -> Result<()> {
    let queue = host.queue.clone();
    blocking(move || queue.retry_storage()).await
}
#[tauri::command]
pub async fn history(host: App<'_>, offset: u32, count: u32) -> Result<Vec<Task>> {
    let q = host.queue.clone();
    blocking(move || q.with_store(|db| db.history(offset, count))).await
}
#[tauri::command]
pub async fn clear_history(app: AppHandle, host: App<'_>) -> Result<bool> {
    let h = host.inner().clone();
    blocking(move || {
        if !confirm(
            &app,
            if h.zh() {
                "清空全部历史记录？保留原件和输出文件。"
            } else {
                "Clear all history? Originals and output files will be kept."
            }
            .into(),
        ) {
            return Ok(false);
        }
        h.queue.with_store(|db| db.clear())?;
        Ok(true)
    })
    .await
}
#[tauri::command]
pub async fn clear_cache(
    app: AppHandle,
    host: App<'_>,
    window: tauri::WebviewWindow,
) -> Result<u64> {
    if !confirm(
        &app,
        if host.zh() {
            "清理缩略图缓存和 WebView 缓存？不会删除历史记录、设置或你的文件。"
        } else {
            "Clear thumbnail and WebView caches? History, settings and your files are not deleted."
        }
        .into(),
    ) {
        return Ok(0);
    }
    let cache = host.cache.clone();
    blocking(move || {
        let removed = images::clear_thumbnail_cache(&cache)?;
        window
            .clear_all_browsing_data()
            .map_err(|e| Problem::new(Code::InternalError, e.to_string()))?;
        Ok(removed)
    })
    .await
}

#[tauri::command]
pub fn reveal(host: App, id: String) -> Result<()> {
    let t = host.queue.with_store(|db| db.get(&id))?;
    let dir = t
        .outcome
        .output_files
        .first()
        .and_then(|x| x.parent())
        .ok_or_else(|| Problem::invalid("no output"))?;
    paths::validate_path(dir)?;
    #[cfg(windows)]
    {
        let base =
            std::env::var_os("SystemRoot").ok_or_else(|| Problem::invalid("Windows path"))?;
        let mut child = std::process::Command::new(PathBuf::from(base).join("explorer.exe"))
            .arg(dir)
            .spawn()?;
        std::thread::spawn(move || {
            if let Err(e) = child.wait() {
                tracing::warn!(kind=?e.kind(),"explorer wait failed")
            }
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn configure_media(app: AppHandle, host: App<'_>, mode: String) -> Result<Init> {
    let h = host.inner().clone();
    blocking(move||{
 if !h.queue.is_idle(){return Err(Problem::new(Code::Busy,"wait for queue"))}
 let engine=match mode.as_str(){
 "forget"=>None,
 "check"=>{
 let m=h.queue.with_store(|db|db.read_config::<Option<dropkit_engine::media::Identity>>("media"))?.ok_or_else(||Problem::new(Code::EngineNotFound,"select ffmpeg.exe"))?;
 Some(dropkit_engine::media::Engine::detect(&m.directory,Some(&m))?)
 },
 "choose"=>{
 let Some(exe)=app.dialog().file().add_filter("FFmpeg",&["exe"]).blocking_pick_file() else{return Ok(())};
 let exe=path(exe)?;
 if !exe.file_name().is_some_and(|x|x.eq_ignore_ascii_case("ffmpeg.exe")){return Err(Problem::invalid("ffmpeg.exe"))}
 let dir=exe.parent().ok_or_else(||Problem::invalid("media directory"))?;
 let msg=if h.zh(){format!("允许执行此目录中的 ffmpeg.exe 和 ffprobe.exe？请确认两个文件的来源可信。\n{}",dir.display())}else{format!("Run ffmpeg.exe and ffprobe.exe from this directory? Confirm both programs are trusted.\n{}",dir.display())};
 if !confirm(&app,msg){return Ok(())}
 Some(dropkit_engine::media::Engine::detect(dir,None)?)
 },
 _=>return Err(Problem::invalid("engine configuration"))
 };
 h.queue.with_store(|db|db.config("media",&engine.as_ref().map(|e|&e.caps.identity)))?;
 dropkit_engine::media::set(engine);
 Ok(())
 }).await?;
    Ok(init(host))
}

#[tauri::command]
pub async fn mapping(
    host: App<'_>,
    request: Request,
) -> Result<Vec<dropkit_engine::files::Mapping>> {
    host.check_output(request.directory.as_deref())?;
    for p in &request.files {
        host.check(p)?;
    }
    blocking(move || dropkit_engine::files::preview(&request)).await
}
#[tauri::command]
pub async fn search(
    host: App<'_>,
    text: String,
    status: String,
    tool: String,
    offset: u32,
) -> Result<Vec<Task>> {
    let q = host.queue.clone();
    blocking(move || q.with_store(|db| db.search(&text, &status, &tool, offset))).await
}
#[tauri::command]
pub async fn usage(host: App<'_>) -> Result<std::collections::BTreeMap<String, u32>> {
    let q = host.queue.clone();
    blocking(move || q.with_store(|db| db.usage())).await
}
#[tauri::command]
pub async fn diagnostics(app: AppHandle, host: App<'_>) -> Result<bool> {
    let q = host.queue.clone();
    blocking(move || {
        let Some(chosen) = app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .set_file_name("dropkit-diagnostics.json")
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let p = path(chosen)?;
        let data = q.with_store(|db| db.diagnostics())?;
        crate::commands::write_json(&p, &data)?;
        Ok(true)
    })
    .await
}
fn write_json(p: &std::path::Path, data: &impl Serialize) -> Result<()> {
    use std::io::Write;
    let parent = p
        .parent()
        .ok_or_else(|| Problem::invalid("JSON destination"))?;
    paths::validate_path(parent)?;
    if p.extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("json"))
    {
        return Err(Problem::invalid(".json required"));
    }
    let mut f = tempfile::NamedTempFile::new_in(parent)?;
    f.write_all(&serde_json::to_vec_pretty(data)?)?;
    f.as_file().sync_all()?;
    f.persist_noclobber(p).map_err(|e| Problem::from(e.error))?;
    Ok(())
}
#[tauri::command]
pub fn priority(host: App, id: String, value: i8) -> Result<()> {
    host.queue.set_priority(&id, value)
}

#[tauri::command]
pub fn pause_queue(host: App, paused: Option<bool>) -> bool {
    if let Some(value) = paused {
        host.queue.pause(value)
    }
    host.queue.paused()
}

use dropkit_engine::{
    model::Plan,
    workflow::{self, Portable},
};
#[tauri::command]
pub fn validate_flow(plan: Plan) -> Result<()> {
    workflow::validate_portable(&plan)
}
#[tauri::command]
pub fn examples() -> Vec<Plan> {
    workflow::examples()
}
#[tauri::command]
pub async fn import_flow(app: AppHandle) -> Result<Option<Plan>> {
    use std::io::Read;
    blocking(move || {
        let Some(chosen) = app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let p = path(chosen)?;
        let mut bytes = vec![];
        paths::file(&p)?
            .take(256 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        let mut plan = Portable::parse(&bytes)?;
        plan.id = uuid::Uuid::new_v4().to_string();
        Ok(Some(plan))
    })
    .await
}
#[tauri::command]
pub async fn export_flow(app: AppHandle, plan: Plan) -> Result<bool> {
    blocking(move || {
        let data = Portable::new(plan)?;
        let Some(chosen) = app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .set_file_name("dropkit-workflow.json")
            .blocking_save_file()
        else {
            return Ok(false);
        };
        write_json(&path(chosen)?, &data)?;
        Ok(true)
    })
    .await
}
