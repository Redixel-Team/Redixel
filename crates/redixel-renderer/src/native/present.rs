//! Presenting swapchain images on a dedicated thread.

use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use hal::Queue as _;
use redixel_core::RedixelError;
use wgpu_hal as hal;

use super::api::gpu_err;

/// How long a spinning join polls before it falls back to blocking.
const SPIN_BUDGET: Duration = Duration::from_millis(2);

/// Slots each channel holds: one present is in flight at a time, and a bounded
/// channel allocates its slots up front, so sending never allocates.
const CHANNEL_SLOTS: usize = 1;

/// What the present thread reports back for each image.
pub(super) type PresentResult = Result<(), hal::SurfaceError>;

/// One image to present, with shared handles to the queue and surface it
/// belongs to, held only for the duration of the present.
pub(super) struct PresentJob<A: hal::Api> {
    pub(super) queue:   Arc<A::Queue>,
    pub(super) surface: Arc<A::Surface>,
    pub(super) texture: A::SurfaceTexture,
}

/// Presents swapchain images on a dedicated thread, so the game's next frame
/// runs while the present call blocks in the driver and compositor.
///
/// Queue operations must be externally synchronised, so at most one present is
/// in flight, and the frame thread [`join`](Self::join)s it before its next
/// acquire, submit or idle wait. The worker releases its queue and surface
/// handles before reporting, so after a join the frame thread holds the only
/// references again.
///
/// The thread starts on the first [`submit`](Self::submit), from the frame
/// thread, so it inherits that thread's CPU affinity: the runtime keeps the
/// frame thread off the CPUs servicing GPU interrupts, and the renderer itself
/// is built on another thread before that happens.
pub(super) struct Presenter<A: hal::Api> {
    jobs:    Option<SyncSender<PresentJob<A>>>,
    done:    Receiver<PresentResult>,
    idle:    Option<(Receiver<PresentJob<A>>, SyncSender<PresentResult>)>,
    pending: bool,
    spin:    bool,
    thread:  Option<JoinHandle<()>>,
}

impl<A: hal::Api> Presenter<A> {
    /// With `spin`, [`join`](Self::join) busy-waits for up to [`SPIN_BUDGET`]
    /// before blocking, which saves the wake-up latency at the cost of a busy
    /// core; the present thread itself always blocks, since spinning there
    /// starves the frame thread.
    pub(super) fn new(spin: bool) -> Self {
        let (jobs, inbox): (SyncSender<PresentJob<A>>, Receiver<PresentJob<A>>) = mpsc::sync_channel(CHANNEL_SLOTS);
        let (report, done): (SyncSender<PresentResult>, Receiver<PresentResult>) = mpsc::sync_channel(CHANNEL_SLOTS);

        Self {
            jobs: Some(jobs),
            done,
            idle: Some((inbox, report)),
            pending: false,
            spin,
            thread: None,
        }
    }

    fn start(
        inbox: Receiver<PresentJob<A>>,
        report: SyncSender<PresentResult>,
    ) -> Result<JoinHandle<()>, RedixelError> {
        thread::Builder::new()
            .name(String::from("redixel-present"))
            .spawn(move || {
                for job in inbox {
                    let PresentJob {
                        queue,
                        surface,
                        texture,
                    } = job;
                    // SAFETY: the frame thread queues a job only after
                    // submitting the work that renders `texture`, and touches
                    // neither the queue nor the swapchain again until it has
                    // received this job's result.
                    let result: PresentResult = unsafe { queue.present(&surface, texture) };
                    drop(queue);
                    drop(surface);
                    if report.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(gpu_err)
    }

    pub(super) fn submit(&mut self, job: PresentJob<A>) -> Result<(), RedixelError> {
        if let Some((inbox, report)) = self.idle.take() {
            self.thread = Some(Self::start(inbox, report)?);
        }

        let jobs: &SyncSender<PresentJob<A>> =
            self.jobs.as_ref().ok_or_else(|| gpu_err("present thread is stopped"))?;
        jobs.send(job)
            .map_err(|_: mpsc::SendError<PresentJob<A>>| gpu_err("present thread is stopped"))?;
        self.pending = true;
        Ok(())
    }

    /// Waits for the present in flight, if any, and returns its result.
    pub(super) fn join(&mut self) -> PresentResult {
        if !std::mem::take(&mut self.pending) {
            return Ok(());
        }

        if self.spin {
            let started: Instant = Instant::now();
            while started.elapsed() < SPIN_BUDGET {
                match self.done.try_recv() {
                    Ok(result) => return result,
                    Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => std::hint::spin_loop(),
                }
            }
        }

        self.done
            .recv()
            .unwrap_or(Err(hal::SurfaceError::Other("present thread stopped")))
    }
}

impl<A: hal::Api> Drop for Presenter<A> {
    fn drop(&mut self) {
        let _ = self.join();
        self.jobs.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
