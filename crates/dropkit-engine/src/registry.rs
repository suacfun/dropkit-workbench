use crate::{Code,Problem,Result,images,model::{Kind,Resources,Plan}};
use serde::{Serialize,Deserialize};

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields,tag="tool",content="options")]
pub enum Action {
 Convert(images::Options),
 Compress(images::Options),
 Resize(images::Options),
 StripImage(images::Options),
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {pub enabled:bool,pub action:Action}

#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Spec {
 pub id:&'static str,pub category:&'static str,pub icon:&'static str,
 pub inputs:Vec<Kind>,pub output:Option<Kind>,pub engine:&'static str,
 pub group:bool,pub batch:bool,pub preview:bool,pub cancel:bool,pub available:bool,
 pub version:u32,pub resources:Resources,pub defaults:Action,pub schema:&'static str
}
impl Action{
 pub fn id(&self)->&'static str{
 match self{Self::Convert(_)=>"convert",Self::Compress(_)=>"compress",Self::Resize(_)=>"resize",Self::StripImage(_)=>"stripImage"}
 }
 pub fn validate(&self)->Result<()>{
 match self{
 Self::Convert(o)|Self::Compress(o)|Self::Resize(o)|Self::StripImage(o)=>o.validate()
 }
 }
 pub fn spec(&self)->Spec{
 let (category,icon,inputs,output,engine,group,preview,memory,schema)=match self{
 Self::Convert(_)|Self::Compress(_)|Self::Resize(_)|Self::StripImage(_)=>("image","image",vec![Kind::Image],Some(Kind::Image),"image",false,true,1024,"image"),
 };
 Spec{id:self.id(),category,icon,inputs,output,engine,group,batch:true,preview,cancel:true,available:true,version:1,
 resources:Resources{cpu:memory>=256,memory_mb:memory,external:engine=="ffmpeg"},defaults:self.clone(),schema}
 }
}
pub fn registry()->Vec<Spec>{
 use Action::*;
 [
 Convert(images::Options{format:images::Format::Webp,..Default::default()}),
 Compress(images::Options::default()),Resize(images::Options::default()),StripImage(images::Options::default())
 ].iter().map(Action::spec).collect()
}
impl Plan{
 pub fn active(&self)->impl Iterator<Item=&Action>{self.steps.iter().filter(|s|s.enabled).map(|s|&s.action)}
 pub fn validate(&self)->Result<()>{
 if self.version!=1||self.steps.len()>24||self.active().next().is_none()||self.name.len()>240||self.id.len()>100||self.id.is_empty(){return Err(Problem::invalid("workflow version, name or step count"))}
 for step in &self.steps{step.action.validate()?}
 let mut previous=None;
 for (i,action) in self.active().enumerate(){
 let spec=action.spec();
 if i>0 && (spec.group||previous.is_none_or(|k|!spec.inputs.contains(&k))){return Err(Problem::new(Code::Incompatible,action.id()))}
 previous=spec.output;
 }
 Ok(())
 }
 pub fn first(&self)->Result<&Action>{self.active().next().ok_or_else(||Problem::invalid("empty plan"))}
 pub fn resources(&self)->Resources{
 self.active().map(|a|a.spec().resources).fold(Resources{cpu:false,memory_mb:1,external:false},|x,y|Resources{cpu:x.cpu||y.cpu,external:x.external||y.external,memory_mb:x.memory_mb.max(y.memory_mb)})
 }
}
