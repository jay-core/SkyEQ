//! The chain: EQ → layers → Lift → Protect (concept cards P1-5, R-6, R-14).
//!
//! A [`Chain`] holds two halves, each an equalizer followed by its own
//! simulation [`layers`](crate::layers), the crossfade between them, and
//! [`Protect`]. Its fields are `pub(crate)` and its only constructor is
//! [`Build::build`], which builds Protect from the snapshot: **a chain
//! without Protect cannot be written**, in this crate or any other.
//!
//! The second half runs only while a crossfade plays. Between fades its
//! output would be unused and its state is replaced by the live half's when
//! the next fade starts, so skipping it changes no sample. The cost per frame
//! is highest while fading, and never above two halves and Protect.
//!
//! A change of layers always crossfades, whatever the snapshot asks: layers
//! have no glide of their own, so they never switch abruptly. Layers asked for
//! while a fade runs are kept, and get a fade of their own once it ends.

use crate::bass_boost::BassBoost;
use crate::block::Chunk;
use crate::equalizer::{Equalizer, Tune};
use crate::fade::{CROSSFADE, Crossfade, FADE_LAW, Fade};
use crate::filter::Coeffs;
use crate::layers::{LayerSettings, Layers};
use crate::lift::Lift;
use crate::params::{ParamSnapshot, Transition};
use crate::protect::Protect;
use crate::smooth::{GLIDE, Ramp};
use crate::stage::Stage;
use crate::units::{LinearGain, Rate, Samples};

#[cfg(test)]
mod tests;

/// EQ and layers (two halves, for crossfades) → Protect, for `N` bands and
/// `C` channels.
#[derive(Clone, Copy, Debug)]
pub struct Chain<const N: usize, const C: usize> {
    /// The two halves' equalizers. One plays; the other is silent, or fading
    /// out.
    pub(crate) halves: [Equalizer<N, C>; 2],
    /// The two halves' layers, run after their equalizer.
    pub(crate) layers: [Layers<C>; 2],
    /// Index of the half that plays (0 or 1).
    pub(crate) live: usize,
    /// The crossfade between the halves.
    pub(crate) fade: Crossfade,
    /// Work space for the half that is not live.
    pub(crate) scratch: Chunk<C>,
    /// Bass, after the halves' mix and before Lift (card R-15).
    pub(crate) bass: BassBoost<C>,
    /// Lift, after Bass and before Protect.
    pub(crate) lift: Lift<C>,
    /// The output stage. Always present.
    pub(crate) protect: Protect<C>,
    /// The 20 ms glide at the stream's rate.
    pub(crate) glide: Samples,
    /// The 50 ms crossfade at the stream's rate.
    pub(crate) crossfade: Samples,
    /// The boost ceiling to glide to once the running fade ends. During a
    /// fade the lower of the two halves' ceilings applies, so the mix of the
    /// two never exceeds the device's maximum boost.
    pub(crate) ceiling_after_fade: f64,
    /// Layers asked for during a fade, to fade to once it ends.
    pub(crate) pending: Option<LayerSettings>,
}

/// Making and updating a chain.
pub trait Build<const N: usize, const C: usize>: Sized {
    /// A chain set to `first`, Protect included, state cleared.
    fn build(first: &ParamSnapshot<N>) -> Self;

    /// Applies a newer snapshot: a glide on the live half, or a load into the
    /// silent half and a crossfade, as the snapshot says. Real-time safe.
    ///
    /// A crossfade asked for while one is running does not restart it, which
    /// would jump: the incoming half glides to the newest setting instead, and
    /// the running fade carries on. No change ever produces a step.
    fn apply(&mut self, next: &ParamSnapshot<N>);
}

/// The live one of two and the other.
fn pair<T>(both: &mut [T; 2], live: usize) -> (&mut T, &mut T) {
    let [a, b] = both;
    if live == 0 { (a, b) } else { (b, a) }
}

