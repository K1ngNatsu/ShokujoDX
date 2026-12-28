//! Long work off the screen (ADR 0391): a second copy of the program runs in
//! a worker of the page (`web/worker.js`) and does the tasks of
//! `crate::background`. The page and the worker share no memory, so the
//! input and the result of a task go as packed messages. The stitches are
//! the same: it is the same program.
//!
//! There are two workers, each with its own queue: one makes the stitch
//! plans and keeps the stitches of the objects that did not change, the
//! other one does the other tasks. A worker starts with its first task.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::Ordering;

use eframe::egui;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::app::AppState;
use crate::background::{Go, Task, pack, run_packed, unpack};
use crate::i18n::tr;

use super::{call, page_object, wake};

/// What the page does with the packed result of a job. `None`: the job
/// failed.
type Reply = Box<dyn FnOnce(Option<Result<Vec<u8>, Stopped>>)>;

/// The user stopped the job.
struct Stopped;

struct Job {
    name: &'static str,
    input: Vec<u8>,
    go: Go,
    reply: Reply,
}

type Told = Closure<dyn FnMut(String, JsValue)>;

#[derive(Default)]
struct Lane {
    /// The worker with the function that takes its messages.
    worker: Option<(js_sys::Object, Told)>,
    /// The first one runs.
    jobs: VecDeque<Job>,
    running: bool,
    /// The program runs in the worker: it started.
    ready: bool,
    /// No worker starts in this browser: the page does the work.
    absent: bool,
}

thread_local! {
    static LANES: RefCell<[Lane; 2]> = RefCell::default();
}

/// Gives `task` to a worker. `done` gets its result in a later frame: `None`
/// if the task failed.
pub fn start_task<T: Task>(task: T, go: &Go, done: impl FnOnce(Option<T::Out>) + 'static) {
    let lane = usize::from(T::NAME != crate::preview::PlanTask::NAME);
    let absent = page_object("shokujodxWork").is_none() || LANES.with(|l| l.borrow()[lane].absent);
    let input = match pack(&task) {
        Ok(b) if !absent => b,
        // No worker: the work is done here.
        _ => return done(Some(task.run(go))),
    };
    let reply: Reply = Box::new(move |out| {
        done(match out {
            Some(Ok(b)) => unpack(&b).map_err(|e| log(T::NAME, &e)).ok(),
            Some(Err(Stopped)) => T::stopped(),
            None => None,
        });
    });
    LANES.with(|l| {
        l.borrow_mut()[lane].jobs.push_back(Job {
            name: T::NAME,
            input,
            go: go.clone(),
            reply,
        });
    });
    next(lane);
}

fn log(name: &str, error: &str) {
    web_sys::console::error_1(&format!("{name}: {error}").into());
}

/// Starts the first job of the lane if none runs.
fn next(lane: usize) {
    let started = LANES.with(|l| {
        let l = &mut l.borrow_mut()[lane];
        if l.running || l.jobs.is_empty() {
            return true;
        }
        if l.worker.is_none() {
            let told = Closure::new(move |kind: String, value: JsValue| told(lane, &kind, &value));
            l.worker = page_object("shokujodxWork")
                .and_then(|w| call(&w, "start", &[told.as_ref().clone()])?.dyn_into().ok())
                .map(|w| (w, told));
        }
        let (Some((worker, _)), Some(job)) = (&l.worker, l.jobs.front_mut()) else {
            return false;
        };
        let how = serde_json::json!([crate::i18n::current(), crate::workspace::units()]).to_string();
        let input = js_sys::Uint8Array::from(job.input.as_slice());
        l.running = call(worker, "run", &[job.name.into(), how.into(), input.into()]).is_some();
        if l.ready && l.running {
            job.input = Vec::new();
        }
        l.running
    });
    if !started {
        work_here(lane);
    }
}

