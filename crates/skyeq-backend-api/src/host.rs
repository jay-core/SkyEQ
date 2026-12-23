//! What every stream host and the window share (card R-10).
//!
//! The window plays, records and runs the system-wide sound through one
//! backend per system: PipeWire on Linux, CoreAudio on the Mac. These types
//! are what it hands them and what they report back, so the window's code
//! is the same on every system. They moved here unchanged from the PipeWire
//! crate, which uses them from here.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crate::DeviceKind;

/// Where a stream plays, or which output or input a capture records, if
/// not the system's default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The output's stable name in its audio system: PipeWire's
    /// `node.name`, CoreAudio's device UID.
    pub name: String,
    /// Never play anywhere else: if the output is missing or goes away, the
    /// stream ends instead of moving to the default output. Tests use this,
    /// so a test signal can never reach your speakers.
    pub only: bool,
    /// Plays at exactly its own level: any volume or mute the system sets on
    /// the stream is put back to unity at once, without changing the volume
    /// the system keeps for other apps. Tests and the measurement sweep use
    /// this, so a volume you set for other apps never changes their signal.
    pub unity: bool,
}

/// What a capture stream records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The system's default input.
    DefaultInput,
    /// The input (a microphone) with this name.
    Input(Target),
    /// What plays on the output with this name: its monitor. Needs no
    /// microphone.
    Monitor(Target),
}

/// Where SkyEQ's sound goes, as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputInfo {
    /// Identity: the output's name, and its route if it has one. The same
    /// headphones on the same jack give the same identity after a reboot.
    pub id: String,
    /// Words for the status line, as `Headphones`.
    pub label: String,
    /// What kind of output it is, as far as the system says.
    pub kind: DeviceKind,
}

/// An output you can pick: a real output, on one of its ports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputChoice {
    /// The same identity as [`OutputInfo::id`] once SkyEQ plays there.
    pub id: String,
    /// The port, as `Speaker`; the output's name when it has no ports.
    pub label: String,
    /// The device, as `Tiger Lake-LP … Audio Controller`; empty if unknown.
    pub device: String,
    /// What kind of output it is, as far as the system says.
    pub kind: DeviceKind,
    /// False when nothing is connected to it, as an HDMI output with no
    /// screen.
    pub usable: bool,
    /// SkyEQ's sound plays here now.
    pub current: bool,
}

/// What the system-wide sound tells the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// Where SkyEQ's sound goes now; `None` while it goes nowhere.
    Output(Option<OutputInfo>),
    /// Whether SkyEQ is the default output now.
    Default(bool),
    /// SkyEQ stopped asking to be the default, for this reason.
    GaveUp(String),
    /// The outputs you can pick, as they are now.
    Outputs(Vec<OutputChoice>),
    /// The output runs at this rate (Hz) now, not the one the chain was
    /// started for: the window starts SkyEQ's output again at this rate.
    /// Only macOS sends it (card R-13); PipeWire converts the rate itself.
    Rate(u32),
    /// System-wide is on, but the output does not play through SkyEQ, for
    /// this reason; `None` once nothing holds it (card R-17).
    Held(Option<String>),
    /// The output plays through SkyEQ only after a set-up, needed for this
    /// reason: [`Link::set_up`] does it. Only Windows sends it (card R-17).
    NeedsSetUp(String),
    /// The system-wide sound ended by itself, for this reason: the window
    /// starts it again (card R-17).
    Stopped(String),
}

/// What the window asks of a backend's system-wide sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// System-wide on or off.
    Default(bool),
    /// Send to this output (an [`OutputChoice::id`]), as picking it in the
    /// system's settings does.
    Choose(String),
    /// Set the system up for SkyEQ, asking for the rights it needs.
    SetUp,
    /// Undo [`Request::SetUp`].
    Remove,
    /// End the system-wide sound and stop.
    Quit,
}

/// A backend's running system-wide sound, as the window holds it on every
/// system: what it asks, what it is told, the dropouts so far, and how its
/// loop ends. Each backend's `System` is a link (card R-13). Dropping it
/// ends the system-wide sound.
pub struct Link {
    /// Hands a request to the backend's loop.
    post: Box<dyn Fn(Request) + Send>,
    /// From the loop.
    reports: Receiver<Report>,
    /// Dropouts SkyEQ caused so far, counted by the loop.
    gaps: Arc<AtomicU32>,
    /// Waits for the loop to end once it is asked to; taken when it is.
    wait: Option<Box<dyn FnOnce() + Send>>,
}

impl core::fmt::Debug for Link {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Link")
            .field("gaps", &self.gaps())
            .finish_non_exhaustive()
    }
}

impl Link {
    /// A link that posts requests with `post`, reads reports from
    /// `reports` and dropouts from `gaps`, and on stopping waits for the
    /// loop with `wait`.
    pub fn new(
        post: impl Fn(Request) + Send + 'static,
        reports: Receiver<Report>,
        gaps: Arc<AtomicU32>,
        wait: impl FnOnce() + Send + 'static,
    ) -> Self {
        Self {
            post: Box::new(post),
            reports,
            gaps,
            wait: Some(Box::new(wait)),
        }
    }

