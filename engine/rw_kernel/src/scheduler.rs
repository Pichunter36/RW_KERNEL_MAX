//! S2.3: bounded, provider-neutral asynchronous evaluation runtime.
//! No Tauri/UI dependency. Jobs are closures, allowing Mesh/CSG/VDB providers later.
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

pub type JobResult = Result<Vec<u8>, String>;
pub type EvaluationFn = Box<dyn FnOnce(CancelToken) -> JobResult + Send + 'static>;
#[derive(Clone)] pub struct CancelToken { flag: Arc<AtomicBool> }
impl CancelToken { pub fn is_cancelled(&self) -> bool { self.flag.load(Ordering::Acquire) } }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Priority { Background=0, Normal=1, Interactive=2 }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompletionStatus { Ready, Failed(String), Cancelled }
#[derive(Clone, Debug)]
pub struct Completion { pub key:String, pub generation:u64, pub status:CompletionStatus, pub payload:Option<Vec<u8>> }
struct Work { key:String, generation:u64, priority:Priority, token:CancelToken, job:EvaluationFn }
#[derive(Default)] struct Inner { pending:VecDeque<Work>, latest:BTreeMap<String,u64>, running:BTreeMap<(String,u64),CancelToken>, completed:VecDeque<Completion>, stopped:bool, submitted:u64, cancelled:u64, obsolete:u64 }
struct Shared { inner:Mutex<Inner>, wake:Condvar, capacity:usize }
#[derive(Clone, Debug)] pub struct SchedulerStats { pub queued:usize,pub running:usize,pub completed:usize,pub submitted:u64,pub cancelled:u64,pub obsolete:u64,pub workers:usize }

pub struct GeometryScheduler { shared:Arc<Shared>, workers:Vec<JoinHandle<()>> }
impl GeometryScheduler {
 pub fn new(workers:usize, queue_capacity:usize)->Self {
  let worker_count=workers.max(1).min(32);
  let shared=Arc::new(Shared{inner:Mutex::new(Inner::default()),wake:Condvar::new(),capacity:queue_capacity.max(1)});
  let mut handles=Vec::with_capacity(worker_count);
  for index in 0..worker_count {let state=Arc::clone(&shared);handles.push(thread::Builder::new().name(format!("rw-geom-{index}")).spawn(move||worker_loop(state)).expect("SCHEDULER_WORKER_SPAWN_FAILED"));}
  Self{shared,workers:handles}
 }
 /// Latest-wins by key; replaces queued work and signals in-flight work cooperatively.
 /// Backpressure: no unbounded queue growth. Full queue returns a typed error.
 pub fn submit(&self,key:String,generation:u64,priority:Priority,job:EvaluationFn)->Result<(),String>{
  let mut s=self.shared.inner.lock().map_err(|_|"SCHEDULER_LOCK_POISONED")?;
  if s.stopped {return Err("SCHEDULER_STOPPED".into());}
  if s.latest.get(&key).is_some_and(|g|*g>=generation) {return Err("STALE_GENERATION".into());}
  let evict=s.pending.iter().filter(|w|w.key==key).count();
  if s.pending.len()-evict>=self.shared.capacity {return Err("SCHEDULER_QUEUE_FULL".into());}
  s.pending.retain(|w|{if w.key==key {w.token.flag.store(true,Ordering::Release);false}else{true}});
  for ((running_key,_),token) in &s.running {if running_key==&key {token.flag.store(true,Ordering::Release);}}
  s.cancelled+=evict as u64;
  s.latest.insert(key.clone(),generation);s.submitted+=1;
  s.pending.push_back(Work{key,generation,priority,token:CancelToken{flag:Arc::new(AtomicBool::new(false))},job});
  self.shared.wake.notify_one();Ok(())
 }
 pub fn cancel(&self,key:&str)->Result<(),String>{
  let mut s=self.shared.inner.lock().map_err(|_|"SCHEDULER_LOCK_POISONED")?;
  s.latest.remove(key);
  let removed=s.pending.iter().filter(|w|w.key==key).count();
  s.pending.retain(|w|{if w.key==key{w.token.flag.store(true,Ordering::Release);false}else{true}});
  for ((running_key,_),token) in &s.running {if running_key==key{token.flag.store(true,Ordering::Release);}}
  s.cancelled+=removed as u64;Ok(())
 }
 pub fn drain(&self, limit:usize)->Vec<Completion>{
  let mut s=self.shared.inner.lock().unwrap();let mut out=Vec::new();for _ in 0..limit.min(4096){if let Some(done)=s.completed.pop_front(){out.push(done)}else{break;}}out
 }
 pub fn stats(&self)->SchedulerStats {let s=self.shared.inner.lock().unwrap();SchedulerStats{queued:s.pending.len(),running:s.running.len(),completed:s.completed.len(),submitted:s.submitted,cancelled:s.cancelled,obsolete:s.obsolete,workers:self.workers.len()}}
}
fn worker_loop(shared:Arc<Shared>){loop{
 let work={let mut s=shared.inner.lock().unwrap();while s.pending.is_empty()&&!s.stopped{s=shared.wake.wait(s).unwrap()}if s.stopped {return}
  let best=s.pending.iter().enumerate().max_by_key(|(_,w)|w.priority).map(|(i,_)|i).unwrap();let w=s.pending.remove(best).unwrap();
  s.running.insert((w.key.clone(),w.generation),w.token.clone());w};
 let result=if work.token.is_cancelled(){Err("CANCELLED".into())}else{(work.job)(work.token.clone())};
 let mut s=shared.inner.lock().unwrap();s.running.remove(&(work.key.clone(),work.generation));
 if work.token.is_cancelled()||s.latest.get(&work.key)!=Some(&work.generation){s.obsolete+=1;continue;}
 let (status,payload)=match result {Ok(bytes)=>(CompletionStatus::Ready,Some(bytes)),Err(e) if e=="CANCELLED"=>(CompletionStatus::Cancelled,None),Err(e)=>(CompletionStatus::Failed(e),None)};
 // Bounded completion buffer; caller must poll to avoid unbounded memory growth.
 if s.completed.len()>=shared.capacity{s.completed.pop_front();s.obsolete+=1;}
 s.completed.push_back(Completion{key:work.key,generation:work.generation,status,payload});
}}
impl Drop for GeometryScheduler {fn drop(&mut self){if let Ok(mut s)=self.shared.inner.lock(){s.stopped=true;for w in &s.pending{w.token.flag.store(true,Ordering::Release)}for token in s.running.values(){token.flag.store(true,Ordering::Release)}}self.shared.wake.notify_all();for h in self.workers.drain(..){let _=h.join();}}}

