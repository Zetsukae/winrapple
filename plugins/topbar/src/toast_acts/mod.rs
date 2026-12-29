//! The buttons and the reply field an app put on its message, for the cards of the Apple look.
//!
//! The listener that gives us the messages leaves their buttons out, so `store` looks up the one message that is about to
//! be shown, and only that one. Nothing of it is kept beyond the card or written anywhere. `send` hands a click to the app.
//! A button we could not deliver is not shown.

mod parse;
mod send;
mod store;

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, atomic::{AtomicBool, Ordering::Relaxed}};

pub(crate) use send::{helper, press};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The app is told which button it was.
    App,
    /// A link is opened.
    Link,
    Snooze,
    Dismiss,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Button {
    pub(crate) label: String,
    pub(crate) args: String,
    pub(crate) kind: Kind,
}

/// The text field of a message and the button that sends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) id: String,
    pub(crate) hint: String,
    pub(crate) button: usize,
}

/// How long the card stays, as the app asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stay {
    #[default]
    Short,
    Long,
    /// Calls, alarms and reminders wait for an answer.
    UntilAnswered,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Acts {
    pub(crate) buttons: Vec<Button>,
    pub(crate) reply: Option<Reply>,
    /// What the message's fields hold before anybody touches them; the app expects all of them.
    pub(crate) inputs: Vec<(String, String)>,
    pub(crate) snooze_min: u32,
    pub(crate) stay: Stay,
    /// The app's class that takes the clicks.
    pub(crate) clsid: String,
}

impl Acts {
    /// Time on the screen in ms; None: as every card. Without a button there is nothing to wait for.
    pub(crate) fn stay_ms(&self) -> Option<u64> {
        match self.stay {
            Stay::Short => None,
            Stay::UntilAnswered if !self.buttons.is_empty() => Some(3_600_000),
            _ => Some(25_000),
        }
    }

    /// Leaves out the buttons only the app could answer, when it cannot be reached.
    fn reachable(mut self, clsid: Option<String>) -> Self {
        match clsid {
            Some(c) => self.clsid = c,
            None => {
                self.buttons.retain(|b| b.kind != Kind::App);
                self.reply = None;
            }
        }
        self
    }
}

static WANTED: AtomicBool = AtomicBool::new(false);
static FOUND: LazyLock<Mutex<HashMap<u32, Acts>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether the cards show buttons; the thread that reads the messages cannot ask for the look itself.
pub(crate) fn set_wanted(on: bool) {
    WANTED.store(on, Relaxed);
}

/// Looks up the buttons of a message that is about to be shown. Not on the thread of the bar: it reads files.
pub(crate) fn look(id: u32, aumid: &str) {
    if !WANTED.load(Relaxed) {
        return;
    }
    let Some(acts) = store::payload(id).and_then(|xml| parse::parse(&xml)) else { return };
    let clsid = acts.buttons.iter().any(|b| b.kind == Kind::App).then(|| send::activator(aumid)).flatten();
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if found.len() >= 64 {
        found.clear(); // cards that were never shown
    }
    found.insert(id, acts.reachable(clsid));
}

/// The buttons of a message, once.
pub(crate) fn take(id: u32) -> Acts {
    FOUND.lock().unwrap_or_else(|e| e.into_inner()).remove(&id).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_that_cannot_be_reached_keeps_only_what_works_without_it() {
        let b = |kind| Button { label: "x".into(), args: String::new(), kind };
        let acts = Acts { buttons: vec![b(Kind::App), b(Kind::Link), b(Kind::Dismiss)], reply: Some(Reply { id: "r".into(), hint: String::new(), button: 0 }), ..Acts::default() };
        let none = acts.clone().reachable(None);
        assert_eq!(none.buttons.iter().map(|b| b.kind).collect::<Vec<_>>(), [Kind::Link, Kind::Dismiss]);
        assert!(none.reply.is_none() && none.clsid.is_empty());
        let all = acts.reachable(Some("{1}".into()));
        let call = |buttons| Acts { buttons, stay: Stay::UntilAnswered, ..Acts::default() }.stay_ms();
        assert_eq!((call(vec![b(Kind::Dismiss)]), call(vec![]), Acts::default().stay_ms()), (Some(3_600_000), Some(25_000), None));
        assert!(all.buttons.len() == 3 && all.reply.is_some() && all.clsid == "{1}");
    }
}