impl<const N: usize, const C: usize> Chain<N, C> {
    /// Starts a crossfade to the other half. It starts from the live half's
    /// state (so it joins the music mid-stream, not from silence), takes `eq`
    /// if given and `layers`, and fades in from zero.
    fn swap(&mut self, eq: Option<(&[Coeffs; N], LinearGain)>, layers: &LayerSettings) {
        let (live, other) = pair(&mut self.halves, self.live);
        *other = *live;
        if let Some((coeffs, gain)) = eq {
            other.tune(coeffs, gain, Ramp::Jump);
        }
        let (live, other) = pair(&mut self.layers, self.live);
        *other = *live;
        other.retune(layers);
        self.live = 1 - self.live;
        self.fade.start(self.crossfade, FADE_LAW);
    }

    /// The live half's layers.
    fn live_layers(&self) -> &LayerSettings {
        let [a, b] = &self.layers;
        if self.live == 0 {
            &a.settings
        } else {
            &b.settings
        }
    }
}

impl<const N: usize, const C: usize> Build<N, C> for Chain<N, C> {
    fn build(first: &ParamSnapshot<N>) -> Self {
        let mut half = Equalizer::FLAT;
        half.tune(&first.coeffs, first.gain, Ramp::Jump);
        Self {
            halves: [half; 2],
            layers: [Layers::new(&first.layers); 2],
            live: 0,
            fade: Crossfade::IDLE,
            scratch: Chunk::SILENT,
            bass: BassBoost::new(first.rate, first.bass_shelf),
            lift: Lift::new(first.rate, first.lift),
            protect: Protect::new(first),
            glide: first.rate.frames(GLIDE),
            crossfade: first.rate.frames(CROSSFADE),
            ceiling_after_fade: first.ceiling.0,
            pending: None,
        }
    }

    fn apply(&mut self, next: &ParamSnapshot<N>) {
        let glide = Ramp::Glide(self.glide);
        let fading = self.fade.is_active();
        let new_layers = *self.live_layers() != next.layers;
        let transition = if new_layers {
            Transition::Crossfade
        } else {
            next.transition
        };
        match (transition, fading) {
            (Transition::Glide, _) | (Transition::Crossfade, true) => {
                let (live, _) = pair(&mut self.halves, self.live);
                live.tune(&next.coeffs, next.gain, glide);
                self.pending = new_layers.then_some(next.layers);
            }
            (Transition::Crossfade, false) => {
                self.swap(Some((&next.coeffs, next.gain)), &next.layers);
                self.pending = None;
            }
        }
        let during = if self.fade.is_active() {
            self.protect.ceiling_target().min(next.ceiling.0)
        } else {
            next.ceiling.0
        };
        self.bass.set(next.bass_shelf);
        self.lift.set(next.lift);
        self.protect.retune(next, during);
        self.ceiling_after_fade = next.ceiling.0;
    }
}

impl<const N: usize, const C: usize> Stage<C> for Chain<N, C> {
    fn run(&mut self, chunk: &mut Chunk<C>) {
        let fading = self.fade.is_active();
        if fading {
            self.scratch = *chunk;
        }
        let (live, other) = pair(&mut self.halves, self.live);
        let (live_layers, other_layers) = pair(&mut self.layers, self.live);
        live.run(chunk);
        live_layers.run(chunk);
        if fading {
            other.run(&mut self.scratch);
            other_layers.run(&mut self.scratch);
            self.fade.mix(&self.scratch, chunk);
            if !self.fade.is_active() {
                self.protect.retarget_ceiling(self.ceiling_after_fade);
                if let Some(layers) = self.pending.take() {
                    self.swap(None, &layers);
                }
            }
        }
        self.bass.run(chunk);
        self.lift.run(chunk);
        self.protect.run(chunk);
    }

    fn reset(&mut self) {
        for half in &mut self.halves {
            half.reset();
        }
        for layers in &mut self.layers {
            layers.reset();
        }
        self.fade = Crossfade::IDLE;
        if let Some(layers) = self.pending.take() {
            let (live, _) = pair(&mut self.layers, self.live);
            live.retune(&layers);
        }
        self.bass.reset();
        self.lift.reset();
        self.protect.reset();
        self.protect.retarget_ceiling(self.ceiling_after_fade);
    }

    fn latency(&self) -> Samples {
        self.protect.latency()
    }
}