#[cfg(test)] mod tests {use super::*;use std::time::{Duration,Instant};
 fn await_count(s:&GeometryScheduler,count:usize)->Vec<Completion>{let deadline=Instant::now()+Duration::from_secs(3);let mut got=vec![];while got.len()<count&&Instant::now()<deadline{got.extend(s.drain(100));thread::sleep(Duration::from_millis(2));}got}
 #[test]fn worker_executes_job(){let s=GeometryScheduler::new(2,8);s.submit("a".into(),1,Priority::Interactive,Box::new(|_|Ok(vec![1,2]))).unwrap();let got=await_count(&s,1);assert_eq!(got.len(),1);assert_eq!(got[0].payload,Some(vec![1,2]));}
 #[test]fn stale_result_never_published(){let s=GeometryScheduler::new(1,8);s.submit("x".into(),1,Priority::Normal,Box::new(|_|{thread::sleep(Duration::from_millis(50));Ok(vec![1])})).unwrap();thread::sleep(Duration::from_millis(5));s.submit("x".into(),2,Priority::Interactive,Box::new(|_|Ok(vec![2]))).unwrap();let got=await_count(&s,1);assert_eq!(got.len(),1);assert_eq!(got[0].generation,2);assert_eq!(got[0].payload,Some(vec![2]));}
 #[test]fn capacity_is_bounded(){let s=GeometryScheduler::new(1,1);s.submit("a".into(),1,Priority::Normal,Box::new(|_|{thread::sleep(Duration::from_millis(50));Ok(vec![])})).unwrap();assert!(s.stats().queued<=1);}
 #[test]fn cancellation_suppresses_publication(){let s=GeometryScheduler::new(1,8);s.submit("a".into(),1,Priority::Normal,Box::new(|token|{thread::sleep(Duration::from_millis(20));if token.is_cancelled(){return Err("CANCELLED".into())}Ok(vec![1])})).unwrap();s.cancel("a").unwrap();thread::sleep(Duration::from_millis(60));assert!(s.drain(10).is_empty());}
}
