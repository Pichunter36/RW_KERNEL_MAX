//! S205: process-wide admission for small material preview requests, not a GPU
//! command-queue scheduler. Native viewport worker retains ownership of frames.
use std::sync::{Condvar,Mutex,OnceLock};
use std::time::{Duration,Instant};
pub(crate) const DEFERRED:&str="RW08_MP_SCHEDULER_DEFERRED";
const QUIET:Duration=Duration::from_millis(350);
#[derive(Default)]
struct State {
    preview:bool, final_pending:bool, final_active:bool, viewport:usize,
    foreground_until:Option<Instant>, viewport_until:Option<Instant>,
}
#[derive(Default)]
pub(crate) struct Admission { state:Mutex<State>, idle:Condvar }
#[derive(Clone,Copy)]
enum Kind { Preview{foreground:bool}, Final, Viewport }
pub(crate) struct Lease<'a> { owner:&'a Admission, kind:Kind }
impl Drop for Lease<'_> {
    fn drop(&mut self){
        if let Ok(mut s)=self.owner.state.lock(){
            match self.kind {
                Kind::Preview{foreground}=>{s.preview=false;if foreground{s.foreground_until=Some(Instant::now()+QUIET);}},
                Kind::Final=>s.final_active=false,
                Kind::Viewport=>{s.viewport-=1;s.viewport_until=Some(Instant::now()+QUIET);},
            }
            self.owner.idle.notify_all();
        }
    }
}
impl Admission {
    pub(crate) fn preview(&self,background:bool)->Result<Lease<'_>,&'static str>{
        let mut s=self.state.lock().map_err(|_|"RW08_MP_SCHEDULER_LOCK")?;
        let now=Instant::now();
        if !background{s.foreground_until=Some(now+QUIET);}
        if s.preview||s.final_pending||s.final_active||s.viewport!=0||
            (background&&(s.foreground_until.is_some_and(|v|v>now)||s.viewport_until.is_some_and(|v|v>now))){return Err(DEFERRED);}
        s.preview=true;Ok(Lease{owner:self,kind:Kind::Preview{foreground:!background}})
    }
    pub(crate) fn viewport(&self)->Result<Lease<'_>,&'static str>{
        let mut s=self.state.lock().map_err(|_|"RW08_MP_SCHEDULER_LOCK")?;
        s.viewport+=1;Ok(Lease{owner:self,kind:Kind::Viewport})
    }
    pub(crate) fn final_job(&self,timeout:Duration)->Result<Lease<'_>,&'static str>{
        let mut s=self.state.lock().map_err(|_|"RW08_MP_SCHEDULER_LOCK")?;
        if s.final_pending||s.final_active{return Err("FINAL_MATERIAL_SCHEDULER_BUSY");}
        s.final_pending=true;
        let (mut s,_)=self.idle.wait_timeout_while(s,timeout,|s|s.preview)
            .map_err(|_|"RW08_MP_SCHEDULER_LOCK")?;
        s.final_pending=false;
        if s.preview{return Err("FINAL_MATERIAL_PREVIEW_DRAIN_TIMEOUT");}
        s.final_active=true;Ok(Lease{owner:self,kind:Kind::Final})
    }
}
pub(crate) fn admission()->&'static Admission {
    static ADMISSION:OnceLock<Admission>=OnceLock::new();
    ADMISSION.get_or_init(Admission::default)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mat205_admission_priority_and_release(){
        let a=Admission::default();
        let b=a.preview(true).unwrap();
        assert!(a.preview(false).is_err());
        assert!(a.preview(true).is_err());
        assert!(a.final_job(Duration::ZERO).is_err());
        drop(b);
        assert!(a.preview(true).is_err()); // foreground demand reserves quiet window
        drop(a.preview(false).unwrap());
        let v=a.viewport().unwrap();
        assert!(a.preview(true).is_err());assert!(a.preview(false).is_err());
        drop(v);assert!(a.preview(true).is_err());
        let f=a.final_job(Duration::ZERO).unwrap();
        assert!(a.preview(false).is_err());assert!(a.preview(true).is_err());
        assert!(a.final_job(Duration::ZERO).is_err());
        drop(f);drop(a.preview(false).unwrap());
        // Deterministic expiry, no wall-clock sleep in test.
        {let mut s=a.state.lock().unwrap();s.foreground_until=None;s.viewport_until=None;}
        drop(a.preview(true).unwrap());
    }
    #[test]
    fn mat205_final_reservation_drains_preview(){
        let a=Admission::default();let p=a.preview(true).unwrap();
        std::thread::scope(|scope|{
            let worker=scope.spawn(||{let _f=a.final_job(Duration::from_secs(2)).unwrap();assert!(a.preview(false).is_err());});
            // Wait for reservation (bounded), not for a specific scheduling order.
            let deadline=Instant::now()+Duration::from_secs(1);
            while !a.state.lock().unwrap().final_pending {assert!(Instant::now()<deadline);std::thread::yield_now();}
            assert!(a.preview(true).is_err());drop(p);worker.join().unwrap();
        });
        drop(a.preview(false).unwrap());
    }
}
