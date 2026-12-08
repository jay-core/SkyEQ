//! Which output SkyEQ sends to, and whether SkyEQ is the default output
//! (card R-3). Pure: facts about the graph come in, actions go out, so every
//! rule is tested without PipeWire.
//!
//! Rules:
//! - **On:** SkyEQ remembers your configured default output, sends its sound
//!   there, and becomes the default.
//! - **You pick a real output while on** (in Settings): SkyEQ sends there, and
//!   is made the default again.
//! - **You pick a real output in SkyEQ:** SkyEQ sends there. While on, SkyEQ
//!   stays the default, so apps never play around it for a moment; that output
//!   is the one given back. While off, it becomes your default output, as in
//!   Settings.
//! - **You pick another virtual output while on** (another EQ, a recorder):
//!   SkyEQ steps back. It never fights another program for the default.
//! - **Off, or quitting:** your output becomes the default again.
//! - SkyEQ only ever sends to a real output (one with a device), never to a
//!   virtual one, so two virtual outputs can never feed each other.

use std::time::{Duration, Instant};

/// Claims of the default within [`CLAIM_WINDOW`] before SkyEQ gives up.
const MAX_CLAIMS: usize = 5;

/// How far back claims are counted.
const CLAIM_WINDOW: Duration = Duration::from_secs(10);

/// What the loop must do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Set your configured default output to this output, or remove the
    /// setting (`None`).
    Configure(Option<String>),
    /// Send SkyEQ's sound to this real output.
    Target(String),
    /// SkyEQ stopped being the default, for this reason.
    GaveUp(String),
}

/// The routing rules' state.
#[derive(Debug)]
pub(crate) struct Router {
    /// SkyEQ's own output's name.
    own: String,
    /// System-wide is on.
    want: bool,
    /// Your configured default before SkyEQ took it.
    previous: Option<String>,
    /// The real output SkyEQ sends to.
    chosen: Option<String>,
    /// The configured default, as last seen.
    configured: Option<String>,
    /// When SkyEQ last claimed the default.
    claims: Vec<Instant>,
}

impl Router {
    /// Rules for SkyEQ's output called `own`, System-wide off.
    pub(crate) fn new(own: &str) -> Self {
        Self {
            own: own.to_owned(),
            want: false,
            previous: None,
            chosen: None,
            configured: None,
            claims: Vec::new(),
        }
    }

    /// The real output SkyEQ sends to, if one is chosen.
    pub(crate) fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    /// Turns System-wide on or off.
    pub(crate) fn want(&mut self, on: bool, real: impl Fn(&str) -> bool) -> Vec<Action> {
        let mut actions = Vec::new();
        if on && !self.want {
            self.want = true;
            self.claims.clear();
            if self.configured.as_deref() != Some(self.own.as_str()) {
                self.previous.clone_from(&self.configured);
                if let Some(name) = self.configured.clone().filter(|n| real(n)) {
                    self.chosen = Some(name);
                }
            }
            actions.extend(self.chosen.clone().map(Action::Target));
            actions.push(Action::Configure(Some(self.own.clone())));
        } else if !on && self.want {
            self.want = false;
            actions.extend(self.release());
        }
        actions
    }

    /// Quitting: your output becomes the default again.
    pub(crate) fn quit(&mut self) -> Vec<Action> {
        self.want = false;
        self.release().into_iter().collect()
    }

    /// The configured default changed (by you, by SkyEQ, or by another
    /// program).
    pub(crate) fn configured(
        &mut self,
        value: Option<&str>,
        real: impl Fn(&str) -> bool,
        at: Instant,
    ) -> Vec<Action> {
        self.configured = value.map(str::to_owned);
        match value {
            Some(name) if name == self.own => Vec::new(),
            Some(name) if real(name) => {
                self.chosen = Some(name.to_owned());
                let mut actions = vec![Action::Target(name.to_owned())];
                if self.want {
                    self.previous = Some(name.to_owned());
                    actions.push(self.claim(at));
                }
                actions
            }
            Some(name) => {
                if self.want {
                    self.want = false;
                    vec![Action::GaveUp(format!(
                        "{name} became the default output, so SkyEQ stepped back"
                    ))]
                } else {
                    Vec::new()
                }
            }
            None if self.want => vec![self.claim(at)],
            None => Vec::new(),
        }
    }

    /// You picked the output `name` in SkyEQ. Nothing happens for a virtual
    /// one: SkyEQ only ever sends to a real output.
    pub(crate) fn pick(&mut self, name: &str, real: impl Fn(&str) -> bool) -> Vec<Action> {
        if !real(name) {
            return Vec::new();
        }
        self.chosen = Some(name.to_owned());
        let mut actions = vec![Action::Target(name.to_owned())];
        if self.want {
            self.previous = Some(name.to_owned());
        } else {
            actions.push(Action::Configure(Some(name.to_owned())));
        }
        actions
    }

    /// The output PipeWire plays to by default (used until a configured one
    /// is known).
    pub(crate) fn effective(
        &mut self,
        value: Option<&str>,
        real: impl Fn(&str) -> bool,
    ) -> Vec<Action> {
        match value {
            Some(name) if self.chosen.is_none() && real(name) => {
                self.chosen = Some(name.to_owned());
                vec![Action::Target(name.to_owned())]
            }
            _ => Vec::new(),
        }
    }

    /// The real output SkyEQ sent to went away; PipeWire moves SkyEQ to the
    /// next one, which becomes the chosen one when it is reported.
    pub(crate) fn lost(&mut self, name: &str) {
        if self.chosen.as_deref() == Some(name) {
            self.chosen = None;
        }
    }

