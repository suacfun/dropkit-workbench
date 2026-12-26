use crate::{Code,Problem,Result,control::Control,images,inspect,model::{Request,Outcome},paths::{self,Stamp},registry::Action};
use std::path::{Path,PathBuf};

pub fn validate(req:&Request)->Result<()>{
 req.plan.validate()?;
 if req.files.is_empty()||req.files.len()>5000||!(-5..=5).contains(&req.priority)||req.suffix.len()>128{return Err(Problem::invalid("selection, priority or suffix"))}
 paths::valid_leaf(&format!("a{}.txt",req.suffix))?;
 Ok(())
}

pub fn execute(req:&Request,ctx:&mut Control)->Result<Outcome>{
 validate(req)?;
 ctx.update("prepare",None)?;
 let first=&req.files[0];
 let mut stamps=Vec::new();
 let spec=req.plan.first()?.spec();
 for path in &req.files{
  ctx.check()?;
  stamps.push(Stamp::read(path)?);
  let info=inspect::identify(path)?;
  if let Some(e)=info.problem{return Err(e)}
  if !spec.inputs.contains(&info.kind){return Err(Problem::new(Code::Incompatible,info.mime))}
 }
 if !spec.group && req.files.len()!=1{return Err(Problem::invalid("one file per task"))}
 let root=paths::output_root(first,req.directory.as_deref())?;
 paths::check_space(4096,fs2::available_space(&root)?)?;
 let temp=tempfile::Builder::new().prefix(".dropkit-").tempdir_in(&root)?;
 let mut inputs=req.files.clone();let mut outcome=Outcome::default();
 let mut stem=first.file_stem().unwrap_or_default().to_string_lossy().to_string();
 stem.push_str(&req.suffix);
 for (i,action) in req.plan.active().enumerate(){
  ctx.step=i;
  ctx.update("prepare",None)?;
  let dest=temp.path().join(format!("step-{i}"));
  let source=&inputs[0];
  match action{
 Action::VideoConvert(o)|Action::VideoCompress(o)|Action::VideoTrim(o)|Action::Gif(o)|Action::Extract(o)|Action::AudioConvert(o)|Action::AudioTrim(o)|Action::AudioJoin(o)|Action::Volume(o)|Action::StripAudio(o)=>{
 let (out,warnings,data)=crate::media::engine()?.process(&inputs,&dest,action.id(),o,ctx)?;
 inputs=vec![out];outcome.warnings.extend(warnings);outcome.data=data
 },
   Action::Convert(o)|Action::Resize(o)|Action::Compress(o)|Action::StripImage(o)=>{
    let (output,warnings,data)=images::process(source,&dest,action.id(),o,ctx)?;
    inputs=vec![output];outcome.data=data;outcome.warnings.extend(warnings)
   }
  }
 }
 for (p,s) in req.files.iter().zip(&stamps){s.check(p)?}
 ctx.update("publish",None)?;
 let mut planned=Vec::new();
 for (i,p) in inputs.iter().enumerate(){
  let ext=p.extension().and_then(|s|s.to_str()).ok_or_else(||Problem::invalid("extension"))?;
  let name=if inputs.len()>1{format!("{stem}-{:03}.{ext}",i+1)}else{format!("{stem}.{ext}")};
  paths::valid_leaf(&name)?;
  if !p.starts_with(temp.path())||!p.is_file()||p.metadata()?.len()==0{return Err(Problem::new(Code::CorruptedFile,"empty output"))}
  planned.push((p,name,p.metadata()?.len()))
 }
 ctx.commit()?;
 for (temp_path,name,size) in planned{
  if let Some(dst)=paths::publish(temp_path,&root,&name,req.policy,&req.files)?{
  outcome.output_bytes+=size;outcome.output_files.push(dst)
  }else{outcome.warnings.push("skipped".into())}
 }
 if temp.close().is_err(){outcome.warnings.push("cleanup".into())}
 Ok(outcome)
}
pub fn image_preview(path:&Path,action:&Action)->Result<serde_json::Value>{
 let temp=tempfile::tempdir()?;
 let dest:PathBuf=temp.path().join("preview");
 match action {
 _ if !action.spec().preview=>return Err(Problem::invalid("no preview")),
 Action::Convert(o)|Action::Resize(o)|Action::Compress(o)|Action::StripImage(o)=>{
  let (p,_,data)=images::process(path,&dest,action.id(),o,&Control::default())?;
  Ok(serde_json::json!({"thumbnail":images::thumbnail(&p)?,"size":p.metadata()?.len(),"data":data}))
 },_=>Err(Problem::invalid("no preview"))
 }
}