    /// Starts `run` on a thread of its own and links to it: `run` gets the
    /// requests and ends after [`Request::Quit`]. Reports and dropouts are
    /// read as in [`Link::new`].
    ///
    /// # Errors
    /// Why the thread could not start.
    pub fn start(
        run: impl FnOnce(&Receiver<Request>) + Send + 'static,
        reports: Receiver<Report>,
        gaps: Arc<AtomicU32>,
    ) -> Result<Self, String> {
        let (requests, requests_rx) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("skyeq-system".to_owned())
            .spawn(move || run(&requests_rx))
            .map_err(|e| format!("cannot start: {e}"))?;
        let post = move |r| {
            let _ = requests.send(r);
        };
        let wait = move || {
            let _ = handle.join();
        };
        Ok(Self::new(post, reports, gaps, wait))
    }

    /// Ends the system-wide sound, so the apps play straight to the output
    /// again, and waits for the loop.
    pub fn stop(mut self) {
        self.end();
    }

    /// Asks the loop to stop and waits for it, once.
    fn end(&mut self) {
        if let Some(wait) = self.wait.take() {
            self.quit();
            wait();
        }
    }

    /// System-wide on or off.
    pub fn set_default(&self, on: bool) {
        (self.post)(Request::Default(on));
    }

    /// Sends SkyEQ's sound to the output `id` (an [`OutputChoice::id`]), as
    /// picking it in the system's settings does. Nothing happens for an
    /// output that cannot be picked.
    pub fn choose(&self, id: &str) {
        (self.post)(Request::Choose(id.to_owned()));
    }

    /// Sets the system up for SkyEQ, after [`Report::NeedsSetUp`]. Systems
    /// that need no set-up do nothing.
    pub fn set_up(&self) {
        (self.post)(Request::SetUp);
    }

    /// Takes away what [`Link::set_up`] added to the system.
    pub fn remove(&self) {
        (self.post)(Request::Remove);
    }

    /// Asks the loop to end the system-wide sound and stop.
    pub fn quit(&self) {
        (self.post)(Request::Quit);
    }

    /// Reports since the last call, oldest first.
    #[must_use]
    pub fn reports(&self) -> Vec<Report> {
        self.reports.try_iter().collect()
    }

    /// Dropouts SkyEQ caused so far.
    #[must_use]
    pub fn gaps(&self) -> u32 {
        self.gaps.load(Ordering::Relaxed)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn a_link_posts_requests_and_reads_reports_and_gaps() {
        let posted = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = mpsc::channel();
        let gaps = Arc::new(AtomicU32::new(0));
        let link = Link::new(
            {
                let posted = Arc::clone(&posted);
                move |r| posted.lock().unwrap().push(r)
            },
            rx,
            Arc::clone(&gaps),
            || {},
        );
        link.set_default(true);
        link.choose("speakers");
        link.set_up();
        link.remove();
        link.quit();
        assert_eq!(
            *posted.lock().unwrap(),
            [
                Request::Default(true),
                Request::Choose("speakers".to_owned()),
                Request::SetUp,
                Request::Remove,
                Request::Quit
            ]
        );
        tx.send(Report::Default(true)).unwrap();
        tx.send(Report::Rate(44_100)).unwrap();
        assert_eq!(
            link.reports(),
            [Report::Default(true), Report::Rate(44_100)]
        );
        assert_eq!(link.reports(), []);
        gaps.store(3, Ordering::Relaxed);
        assert_eq!(link.gaps(), 3);
    }

    #[test]
    fn a_started_link_runs_until_it_is_stopped() {
        let (tx, reports) = mpsc::channel();
        let ended = Arc::new(AtomicU32::new(0));
        let run = {
            let ended = Arc::clone(&ended);
            move |requests: &Receiver<Request>| {
                for request in requests {
                    match request {
                        Request::Default(on) => tx.send(Report::Default(on)).unwrap(),
                        Request::Quit => break,
                        _ => {}
                    }
                }
                ended.fetch_add(1, Ordering::Relaxed);
            }
        };
        let link = Link::start(run, reports, Arc::new(AtomicU32::new(0))).unwrap();
        link.set_default(true);
        assert_eq!(link.reports.recv(), Ok(Report::Default(true)));
        assert_eq!(ended.load(Ordering::Relaxed), 0);
        link.stop();
        assert_eq!(ended.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn stopping_a_link_quits_and_waits_once() {
        let posted = Arc::new(Mutex::new(Vec::new()));
        let waited = Arc::new(AtomicU32::new(0));
        let (_tx, rx) = mpsc::channel();
        let link = Link::new(
            {
                let posted = Arc::clone(&posted);
                move |r| posted.lock().unwrap().push(r)
            },
            rx,
            Arc::new(AtomicU32::new(0)),
            {
                let waited = Arc::clone(&waited);
                move || {
                    waited.fetch_add(1, Ordering::Relaxed);
                }
            },
        );
        link.stop();
        assert_eq!(*posted.lock().unwrap(), [Request::Quit]);
        assert_eq!(waited.load(Ordering::Relaxed), 1);
    }
}
