//! Background jobs. On the desktop, a job is a thread. A page cannot start a
//! thread: there the work of a [`Task`] runs in a second copy of the program
//! in a worker (`web/work.rs`, ADR 0391), and [`spawn`] runs its job at once,
//! so the frame waits for it. The jobs send their results through a channel,
//! so the code that takes them is the same.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The counts of the progress of a task, and its stop flag.
#[derive(Debug, Clone, Default)]
pub struct Go {
    /// The step that runs, for a task with more steps.
    pub step: Arc<AtomicUsize>,
    /// The parts of the work, and the parts that are done.
    pub total: Arc<AtomicUsize>,
    pub done: Arc<AtomicUsize>,
    /// The user stopped the task.
    pub stop: Arc<AtomicBool>,
}

/// Work with all its inputs, so that it can go to a worker: a type that
/// serde can write and read.
pub trait Task: Serialize + DeserializeOwned + Send + 'static {
    const NAME: &'static str;
    type Out: Serialize + DeserializeOwned + Send + 'static;

    fn run(self, go: &Go) -> Self::Out;

    /// What a stopped task gives, if not nothing: a page stops the worker
    /// and not the work, which gives nothing then.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    fn stopped() -> Option<Self::Out> {
        None
    }
}

/// Starts `task` on a thread (in a page: in a worker). `done` runs on that
/// thread after the result is sent. The receiver gets nothing if the task
/// fails.
pub fn start<T: Task>(task: T, go: &Go, done: impl FnOnce() + Send + 'static) -> std::io::Result<Receiver<T::Out>> {
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(target_arch = "wasm32")]
    crate::web::start_task(task, go, move |out| {
        if let Some(out) = out {
            tx.send(out).ok();
        }
        done();
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (lang, units, go) = (crate::i18n::active(), crate::workspace::units(), go.clone());
        std::thread::Builder::new()
            .name(T::NAME.into())
            .stack_size(crate::resources::JOB_STACK)
            .spawn(move || {
                crate::i18n::set_active(lang);
                crate::workspace::set_units(units);
                tx.send(task.run(&go)).ok();
                done();
            })?;
    }
    Ok(rx)
}

/// The handle of a job.
pub struct Handle<T> {
    #[cfg(not(target_arch = "wasm32"))]
    inner: std::thread::JoinHandle<T>,
    #[cfg(target_arch = "wasm32")]
    value: T,
}

impl<T> Handle<T> {
    pub fn is_finished(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.inner.is_finished();
        #[cfg(target_arch = "wasm32")]
        return true;
    }

    pub fn join(self) -> std::thread::Result<T> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.inner.join();
        #[cfg(target_arch = "wasm32")]
        return Ok(self.value);
    }
}

/// Waits at most `wait` for the result of a job. A page never waits: its
/// result comes between two frames, and a wait needs the clock of `std`,
/// which stops the program there.
pub fn receive<T>(rx: &Receiver<T>, wait: Duration) -> Result<T, RecvTimeoutError> {
    if crate::web::ON {
        return rx.try_recv().map_err(|e| match e {
            TryRecvError::Empty => RecvTimeoutError::Timeout,
            TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
        });
    }
    rx.recv_timeout(wait)
}

/// Starts `f` on a new thread (in a page: runs it now).
pub fn spawn<F, T>(f: F) -> Handle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    #[cfg(not(target_arch = "wasm32"))]
    return Handle {
        inner: std::thread::spawn(f),
    };
    #[cfg(target_arch = "wasm32")]
    return Handle { value: f() };
}

/// Runs the task `name` with the packed input `bytes` and packs its result:
/// what the worker of a page does.
#[cfg(any(target_arch = "wasm32", test))]
pub fn run_packed(name: &str, bytes: &[u8], go: &Go) -> Result<Vec<u8>, String> {
    macro_rules! tasks {
        ($($task:ty),* $(,)?) => {
            $(if name == <$task>::NAME {
                return pack(&unpack::<$task>(bytes)?.run(go));
            })*
        };
    }
    tasks![
        crate::preview::PlanTask,
        crate::recognize_objects::RecognizeTask,
        crate::recognize_objects::MadeAgainTask,
        crate::shape_lettering::ShapesTask,
        crate::shape_lettering::AgainTask,
        crate::vectors::SatinTask,
        crate::fonts::ConvertTask,
        crate::lettering::RouteTask,
        crate::checks::CheckTask,
        crate::fix_stitches::FileCheckTask,
        crate::tilt::TiltTask,
        crate::try_it::PictureTask,
        crate::wizard::PreviewTask,
        crate::wizard::EditTask,
    ];
    Err(format!("no task {name}"))
}

/// A value for the worker of a page and back: MessagePack, with the names of
/// the fields, as the project file has them. Each number comes back to the
/// bit.
#[cfg(any(target_arch = "wasm32", test))]
pub fn pack<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut s = rmp_serde::Serializer::new(&mut out)
        .with_struct_map()
        .with_human_readable();
    value.serialize(&mut s).map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(any(target_arch = "wasm32", test))]
pub fn unpack<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let mut d = rmp_serde::Deserializer::new(bytes).with_human_readable();
    T::deserialize(&mut d).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    /// The worker of a page makes the same stitches as the program: a task
    /// goes packed there and its result comes packed back.
    #[test]
    fn a_task_in_the_worker_gives_the_same_plan() {
        for name in emb_cli::corpus::NAMES {
            let design = emb_cli::corpus::build(name).unwrap();
            let opts = emb_stitch::PlanOptions::default();
            let here = emb_stitch::build_plan(&design, &opts, &mut Default::default());
            let task = pack(&crate::preview::PlanTask::new(&design, opts)).unwrap();
            let out = run_packed(crate::preview::PlanTask::NAME, &task, &Go::default()).unwrap();
            let (plan, _): (emb_stitch::StitchPlan, f64) = unpack(&out).unwrap();
            assert_eq!(format!("{here:?}"), format!("{plan:?}"), "{name}");
        }
        assert!(run_packed("no such task", &[], &Go::default()).is_err());
    }

    /// The worker keeps the stitches by the revisions of the page.
    #[test]
    fn a_design_takes_its_revisions_with_it() {
        let mut st = crate::app::AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.add_sample_objects();
        let d = st.doc.design();
        let mut copy: emb_model::Design = unpack(&pack(d).unwrap()).unwrap();
        assert_ne!(copy.revisions(), d.revisions());
        copy.take_revisions(&d.revisions());
        assert_eq!(copy.revisions(), d.revisions());
    }

    /// The routes of the letters of a font are the same from its parcel.
    #[test]
    fn a_font_makes_the_same_routes_in_the_worker() {
        let font = emb_letter::bundled::font("Lato", "Bold").unwrap();
        let glyphs: Vec<u16> = "Ro".chars().filter_map(|c| font.glyph(c)).collect();
        let task = pack(&crate::lettering::RouteTask::new(&font, glyphs.clone())).unwrap();
        let out = run_packed(crate::lettering::RouteTask::NAME, &task, &Go::default()).unwrap();
        let made: Vec<(u16, Vec<emb_model::ObjectKind>)> = unpack(&out).unwrap();
        assert_eq!(made.len(), 2);
        for (g, route) in &made {
            assert_eq!(font.route(*g).as_deref(), Some(route));
        }
        // And they come in the font of the page.
        let page = emb_letter::bundled::font("Lato", "Bold").unwrap();
        page.give_routes(&glyphs, made.into_iter().collect());
        assert!(!page.routing() && page.has_route(glyphs[0]) && page.routes_made() == 2);
    }
}
