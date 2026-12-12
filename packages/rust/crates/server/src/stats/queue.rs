//! The events that wait for the next send. `stats.json` in the settings
//! folder keeps them across a restart.

use std::collections::VecDeque;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::clean::{cut, scrub};

/// The queue keeps this many events at most. The oldest go first.
pub(crate) const MAX: usize = 500;
/// An event older than this goes.
pub(crate) const AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// A batch stays under the 256 KiB that the endpoint accepts.
const BATCH_BYTES: usize = 200 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    View,
    Focus,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Source {
    Ui,
    Server,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fault {
    pub(crate) src: Source,
    pub(crate) msg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) at: Option<String>,
}

/// One event of the API contract of the endpoint. `t` is in ms since the
/// Unix epoch, on the clock of the client that made the event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Event {
    pub(crate) sid: String,
    pub(crate) t: u64,
    pub(crate) k: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) p: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) err: Option<Fault>,
}

impl Event {
    /// Cuts each field to the limit of the endpoint, and scrubs the text.
    pub(crate) fn cleaned(mut self, home: Option<&str>) -> Self {
        cut(&mut self.sid, 64);
        for (field, max) in [(&mut self.p, 300), (&mut self.lang, 16)] {
            if let Some(text) = field {
                *text = scrub(text, home);
                cut(text, max);
            }
        }
        if let Some(err) = &mut self.err {
            err.msg = scrub(&err.msg, home);
            cut(&mut err.msg, 500);
            for (field, max) in [(&mut err.stack, 4096), (&mut err.at, 200)] {
                if let Some(text) = field {
                    *text = scrub(text, home);
                    cut(text, max);
                }
            }
        }
        self
    }
}

/// The browser that made an event. The events of one batch share it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Client {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ua: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) shell: Option<Shell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) wd: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Shell {
    Desktop,
    Browser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    #[serde(default)]
    client: Client,
    event: Event,
    /// Names the item while a batch is on its way.
    #[serde(skip)]
    id: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Queue {
    items: VecDeque<Item>,
    next: u64,
}

/// The oldest events that share one client.
#[derive(Debug)]
pub(crate) struct Batch {
    pub(crate) client: Client,
    pub(crate) events: Vec<Event>,
    ids: Vec<u64>,
}

impl Queue {
    /// A file that does not parse gives an empty queue: the events are not
    /// worth an error.
    pub(crate) fn parse(text: &str) -> Self {
        let items: Vec<Item> = serde_json::from_str(text).unwrap_or_default();
        let mut queue = Self::default();
        for item in items {
            queue.add(item.client, item.event);
        }
        queue
    }

    pub(crate) fn text(&self) -> String {
        serde_json::to_string(&self.items).unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.items.clear();
    }

    /// `now` is in ms since the Unix epoch.
    pub(crate) fn push(&mut self, client: Client, event: Event, now: u64) {
        self.add(client, event);
        self.prune(now);
    }

    fn add(&mut self, client: Client, event: Event) {
        self.next += 1;
        self.items.push_back(Item {
            client,
            event,
            id: self.next,
        });
    }

    /// Drops the events older than [`AGE`], then the oldest over [`MAX`].
    /// `true` when an event went.
    pub(crate) fn prune(&mut self, now: u64) -> bool {
        let before = self.items.len();
        let age = u64::try_from(AGE.as_millis()).unwrap_or(u64::MAX);
        let oldest = now.saturating_sub(age);
        self.items.retain(|item| item.event.t >= oldest);
        while self.items.len() > MAX {
            self.items.pop_front();
        }
        self.items.len() != before
    }

    /// The oldest event, and the events after it that share its client.
    pub(crate) fn batch(&self) -> Option<Batch> {
        let first = self.items.front()?;
        let mut batch = Batch {
            client: first.client.clone(),
            events: Vec::new(),
            ids: Vec::new(),
        };
        let mut bytes = 0;
        for item in self.items.iter().filter(|item| item.client == first.client) {
            bytes += serde_json::to_vec(&item.event).map_or(0, |json| json.len()) + 1;
            if !batch.events.is_empty() && bytes > BATCH_BYTES {
                break;
            }
            batch.events.push(item.event.clone());
            batch.ids.push(item.id);
        }
        Some(batch)
    }

