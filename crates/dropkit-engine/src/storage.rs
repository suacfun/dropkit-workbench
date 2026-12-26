use crate::{Code,Problem,Result,model::{Status,Task}};
use rusqlite::{Connection,OptionalExtension,params};
use std::path::Path;

pub struct Store(Connection);
impl Store{
 pub fn open(path:&Path)->Result<Self>{
 let mut c=Connection::open(path)?;
 c.busy_timeout(std::time::Duration::from_secs(3))?;
 c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;")?;
 let version:i64=c.pragma_query_value(None,"user_version",|r|r.get(0))?;
 if version>1{return Err(Problem::new(Code::InternalError,"newer database schema"))}
 if version==0{
  let tx=c.transaction()?;
  tx.execute_batch("CREATE TABLE tasks(id TEXT PRIMARY KEY,batch TEXT NOT NULL,created INTEGER NOT NULL,terminal INTEGER NOT NULL,snapshot TEXT NOT NULL);
   CREATE INDEX tasks_by_batch ON tasks(batch);
   CREATE INDEX tasks_by_time ON tasks(created DESC);
   CREATE TABLE config(k TEXT PRIMARY KEY, v TEXT NOT NULL);
   PRAGMA user_version=1;")?;
  tx.commit()?;
 }
 let mut db=Self(c);
 let mut interrupted=db.read("SELECT snapshot FROM tasks WHERE terminal=0")?;
 for task in &mut interrupted{
 task.transition(Status::Interrupted)?;
 task.error=Some(Problem::new(Code::Interrupted,"previous session ended before completion"));
 }
 db.save_many(&interrupted)?;
 Ok(db)
 }
 fn read(&self,query:&str)->Result<Vec<Task>>{
 let mut stmt=self.0.prepare(query)?;
 let rows=stmt.query_map([],|r|r.get::<_,String>(0))?;
 rows.map(|r|Ok(serde_json::from_str(&r?)?)).collect()
 }
 pub fn save_many(&mut self,tasks:&[Task])->Result<()>{
 let tx=self.0.transaction()?;
 for t in tasks{
 tx.execute("INSERT INTO tasks VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET snapshot=excluded.snapshot,terminal=excluded.terminal",params![t.id,t.batch_id,t.created_at as i64,t.status.done(),serde_json::to_string(t)?])?;
 }
 tx.commit()?;Ok(())
 }
 pub fn get(&self,id:&str)->Result<Task>{
 let snapshot:Option<String>=self.0.query_row("SELECT snapshot FROM tasks WHERE id=?1",[id],|r|r.get(0)).optional()?;
 Ok(serde_json::from_str(&snapshot.ok_or_else(||Problem::invalid("task ID"))?)?)
 }
 pub fn history(&self,offset:u32,count:u32)->Result<Vec<Task>>{
 let mut stmt=self.0.prepare("SELECT snapshot FROM tasks WHERE terminal=1 ORDER BY created DESC,rowid DESC LIMIT ?1 OFFSET ?2")?;
 let rows=stmt.query_map(params![count.min(500),offset],|r|r.get::<_,String>(0))?;
 rows.map(|r|Ok(serde_json::from_str(&r?)?)).collect()
 }
 pub fn clear(&self)->Result<()>{
 self.0.execute("DELETE FROM tasks WHERE terminal=1",[])?;
 self.0.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;Ok(())
 }
 pub fn read_config<T:serde::de::DeserializeOwned+Default>(&self,key:&str)->Result<T>{
 let val:Option<String>=self.0.query_row("SELECT v FROM config WHERE k=?1",[key],|r|r.get(0)).optional()?;
 match val{Some(v)=>Ok(serde_json::from_str(&v)?),None=>Ok(T::default())}
 }
 pub fn config<T:serde::Serialize>(&self,key:&str,value:&T)->Result<()>{
 let v=serde_json::to_string(value)?;
 if v.len()>1048576{return Err(Problem::limit("settings size"))}
 self.0.execute("INSERT INTO config(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",params![key,v])?;Ok(())
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn migration_and_restore(){
 let dir=tempfile::tempdir().unwrap();let p=dir.path().join("queue.sqlite");
 Store::open(&p).unwrap().config("theme",&"dark").unwrap();
 let db=Store::open(&p).unwrap();assert_eq!(db.read_config::<String>("theme").unwrap(),"dark");
 assert!(db.history(0,50).unwrap().is_empty())
 }
}
