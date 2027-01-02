use engine_core_trace::par::{set_share, width};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

type Work<'a> = dyn Fn() + Sync + 'a;

struct Job {
    id: u64,
    work: *const Work<'static>,
    seats: usize,
    inside: usize,
}

unsafe impl Send for Job {}

struct State {
    jobs: Vec<Job>,
    made: u64,
    quit: bool,
    crew: Vec<JoinHandle<()>>,
}

static STATE: Mutex<State> = Mutex::new(State { jobs: Vec::new(), made: 0, quit: false, crew: Vec::new() });
static IDLE: AtomicUsize = AtomicUsize::new(0);
static BELL: Condvar = Condvar::new();
static DONE: Condvar = Condvar::new();

thread_local! {
    static INNER: Cell<bool> = const { Cell::new(false) };
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn open() {
    set_share(share);
}

fn help() {
    INNER.set(true);
    let mut s = state();
    while !s.quit {
        let Some(job) = s.jobs.iter_mut().rev().find(|j| j.seats > 0) else {
            IDLE.fetch_add(1, Relaxed);
            s = BELL.wait(s).unwrap_or_else(|e| e.into_inner());
            IDLE.fetch_sub(1, Relaxed);
            continue;
        };
        job.seats -= 1;
        job.inside += 1;
        let (id, work) = (job.id, job.work);
        drop(s);
        unsafe { (*work)() };
        s = state();
        if let Some(job) = s.jobs.iter_mut().find(|j| j.id == id) {
            job.inside -= 1;
            if job.inside == 0 && job.seats == 0 {
                DONE.notify_all();
            }
        }
    }
}

fn share(threads: usize, work: &Work) {
    let inner = INNER.get();
    let seats = if inner && threads < 4 { IDLE.load(Relaxed).min(threads - 1) } else { threads - 1 };
    if seats == 0 {
        return work();
    }
    let mut s = state();
    while s.crew.len() + 1 < width() {
        match std::thread::Builder::new().spawn(help) {
            Ok(h) => s.crew.push(h),
            Err(_) => break,
        }
    }
    s.made += 1;
    let id = s.made;
    let lasting = unsafe { std::mem::transmute::<*const Work<'_>, *const Work<'static>>(work) };
    s.jobs.push(Job { id, work: lasting, seats, inside: 0 });
    drop(s);
    (0..seats).for_each(|_| BELL.notify_one());
    INNER.set(true);
    work();
    INNER.set(inner);
    let mut s = state();
    while let Some(k) = s.jobs.iter().position(|j| j.id == id) {
        s.jobs[k].seats = 0;
        if s.jobs[k].inside == 0 {
            s.jobs.remove(k);
            break;
        }
        s = DONE.wait(s).unwrap_or_else(|e| e.into_inner());
    }
}

pub fn rest() {
    let mut s = state();
    s.quit = true;
    let crew = std::mem::take(&mut s.crew);
    drop(s);
    BELL.notify_all();
    crew.into_iter().for_each(|h| drop(h.join()));
    state().quit = false;
}
