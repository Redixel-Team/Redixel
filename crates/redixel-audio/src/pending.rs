//! Plays issued against a clip that was still decoding, held until it
//! resolves. Shared by the native and web backends so the policy cannot drift
//! between them.

use redixel_core::{MusicOptions, SoundId};

use crate::registry::ClipState;

/// How long a sound play may wait on a still-decoding clip before it is
/// dropped, so a sound never fires long after the moment that triggered it.
const MAX_WAIT_SECS: f32 = 2.0;

/// How many sound plays may wait at once. More would release a burst of stale
/// copies the moment a slow decode resolves.
const MAX_WAITING_SOUNDS: usize = 32;

/// A play whose clips have finished decoding and can start: a sound, or a
/// music track of one or more layers, each a clip and its volume.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ReadyPlay {
    Sound {
        clip:   SoundId,
        volume: f32,
        pitch:  f32,
    },
    Music {
        layers:  Vec<(SoundId, f32)>,
        options: MusicOptions,
    },
}

impl ReadyPlay {
    fn state(&self, state: &impl Fn(SoundId) -> ClipState) -> ClipState {
        match self {
            ReadyPlay::Sound { clip, .. } => state(*clip),
            ReadyPlay::Music { layers, .. } => music_state(layers, state),
        }
    }
}

/// Where the clips of a music track stand together: pending while any of
/// them is, failed once every one of them has, and ready otherwise, a layer
/// that failed staying silent.
pub(crate) fn music_state(layers: &[(SoundId, f32)], state: impl Fn(SoundId) -> ClipState) -> ClipState {
    let states: Vec<ClipState> = layers.iter().map(|&(clip, _): &(SoundId, f32)| state(clip)).collect();
    if states.contains(&ClipState::Pending) {
        ClipState::Pending
    } else if states.iter().all(|clip: &ClipState| *clip == ClipState::Failed) {
        ClipState::Failed
    } else {
        ClipState::Ready
    }
}

struct Waiting {
    play: ReadyPlay,
    age:  f32,
}

/// Plays waiting on their clip to decode.
///
/// At most one music play waits at a time, and a newer `play_music` or a
/// `stop_music` replaces or cancels it, so an older music request can never
/// start after a newer one. That is also why it waits with no deadline: a
/// long track may take longer than [`MAX_WAIT_SECS`] to decode.
#[derive(Default)]
pub(crate) struct PendingPlays {
    sounds: Vec<Waiting>,
    music:  Option<Waiting>,
}

impl PendingPlays {
    /// Holds a sound play until its clip resolves, dropping it if
    /// [`MAX_WAITING_SOUNDS`] are already waiting.
    pub(crate) fn wait_sound(&mut self, clip: SoundId, volume: f32, pitch: f32) {
        if self.sounds.len() < MAX_WAITING_SOUNDS {
            self.sounds.push(Waiting {
                play: ReadyPlay::Sound { clip, volume, pitch },
                age:  0.0,
            });
        }
    }

    /// Holds a music play until every one of its layers' clips resolves,
    /// replacing any music play already waiting.
    pub(crate) fn wait_music(&mut self, layers: &[(SoundId, f32)], options: MusicOptions) {
        self.music = Some(Waiting {
            play: ReadyPlay::Music {
                layers: layers.to_vec(),
                options,
            },
            age:  0.0,
        });
    }

    /// Has the waiting music play start its layer number `layer` at `volume`,
    /// reporting whether a music play is waiting at all.
    pub(crate) fn set_music_layer_volume(&mut self, layer: usize, volume: f32) -> bool {
        let Some(Waiting {
            play: ReadyPlay::Music { layers, .. },
            ..
        }) = &mut self.music
        else {
            return false;
        };
        if let Some((_, start)) = layers.get_mut(layer) {
            *start = volume;
        }
        true
    }

    /// Drops the waiting music play, if any.
    pub(crate) fn cancel_music(&mut self) {
        self.music = None;
    }

    /// Ages every waiting play by `dt` seconds and removes the ones whose clip
    /// resolved or that waited too long, returning those whose clip is ready.
    /// `state` reports each clip's current [`ClipState`].
    pub(crate) fn take_ready(&mut self, dt: f32, state: impl Fn(SoundId) -> ClipState) -> Vec<ReadyPlay> {
        let mut ready: Vec<ReadyPlay> = Vec::new();

        self.sounds
            .retain_mut(|waiting: &mut Waiting| keep_waiting(waiting, dt, MAX_WAIT_SECS, &state, &mut ready));

        if let Some(waiting) = &mut self.music
            && !keep_waiting(waiting, dt, f32::INFINITY, &state, &mut ready)
        {
            self.music = None;
        }

        ready
    }
}

