//! CLI-only System allocator telemetry. Requested allocation sizes, not RSS,
//! allocator overhead, stack, driver memory or the internal realloc peak.
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
pub struct Metered;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static ALLOCATED:AtomicUsize=AtomicUsize::new(0);
static FREED:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicUsize=AtomicUsize::new(0);
fn add(n:usize){
    ALLOCATED.fetch_add(n,Relaxed);
    let live=LIVE.fetch_add(n,Relaxed)+n;PEAK.fetch_max(live,Relaxed);
}
fn sub(n:usize){FREED.fetch_add(n,Relaxed);LIVE.fetch_sub(n,Relaxed);}
unsafe impl GlobalAlloc for Metered{
    unsafe fn alloc(&self,l:Layout)->*mut u8{
        let p=System.alloc(l);if !p.is_null(){CALLS.fetch_add(1,Relaxed);add(l.size());}p
    }
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{
        let p=System.alloc_zeroed(l);if !p.is_null(){CALLS.fetch_add(1,Relaxed);add(l.size());}p
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){sub(l.size());System.dealloc(p,l);}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
        let q=System.realloc(p,l,n);
        if !q.is_null(){CALLS.fetch_add(1,Relaxed);sub(l.size());add(n);}q
    }
}
#[derive(Debug)]
pub struct Snapshot{pub live:usize,pub peak:usize,pub allocated:usize,pub freed:usize,pub calls:usize}
pub fn snapshot()->Snapshot{Snapshot{live:LIVE.load(Relaxed),peak:PEAK.load(Relaxed),
    allocated:ALLOCATED.load(Relaxed),freed:FREED.load(Relaxed),calls:CALLS.load(Relaxed)}}
pub struct Report(pub bool);
impl Drop for Report{fn drop(&mut self){if self.0{eprintln!("allocator_requested_bytes={:?}",snapshot());}}}
