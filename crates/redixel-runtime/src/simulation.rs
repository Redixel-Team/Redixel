use redixel_core::{Game, RedixelError, game::GameContext};

use crate::{context::Context, time::TimeManager};

/// How the caller should proceed after advancing the fixed-update simulation:
/// every owed step ran (`Continue`), the game requested shutdown mid-step
/// (`Exit`), or a step recorded a fatal error (`Fatal`).
pub(crate) enum StepFlow {
    Continue,
    Exit,
    Fatal(RedixelError),
}

/// Owns the framerate-independent simulation state — timing, the game context,
/// and the game itself — and provides the single fixed-update loop shared by the
/// windowed [`Runtime`](crate::runtime::Runtime) and the
/// [`HeadlessRuntime`](crate::runtime::HeadlessRuntime).
pub(crate) struct SimulationCore<G: Game> {
    pub(crate) time:    TimeManager,
    pub(crate) context: Context<G::Action>,
    pub(crate) game:    G,
    tickrate:           f64,
}

impl<G: Game> SimulationCore<G> {
    /// Bundles the timing, context, and game into one simulation owner. The
    /// tickrate `time` runs at is the configured one, which applies whenever
    /// the transport announces no other.
    pub(crate) fn new(time: TimeManager, context: Context<G::Action>, game: G) -> Self {
        let tickrate: f64 = 1.0 / time.fixed_delta();
        Self {
            time,
            context,
            game,
            tickrate,
        }
    }

    /// Runs `on_start` once and surfaces any error the game recorded.
    pub(crate) fn start(&mut self) -> Result<(), RedixelError> {
        self.game.on_start(&mut self.context);
        match self.context.take_error() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Feeds elapsed real time into the fixed-step accumulator and runs every
    /// owed step: advance the transport, stamp the fixed timing, invoke
    /// `on_fixed_update`, then flush the transport. Stops early on a recorded
    /// error or an exit request.
    ///
    /// The server's authoritative tickrate is adopted **before** the accumulator
    /// is fed (a no-op everywhere but a connected client — see
    /// [`NetworkManager::server_tickrate`](redixel_core::net::NetworkManager::server_tickrate)),
    /// and the configured one is restored once the transport announces none.
    /// Adopting it mid-loop would shrink the step *after* `accumulate` already
    /// clamped against the old, larger one, letting a single frame run far more
    /// than `max_substeps` steps — exactly the catch-up burst the clamp exists
    /// to prevent.
    pub(crate) fn run_fixed_updates(&mut self, frame_delta: f64) -> StepFlow {
        let rate: f64 = self.context.network.server_tickrate().unwrap_or(self.tickrate);
        self.time.set_tickrate(rate);

        self.time.accumulate(frame_delta);
        self.context.set_elapsed(self.time.elapsed_time());

        while self.time.next_fixed_step() {
            self.context.network.update();

            let fixed_delta: f64 = self.time.fixed_delta();
            self.context.set_fixed(fixed_delta, self.time.fixed_tick());
            self.game.on_fixed_update(&mut self.context);
            self.context.network.flush();

            if let Some(e) = self.context.take_error() {
                return StepFlow::Fatal(e);
            }

            if self.context.should_exit() {
                return StepFlow::Exit;
            }
        }

        StepFlow::Continue
    }
}

#[cfg(test)]
mod tests {
    use redixel_core::{ClientId, NetworkChannel, NetworkEvent, NetworkManager, NoOpNetwork};

    use super::*;

    struct Dummy;
    impl Game for Dummy {
        type Action = ();
        fn on_start(&mut self, _ctx: &mut dyn GameContext<()>) {}
        fn on_update(&mut self, _ctx: &mut dyn GameContext<()>) {}
        fn on_render(&mut self, _ctx: &mut dyn GameContext<()>) {}
    }

    struct Announcing(f64);
    impl NetworkManager for Announcing {
        fn poll(&mut self) -> Option<NetworkEvent<'_>> {
            None
        }
        fn send(&mut self, _client: ClientId, _channel: NetworkChannel, _payload: &[u8]) {}
        fn broadcast(&mut self, _channel: NetworkChannel, _payload: &[u8]) {}
        fn is_server(&self) -> bool {
            false
        }
        fn local_client(&self) -> Option<ClientId> {
            Some(1)
        }
        fn is_connected(&self) -> bool {
            true
        }
        fn server_tickrate(&self) -> Option<f64> {
            Some(self.0)
        }
        fn update(&mut self) {}
        fn flush(&mut self) {}
    }

    #[test]
    fn a_swapped_in_transport_sets_the_tickrate_until_it_is_swapped_out() {
        let mut time: TimeManager = TimeManager::new();
        time.set_tickrate(60.0);
        let mut sim: SimulationCore<Dummy> = SimulationCore::new(time, Context::new(), Dummy);

        sim.context.set_network(Box::new(Announcing(30.0)));
        assert!(sim.context.network().local_client().is_some());
        sim.run_fixed_updates(0.0);
        assert!((sim.time.fixed_delta() - 1.0 / 30.0).abs() < 1e-9);

        sim.context.set_network(Box::new(NoOpNetwork));
        assert!(sim.context.network().local_client().is_none());
        sim.run_fixed_updates(0.0);
        assert!((sim.time.fixed_delta() - 1.0 / 60.0).abs() < 1e-9);
    }
}