/// No worker starts: the page does the jobs of the lane, as it did before it
/// had workers. The screen stops for them, but nothing is lost.
fn work_here(lane: usize) {
    drop_worker(lane);
    let jobs = LANES.with(|l| {
        let l = &mut l.borrow_mut()[lane];
        l.absent = true;
        l.running = false;
        std::mem::take(&mut l.jobs)
    });
    for job in jobs {
        let out = if job.go.stop.load(Ordering::Relaxed) {
            Some(Err(Stopped))
        } else {
            let made = run_packed(job.name, &job.input, &job.go);
            made.map_err(|e| log(job.name, &e)).ok().map(Ok)
        };
        (job.reply)(out);
    }
}

/// A message of the worker.
fn told(lane: usize, kind: &str, value: &JsValue) {
    match kind {
        "step" => {
            let n: Vec<usize> = js_sys::Array::from(value)
                .iter()
                .map(|v| v.as_f64().unwrap_or(0.0) as usize)
                .collect();
            LANES.with(|l| {
                if let (Some(job), &[step, total, done]) = (l.borrow()[lane].jobs.front(), n.as_slice()) {
                    job.go.step.store(step, Ordering::Relaxed);
                    job.go.total.store(total, Ordering::Relaxed);
                    job.go.done.store(done, Ordering::Relaxed);
                }
            });
        }
        // It has the input of the first job: the page needs it no more.
        "ready" => LANES.with(|l| {
            let l = &mut l.borrow_mut()[lane];
            l.ready = true;
            if let Some(job) = l.jobs.front_mut() {
                job.input = Vec::new();
            }
        }),
        "absent" => {
            log("worker", &value.as_string().unwrap_or_default());
            work_here(lane);
        }
        "done" => end(lane, value.dyn_ref::<js_sys::Uint8Array>().map(|b| Ok(b.to_vec()))),
        _ => {
            log("worker", &value.as_string().unwrap_or_default());
            drop_worker(lane);
            end(lane, None);
        }
    }
    wake();
}

/// Ends the first job of the lane with `out`, and starts the next one.
fn end(lane: usize, out: Option<Result<Vec<u8>, Stopped>>) {
    let job = LANES.with(|l| {
        let l = &mut l.borrow_mut()[lane];
        l.running = false;
        l.jobs.pop_front()
    });
    if let Some(job) = job {
        (job.reply)(out);
    }
    next(lane);
}

fn drop_worker(lane: usize) {
    let worker = LANES.with(|l| {
        let l = &mut l.borrow_mut()[lane];
        l.ready = false;
        l.worker.take()
    });
    if let Some((w, told)) = worker {
        call(&w, "stop", &[]);
        // This can be its own call.
        told.forget();
    }
}

/// Each frame: a job that the user stopped ends, with its worker if it
/// runs. A job that waits for another one ends too.
pub(super) fn poll() {
    for lane in 0..2 {
        let waiting: Vec<Job> = LANES.with(|l| {
            let l = &mut l.borrow_mut()[lane];
            let first = usize::from(l.running);
            let ends = |j: &Job| j.go.stop.load(Ordering::Relaxed);
            let mut out = Vec::new();
            for i in (first..l.jobs.len()).rev() {
                if ends(&l.jobs[i]) {
                    out.extend(l.jobs.remove(i));
                }
            }
            out
        });
        for job in waiting {
            (job.reply)(Some(Err(Stopped)));
        }
        let stopped = LANES.with(|l| {
            let l = &l.borrow()[lane];
            l.running && l.jobs.front().is_some_and(|j| j.go.stop.load(Ordering::Relaxed))
        });
        if stopped {
            drop_worker(lane);
            end(lane, Some(Err(Stopped)));
        }
    }
}

/// The program in the worker: it waits for the tasks of the page.
pub(super) fn serve() {
    // The numbers of the page are smaller for all time.
    emb_model::object::start_revisions_at(1 << 52);
    let scope: js_sys::Object = js_sys::global();
    let work = Closure::<dyn FnMut(String, String, js_sys::Uint8Array) -> Result<js_sys::Uint8Array, JsValue>>::new(
        |name: String, how: String, input: js_sys::Uint8Array| {
            if let Ok((lang, units)) = serde_json::from_str::<(String, emb_geom::units::Units)>(&how) {
                crate::i18n::set_language(&lang);
                crate::workspace::set_units(units);
            }
            let go = Go::default();
            tell_progress(&go);
            run_packed(&name, &input.to_vec(), &go)
                .map(|b| js_sys::Uint8Array::from(b.as_slice()))
                .map_err(|e| JsValue::from_str(&e))
        },
    );
    let _ = js_sys::Reflect::set(&scope, &"shokujodxWork".into(), work.as_ref());
    work.forget();
}

