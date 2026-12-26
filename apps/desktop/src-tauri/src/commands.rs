use crate::state::{Host,Settings,confirm,expand};
use dropkit_engine::{Code,Problem,Result,execute,images,inspect,model::{FileInfo,Request,Task,Status},registry::{Action,Spec,registry},paths};
use std::path::PathBuf;
use tauri::{AppHandle,State};
use tauri_plugin_dialog::{DialogExt,FilePath};
use serde::Serialize;
type App<'a>=State<'a,Host>;
fn path(p:FilePath)->Result<PathBuf>{p.into_path().map_err(|_|Problem::invalid("local paths only"))}
pub async fn blocking<T:Send+'static>(f:impl FnOnce()->Result<T>+Send+'static)->Result<T>{
 tokio::task::spawn_blocking(f).await.map_err(|_|Problem::new(Code::InternalError,"worker failed"))?
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Init {pub settings:Settings,pub tools:Vec<Spec>,pub version:String}
#[tauri::command]
pub fn init(host:App)->Init{Init{settings:host.prefs(),tools:registry(),version:env!("CARGO_PKG_VERSION").into()}}
#[tauri::command]
pub fn save(host:App,settings:Settings)->Result<()>{
 settings.validate()?;host.check_output(settings.directory.as_deref())?;
 let mut saved=host.settings.lock().unwrap_or_else(|p|p.into_inner());
 host.queue.with_store(|db|db.config("settings",&settings))?;
 host.queue.set_limit(settings.concurrency)?;*saved=settings;Ok(())
}
#[tauri::command]
pub async fn pick(app:AppHandle,host:App<'_>,folder:bool)->Result<Vec<PathBuf>>{
 let files=blocking(move||{
 let picker=app.dialog().file();
 if folder{picker.blocking_pick_folder().into_iter().map(path).collect()}
 else{picker.blocking_pick_files().unwrap_or_default().into_iter().map(path).collect()}
 }).await?;
 host.grant(files)
}
#[tauri::command]
pub async fn output(app:AppHandle,host:App<'_>)->Result<Option<PathBuf>>{
 let p=blocking(move||app.dialog().file().blocking_pick_folder().map(path).transpose()).await?;
 if let Some(d)=&p{paths::validate_path(d)?;host.grants().outputs.insert(d.clone());}
 Ok(p)
}
#[tauri::command]
pub async fn scan(host:App<'_>,dir:PathBuf,recursive:bool)->Result<Vec<PathBuf>>{
 if !host.grants().folders.contains(&dir){return Err(Problem::new(Code::Unauthorized,"folder grant"))}
 let files=blocking(move||expand(&dir,recursive)).await?;
 host.grant(files)
}
#[derive(Serialize)]
pub struct Selection{files:Vec<FileInfo>,folders:Vec<PathBuf>}
#[tauri::command]
pub async fn inspect_files(host:App<'_>,paths:Vec<PathBuf>)->Result<Selection>{
 if paths.len()>128{return Err(Problem::limit("128 files per inspection"))}
 let mut files=Vec::new();let mut folders=Vec::new();
 {
 let g=host.grants();
 for p in paths{
 if g.folders.contains(&p){folders.push(p)}
 else if g.files.contains(&p){files.push(p)}
 else{return Err(Problem::new(Code::Unauthorized,"input grant"))}
 }
 }
 blocking(move||Ok(Selection{files:files.iter().map(|p|inspect::describe(p)).collect(),folders})).await
}
#[tauri::command]
pub async fn preview(host:App<'_>,path:PathBuf,action:Option<Action>)->Result<serde_json::Value>{
 host.check(&path)?;
 let permit=host.preview.clone().acquire_owned().await.map_err(|_|Problem::new(Code::Busy,"preview"))?;
 blocking(move||{
 let _permit=permit;
 match action{Some(a)=>execute::image_preview(&path,&a),None=>Ok(serde_json::json!({"thumbnail":images::thumbnail(&path)?}))}
 }).await
}
#[tauri::command]
pub async fn submit(app:AppHandle,host:App<'_>,request:Request)->Result<String>{
 let h=host.inner().clone();blocking(move||h.submit(&app,request,None)).await
}
#[tauri::command]
pub async fn retry(app:AppHandle,host:App<'_>,id:String)->Result<String>{
 let h=host.inner().clone();
 blocking(move||{
 let t=h.queue.with_store(|db|db.get(&id))?;
 if !matches!(t.status,Status::Failed|Status::Cancelled|Status::Interrupted){return Err(Problem::invalid("retry state"))}
 if t.request.files.iter().any(|p|h.check(p).is_err())||h.check_output(t.request.directory.as_deref()).is_err(){
 let file=t.request.files[0].display();
 if !confirm(&app,if h.zh(){format!("重新授权历史任务的输入和输出？\n{file} … ({})",t.request.files.len())}else{format!("Allow this task to access its original files and destination again?\n{file} … ({})",t.request.files.len())}){return Err(Problem::new(Code::Cancelled,"retry declined"))}
 h.grant(t.request.files.clone())?;if let Some(p)=&t.request.directory{h.grants().outputs.insert(p.clone());}
 }
 h.submit(&app,t.request,Some(t.id))
 }).await
}
#[tauri::command]
pub fn cancel(host:App,id:String,batch:bool)->Result<usize>{host.queue.cancel(&id,batch)}
#[tauri::command]
pub fn active(host:App)->Result<Vec<Task>>{
 if let Some(e)=host.queue.storage_error(){return Err(e)}Ok(host.queue.active())
}
#[tauri::command]
pub async fn history(host:App<'_>,offset:u32,count:u32)->Result<Vec<Task>>{
 let q=host.queue.clone();blocking(move||q.with_store(|db|db.history(offset,count))).await
}
#[tauri::command]
pub async fn clear_history(app:AppHandle,host:App<'_>)->Result<bool>{
 let h=host.inner().clone();
 blocking(move||{
 if !confirm(&app,if h.zh(){"清空全部历史记录？保留原件和输出文件。"}else{"Clear all history? Originals and output files will be kept."}.into()){return Ok(false)}
 h.queue.with_store(|db|db.clear())?;Ok(true)
 }).await
}
#[tauri::command]
pub fn reveal(host:App,id:String)->Result<()>{
 let t=host.queue.with_store(|db|db.get(&id))?;
 let dir=t.outcome.output_files.first().and_then(|x|x.parent()).ok_or_else(||Problem::invalid("no output"))?;
 paths::validate_path(dir)?;
 #[cfg(windows)]
 {
 let base=std::env::var_os("SystemRoot").ok_or_else(||Problem::invalid("Windows path"))?;
 let mut child=std::process::Command::new(PathBuf::from(base).join("explorer.exe")).arg(dir).spawn()?;
 std::thread::spawn(move||if let Err(e)=child.wait(){tracing::warn!(kind=?e.kind(),"explorer wait failed")});
 }
 Ok(())
}
