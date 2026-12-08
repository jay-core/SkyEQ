//! The activity log (concept card P1-9, D12 "log").
//!
//! Every change is a line: when, what, the state before and after. Faults
//! from the audio thread and device events are lines too, but they are not
//! undoable. The log **is** the undo history: clicking a change line returns
//! to the state after it, and that return is itself logged, so nothing is
//! ever lost.

use std::time::SystemTime;

use skyeq_backend_api::DeviceEvent;
use skyeq_engine::watchdog::FaultEvent;

use crate::command::Command;
use crate::state::State;

/// Lines kept. Older lines are trimmed in order; the current state is never
/// trimmed.
pub const LOG_CAP: usize = 10_000;

/// Identity of a log line. Increases by one per line, never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u64);

/// A change you made.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// The command.
    pub command: Command,
    /// State before.
    pub before: State,
    /// State after.
    pub after: State,
}

/// What a line records.
#[derive(Clone, Debug, PartialEq)]
pub enum Record {
    /// A change (undoable).
    Change(Box<Change>),
    /// A fault caught on the audio thread.
    Fault(FaultEvent),
    /// A device event.
    Device(DeviceEvent),
}

/// One line.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Identity.
    pub id: EntryId,
    /// When.
    pub at: SystemTime,
    /// What.
    pub record: Record,
}

/// The log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivityLog {
    /// Lines, oldest first.
    pub(crate) entries: Vec<Entry>,
    /// The change line whose `after` is the current state.
    pub(crate) current: Option<EntryId>,
    /// Next identity.
    pub(crate) next: u64,
    /// The changes in effect, oldest first: undo takes back the last one.
    pub(crate) done: Vec<EntryId>,
    /// The changes undone, most recent last: redo puts back the last one.
    /// Cleared by any new change.
    pub(crate) undone: Vec<EntryId>,
}

impl ActivityLog {
    /// Appends a line and trims the oldest past [`LOG_CAP`].
    fn push(&mut self, at: SystemTime, record: Record) -> EntryId {
        let id = EntryId(self.next);
        self.next = self.next.wrapping_add(1);
        self.entries.push(Entry { id, at, record });
        if let Some(excess) = self.entries.len().checked_sub(LOG_CAP)
            && excess > 0
        {
            self.entries.drain(..excess);
        }
        id
    }

    /// Logs a change and makes its `after` the current state.
    pub(crate) fn push_change(&mut self, at: SystemTime, change: Change) -> EntryId {
        let id = self.push(at, Record::Change(Box::new(change)));
        self.current = Some(id);
        id
    }

    /// Logs a fault caught on the audio thread (not undoable).
    pub fn push_fault(&mut self, at: SystemTime, fault: FaultEvent) -> EntryId {
        self.push(at, Record::Fault(fault))
    }

    /// The change recorded on line `id`, if it is a change still kept.
    pub(crate) fn change(&self, id: EntryId) -> Option<&Change> {
        match &self.get(id)?.record {
            Record::Change(change) => Some(change),
            Record::Fault(_) | Record::Device(_) => None,
        }
    }

    /// The change on line `id`, to amend it while a gesture goes on.
    pub(crate) fn change_mut(&mut self, id: EntryId) -> Option<&mut Change> {
        let offset = self.offset(id)?;
        match &mut self.entries.get_mut(offset)?.record {
            Record::Change(change) => Some(change),
            Record::Fault(_) | Record::Device(_) => None,
        }
    }

    /// Where line `id` sits in `entries`. Ids increase by one per line and
    /// lines are only trimmed from the front, so it is a fixed offset from
    /// the first line.
    fn offset(&self, id: EntryId) -> Option<usize> {
        let first = self.entries.first()?.id.0;
        let offset = usize::try_from(id.0.checked_sub(first)?).ok()?;
        self.entries
            .get(offset)
            .filter(|e| e.id == id)
            .map(|_| offset)
    }
}

impl History for ActivityLog {
    fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn get(&self, id: EntryId) -> Option<&Entry> {
        self.entries.get(self.offset(id)?)
    }

    fn current(&self) -> Option<EntryId> {
        self.current
    }
}

/// Reading the log.
pub trait History {
    /// All lines kept, oldest first.
    fn entries(&self) -> &[Entry];

    /// One line.
    fn get(&self, id: EntryId) -> Option<&Entry>;

    /// The change line whose `after` is the current state.
    fn current(&self) -> Option<EntryId>;
}