    /// Takes the default back, unless SkyEQ has done so too often lately.
    fn claim(&mut self, at: Instant) -> Action {
        self.claims
            .retain(|t| at.saturating_duration_since(*t) < CLAIM_WINDOW);
        if self.claims.len() >= MAX_CLAIMS {
            self.want = false;
            return Action::GaveUp(
                "Another program keeps changing the default output, so SkyEQ stepped back"
                    .to_owned(),
            );
        }
        self.claims.push(at);
        Action::Configure(Some(self.own.clone()))
    }

    /// Gives the default back, if SkyEQ holds it.
    fn release(&mut self) -> Option<Action> {
        (self.configured.as_deref() == Some(self.own.as_str()))
            .then(|| Action::Configure(self.previous.take()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "skyeq_sink";
    const SPEAKERS: &str = "alsa_output.speakers";
    const USB: &str = "alsa_output.usb";

    fn real(name: &str) -> bool {
        name.starts_with("alsa_output")
    }

    /// No action.
    const NOTHING: [Action; 0] = [];

    fn configure(name: &str) -> Action {
        Action::Configure(Some(name.to_owned()))
    }

    #[test]
    fn on_remembers_your_output_and_off_gives_it_back() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        assert_eq!(
            r.configured(Some(SPEAKERS), real, t),
            [Action::Target(SPEAKERS.into())]
        );
        assert_eq!(
            r.want(true, real),
            [Action::Target(SPEAKERS.into()), configure(OWN)]
        );
        // SkyEQ's own change comes back as an event: nothing to do.
        assert_eq!(r.configured(Some(OWN), real, t), NOTHING);
        assert_eq!(r.want(false, real), [configure(SPEAKERS)]);
    }

    #[test]
    fn quitting_gives_the_default_back() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.configured(Some(SPEAKERS), real, t);
        r.want(true, real);
        r.configured(Some(OWN), real, t);
        assert_eq!(r.quit(), [configure(SPEAKERS)]);
        // Nothing to give back when SkyEQ does not hold the default.
        assert_eq!(Router::new(OWN).quit(), NOTHING);
    }

    #[test]
    fn no_configured_default_is_restored_as_none() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.effective(Some(SPEAKERS), real);
        assert_eq!(r.chosen(), Some(SPEAKERS));
        r.want(true, real);
        r.configured(Some(OWN), real, t);
        assert_eq!(r.want(false, real), [Action::Configure(None)]);
    }

    #[test]
    fn picking_a_real_output_while_on_moves_skyeq_there() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.configured(Some(SPEAKERS), real, t);
        r.want(true, real);
        r.configured(Some(OWN), real, t);
        assert_eq!(
            r.configured(Some(USB), real, t),
            [Action::Target(USB.into()), configure(OWN)]
        );
        r.configured(Some(OWN), real, t);
        // Off now returns to the output you picked last.
        assert_eq!(r.want(false, real), [configure(USB)]);
    }

    #[test]
    fn another_virtual_output_makes_skyeq_step_back() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.configured(Some(SPEAKERS), real, t);
        r.want(true, real);
        r.configured(Some(OWN), real, t);
        let actions = r.configured(Some("easyeffects_sink"), real, t);
        assert!(matches!(actions.as_slice(), [Action::GaveUp(_)]));
        // SkyEQ never sends to a virtual output.
        assert_eq!(r.chosen(), Some(SPEAKERS));
        assert_eq!(r.want(false, real), NOTHING);
    }

    #[test]
    fn skyeq_never_fights_for_the_default() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.configured(Some(SPEAKERS), real, t);
        r.want(true, real);
        let mut gave_up = false;
        for i in 0..10_u64 {
            let at = t + Duration::from_millis(i * 100);
            let actions = r.configured(Some(SPEAKERS), real, at);
            if actions.iter().any(|a| matches!(a, Action::GaveUp(_))) {
                gave_up = true;
                break;
            }
            r.configured(Some(OWN), real, at);
        }
        assert!(
            gave_up,
            "SkyEQ must give up after {MAX_CLAIMS} claims in 10 s"
        );
    }

    #[test]
    fn picking_in_skyeq_while_on_keeps_skyeq_the_default() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.configured(Some(SPEAKERS), real, t);
        r.want(true, real);
        r.configured(Some(OWN), real, t);
        assert_eq!(r.pick(USB, real), [Action::Target(USB.into())]);
        assert_eq!(r.chosen(), Some(USB));
        // Off and quitting give back the output you picked last.
        assert_eq!(r.quit(), [configure(USB)]);
    }

    #[test]
    fn picking_in_skyeq_while_off_sets_your_default() {
        let mut r = Router::new(OWN);
        let t = Instant::now();
        r.configured(Some(SPEAKERS), real, t);
        assert_eq!(
            r.pick(USB, real),
            [Action::Target(USB.into()), configure(USB)]
        );
        // The change comes back as an event: SkyEQ keeps sending there.
        assert_eq!(
            r.configured(Some(USB), real, t),
            [Action::Target(USB.into())]
        );
        assert_eq!(
            r.want(true, real),
            [Action::Target(USB.into()), configure(OWN)]
        );
    }

    #[test]
    fn a_virtual_output_cannot_be_picked() {
        let mut r = Router::new(OWN);
        r.effective(Some(SPEAKERS), real);
        assert_eq!(r.pick("easyeffects_sink", real), NOTHING);
        assert_eq!(r.pick(OWN, real), NOTHING);
        assert_eq!(r.chosen(), Some(SPEAKERS));
    }

    #[test]
    fn a_lost_output_is_forgotten() {
        let mut r = Router::new(OWN);
        r.effective(Some(SPEAKERS), real);
        r.lost(SPEAKERS);
        assert_eq!(r.chosen(), None);
        // The next real default is taken up.
        assert_eq!(r.effective(Some(USB), real), [Action::Target(USB.into())]);
    }
}