/// The counts of `go` go to the page, a few times in a second.
fn tell_progress(go: &Go) {
    let (go, last) = (go.clone(), std::cell::Cell::new(None));
    let Ok(post) = js_sys::Reflect::get(&js_sys::global(), &"postMessage".into()) else {
        return;
    };
    let Ok(post) = post.dyn_into::<js_sys::Function>() else {
        return;
    };
    emb_geom::progress::on_told(move || {
        let now = crate::clock::Instant::now();
        let soon = |t: crate::clock::Instant| now.duration_since(t).as_millis() < 100;
        if last.get().is_some_and(soon) {
            return;
        }
        last.set(Some(now));
        let value = js_sys::Array::new();
        for n in [&go.step, &go.total, &go.done] {
            value.push(&JsValue::from_f64(n.load(Ordering::Relaxed) as f64));
        }
        let message = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&message, &"kind".into(), &"step".into());
        let _ = js_sys::Reflect::set(&message, &"value".into(), &value);
        let _ = post.call1(&js_sys::global(), &message);
    });
}

/// What waits for its answer, and its window.
struct Ask {
    label: &'static str,
    go: Go,
    since: crate::clock::Instant,
}

thread_local! {
    static ASKS: RefCell<Vec<Ask>> = const { RefCell::new(Vec::new()) };
}

/// Does `task` for a command that goes on with its result: `then` comes in a
/// later frame, and until then a window with the name `label` and Stop is in
/// front of the program, so the design cannot change.
pub fn ask<T: Task>(
    st: &mut AppState,
    label: &'static str,
    task: T,
    then: impl FnOnce(&mut AppState, T::Out) + 'static,
) {
    let go = Go::default();
    ASKS.with(|a| {
        a.borrow_mut().push(Ask {
            label,
            go: go.clone(),
            since: crate::clock::Instant::now(),
        });
    });
    let mine = go.clone();
    let from = (st.doc_id, st.doc.state_id());
    start_task(task, &go, move |out| {
        ASKS.with(|a| {
            a.borrow_mut()
                .retain(|x| !std::sync::Arc::ptr_eq(&x.go.stop, &mine.stop));
        });
        super::later(move |st| match out {
            Some(out) if (st.doc_id, st.doc.state_id()) == from => then(st, out),
            // A file that came by a drop is in front, for example: the
            // answer is not for this design.
            Some(_) => {
                st.message = crate::i18n::fill("{} stopped: the design changed.", &[&tr(label)]);
            }
            None if mine.stop.load(Ordering::Relaxed) => {
                st.message = crate::i18n::fill("{} stopped. The design did not change.", &[&tr(label)]);
            }
            None => st.message = crate::i18n::fill("{} failed. The design did not change.", &[&tr(label)]),
        });
    });
}

/// `true` while a window waits for the answer of a task.
pub fn asking() -> bool {
    ASKS.with(|a| !a.borrow().is_empty())
}

/// The window of [`ask`].
pub(super) fn window(ctx: &egui::Context) {
    ASKS.with(|a| {
        let asks = a.borrow();
        let Some(ask) = asks.first() else { return };
        egui::Modal::new(egui::Id::new("web_ask")).show(ctx, |ui| {
            ui.set_max_width(320.0_f32.min(ctx.content_rect().width() - 40.0));
            ui.heading(tr(ask.label));
            crate::kit::row(ui, |ui| {
                ui.spinner();
                ui.label(crate::i18n::fill("{} s", &[&ask.since.elapsed().as_secs()]));
            });
            if crate::kit::button(ui, tr("Stop")).clicked() {
                ask.go.stop.store(true, Ordering::Relaxed);
            }
        });
        ctx.request_repaint_after(crate::clock::Duration::from_millis(100));
    });
}