    /// Drops the events of `batch` that are still here.
    pub(crate) fn remove(&mut self, batch: &Batch) {
        self.items.retain(|item| !batch.ids.contains(&item.id));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const DAY: u64 = 24 * 60 * 60 * 1000;
    const NOW: u64 = 100 * DAY;

    fn view(t: u64) -> Event {
        Event {
            sid: "s".into(),
            t,
            k: Kind::View,
            p: Some("/".into()),
            lang: None,
            err: None,
        }
    }

    fn browser() -> Client {
        Client {
            ua: Some("Firefox".into()),
            shell: Some(Shell::Browser),
            wd: None,
        }
    }

    #[test]
    fn the_queue_keeps_the_newest_500() {
        let mut queue = Queue::default();
        for n in 0..(MAX as u64 + 20) {
            queue.push(Client::default(), view(NOW + n), NOW + n);
        }
        assert_eq!(queue.len(), MAX);
        assert_eq!(queue.batch().unwrap().events.first().unwrap().t, NOW + 20);
    }

    #[test]
    fn an_event_older_than_7_days_goes() {
        let mut queue = Queue::default();
        queue.push(Client::default(), view(NOW - 8 * DAY), NOW - 8 * DAY);
        queue.push(Client::default(), view(NOW - 6 * DAY), NOW - 6 * DAY);
        assert_eq!(queue.len(), 2);
        assert!(queue.prune(NOW));
        assert_eq!(queue.len(), 1);
        assert!(!queue.prune(NOW));
    }

    #[test]
    fn a_batch_holds_one_client_and_leaves_the_rest() {
        let mut queue = Queue::default();
        queue.push(browser(), view(NOW), NOW);
        queue.push(Client::default(), view(NOW + 1), NOW);
        queue.push(browser(), view(NOW + 2), NOW);
        let batch = queue.batch().unwrap();
        assert_eq!(batch.client, browser());
        assert_eq!(batch.events.len(), 2);
        queue.push(browser(), view(NOW + 3), NOW);
        queue.remove(&batch);
        assert_eq!(queue.len(), 2);
        let next = queue.batch().unwrap();
        assert_eq!(next.client, Client::default());
    }

    #[test]
    fn a_batch_stays_under_the_size_limit() {
        let mut queue = Queue::default();
        for n in 0..200 {
            let mut event = view(NOW + n);
            event.k = Kind::Error;
            event.err = Some(Fault {
                src: Source::Ui,
                msg: "m".into(),
                stack: Some("s".repeat(4096)),
                at: None,
            });
            queue.push(Client::default(), event, NOW);
        }
        let batch = queue.batch().unwrap();
        assert!(batch.events.len() < 200);
        let json = serde_json::to_vec(&batch.events).unwrap();
        assert!(json.len() < 256 * 1024);
    }

    #[test]
    fn the_queue_survives_its_file() {
        let mut queue = Queue::default();
        queue.push(browser(), view(NOW), NOW);
        let again = Queue::parse(&queue.text());
        assert_eq!(again.batch().unwrap().events, vec![view(NOW)]);
        assert!(Queue::parse("not json").is_empty());
    }

    #[test]
    fn a_cleaned_event_fits_the_limits() {
        let mut event = view(NOW);
        event.sid = "x".repeat(100);
        event.lang = Some("l".repeat(40));
        event.err = Some(Fault {
            src: Source::Ui,
            msg: format!("{} from 10.0.0.2", "m".repeat(600)),
            stack: Some("at /home/eve/app.js".into()),
            at: Some("a".repeat(300)),
        });
        let event = event.cleaned(None);
        assert_eq!(event.sid.len(), 64);
        assert_eq!(event.lang.unwrap().len(), 16);
        let err = event.err.unwrap();
        assert_eq!(err.msg.len(), 500);
        assert_eq!(err.stack.as_deref(), Some("at ~/app.js"));
        assert_eq!(err.at.unwrap().len(), 200);
    }
}
