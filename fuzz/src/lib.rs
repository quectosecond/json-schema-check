//! What the fuzz targets share (`fuzz/README.md`):
//!
//! - [`case`]: how an input's bytes are read as a schema with instances,
//!   written in them or generated from them ([`generate`]);
//! - [`cost`]: how many subschema evaluations a case can take, so that a
//!   schema that is exponential by construction is not run (a timeout is then
//!   a finding);
//! - [`check`]: the properties the targets check;
//! - [`number`]: the slow, simple reference for numbers and equality;
//! - [`reference`]: a slow validator with no depth bound, for a part of the
//!   language;
//! - [`tree`]: the evaluator of the generator's tree, `codegen-tests`' own.
//!
//! Every check panics when it fails; libFuzzer turns that into a crash.

use std::sync::{Mutex, OnceLock, PoisonError, mpsc};
use std::thread;

pub mod case;
pub mod check;
pub mod cost;
pub mod generate;
pub mod number;
pub mod reference;
#[path = "../../codegen-tests/tree.rs"]
#[allow(clippy::all)]
pub mod tree;

/// The worker's stack: the command line's (`src/main.rs`). Reserved, not
/// touched.
const STACK: usize = 512 << 20;

type Job = Box<dyn FnOnce() + Send>;

/// The worker thread, made once per process, and the channel that feeds it.
static WORKER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();

/// Runs `f` on one long-lived thread with a [`STACK`]-byte stack, as the
/// command line runs a validation, and returns its result. A panic there
/// aborts the process through libFuzzer's hook, as one here would (and,
/// without the hook, ends the worker, which fails the call). One worker fed
/// over a channel, because a thread spawned per input is slow (es-regex's
/// fuzz crate).
pub fn on_big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let jobs = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name("big-stack".into())
            .stack_size(STACK)
            .spawn(move || {
                for job in rx {
                    job();
                }
            })
            .expect("spawn the worker");
        Mutex::new(tx)
    });
    let (tx, rx) = mpsc::sync_channel::<T>(1);
    jobs.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(Box::new(move || {
            // The caller waits on `rx`: the send fails only if it is gone.
            let _ = tx.send(f());
        }))
        .expect("the worker is alive");
    rx.recv().expect("the worker ran the job")
}