/// Settles one waiting play, returning whether it should keep waiting. A play
/// whose clip is ready is pushed onto `ready`, and one still pending after
/// `max_wait` seconds is dropped.
fn keep_waiting(
    waiting: &mut Waiting,
    dt: f32,
    max_wait: f32,
    state: &impl Fn(SoundId) -> ClipState,
    ready: &mut Vec<ReadyPlay>,
) -> bool {
    match waiting.play.state(state) {
        ClipState::Ready => {
            ready.push(waiting.play.clone());
            false
        }
        ClipState::Failed => false,
        ClipState::Pending => {
            waiting.age += dt;
            if waiting.age < max_wait {
                true
            } else {
                log::warn!("A play was dropped after waiting {max_wait}s for its sound to decode.");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIP: SoundId = SoundId::new(0);
    const OTHER: SoundId = SoundId::new(1);

    fn sound(clip: SoundId) -> ReadyPlay {
        ReadyPlay::Sound {
            clip,
            volume: 1.0,
            pitch: 1.0,
        }
    }

    fn music(layers: &[(SoundId, f32)]) -> ReadyPlay {
        ReadyPlay::Music {
            layers:  layers.to_vec(),
            options: MusicOptions::default(),
        }
    }

    #[test]
    fn layered_music_waits_for_every_layer_and_keeps_a_failed_one_silent() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_music(&[(CLIP, 1.0), (OTHER, 0.5)], MusicOptions::default());
        let only_clip_ready = |id: SoundId| -> ClipState {
            if id == CLIP {
                ClipState::Ready
            } else {
                ClipState::Pending
            }
        };
        assert!(pending.take_ready(0.1, only_clip_ready).is_empty());

        let other_failed = |id: SoundId| -> ClipState {
            if id == CLIP {
                ClipState::Ready
            } else {
                ClipState::Failed
            }
        };
        assert_eq!(pending.take_ready(0.1, other_failed), vec![music(&[(CLIP, 1.0), (OTHER, 0.5)])]);

        pending.wait_music(&[(CLIP, 1.0), (OTHER, 1.0)], MusicOptions::default());
        assert!(pending.take_ready(0.1, |_: SoundId| ClipState::Failed).is_empty());
    }

    #[test]
    fn a_layer_volume_set_while_music_waits_is_where_it_starts() {
        let mut pending: PendingPlays = PendingPlays::default();
        assert!(!pending.set_music_layer_volume(0, 0.5));

        pending.wait_music(&[(CLIP, 1.0), (OTHER, 1.0)], MusicOptions::default());
        assert!(pending.set_music_layer_volume(1, 0.25));
        assert!(pending.set_music_layer_volume(7, 0.25));
        assert_eq!(
            pending.take_ready(0.1, |_: SoundId| ClipState::Ready),
            vec![music(&[(CLIP, 1.0), (OTHER, 0.25)])]
        );
    }

    #[test]
    fn a_sound_starts_once_its_clip_is_ready() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_sound(CLIP, 1.0, 1.0);

        assert!(pending.take_ready(0.1, |_: SoundId| ClipState::Pending).is_empty());
        assert_eq!(pending.take_ready(0.1, |_: SoundId| ClipState::Ready), vec![sound(CLIP)]);
        assert!(
            pending.take_ready(0.1, |_: SoundId| ClipState::Ready).is_empty(),
            "a started play must not start again"
        );
    }

    #[test]
    fn a_play_on_a_failed_clip_is_dropped() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_sound(CLIP, 1.0, 1.0);

        assert!(pending.take_ready(0.1, |_: SoundId| ClipState::Failed).is_empty());
        assert!(pending.take_ready(0.1, |_: SoundId| ClipState::Ready).is_empty());
    }

    #[test]
    fn a_play_that_waits_too_long_is_dropped() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_sound(CLIP, 1.0, 1.0);

        assert!(
            pending
                .take_ready(MAX_WAIT_SECS, |_: SoundId| ClipState::Pending)
                .is_empty()
        );
        assert!(pending.take_ready(0.1, |_: SoundId| ClipState::Ready).is_empty());
    }

    #[test]
    fn a_music_play_waits_past_the_sound_deadline() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_music(&[(CLIP, 1.0)], MusicOptions::default());

        assert!(
            pending
                .take_ready(MAX_WAIT_SECS * 10.0, |_: SoundId| ClipState::Pending)
                .is_empty()
        );
        assert_eq!(
            pending.take_ready(0.1, |_: SoundId| ClipState::Ready),
            vec![music(&[(CLIP, 1.0)])],
            "a long track that decodes slowly must still start"
        );
    }

    #[test]
    fn a_newer_music_play_replaces_the_waiting_one() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_music(&[(CLIP, 1.0)], MusicOptions::default());
        pending.wait_music(&[(OTHER, 1.0)], MusicOptions::default());

        assert_eq!(
            pending.take_ready(0.1, |_: SoundId| ClipState::Ready),
            vec![music(&[(OTHER, 1.0)])]
        );
    }

    #[test]
    fn cancelling_music_drops_its_waiting_play() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_music(&[(CLIP, 1.0)], MusicOptions::default());
        pending.cancel_music();

        assert!(pending.take_ready(0.1, |_: SoundId| ClipState::Ready).is_empty());
    }

    #[test]
    fn sound_plays_beyond_the_cap_are_dropped() {
        let mut pending: PendingPlays = PendingPlays::default();
        for _ in 0..MAX_WAITING_SOUNDS + 5 {
            pending.wait_sound(CLIP, 1.0, 1.0);
        }

        assert_eq!(pending.take_ready(0.1, |_: SoundId| ClipState::Ready).len(), MAX_WAITING_SOUNDS);
    }

    #[test]
    fn only_plays_on_resolved_clips_are_taken() {
        let mut pending: PendingPlays = PendingPlays::default();
        pending.wait_sound(CLIP, 1.0, 1.0);
        pending.wait_sound(OTHER, 1.0, 1.0);

        assert_eq!(
            pending.take_ready(0.1, |id: SoundId| if id == CLIP {
                ClipState::Ready
            } else {
                ClipState::Pending
            }),
            vec![sound(CLIP)]
        );
        assert_eq!(pending.take_ready(0.1, |_: SoundId| ClipState::Ready), vec![sound(OTHER)]);
    }
}
