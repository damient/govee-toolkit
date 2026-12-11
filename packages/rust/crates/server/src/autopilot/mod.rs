//! Autopilot: a program shows a room on its own, from a start by hand or by
//! schedule, until a stop. `docs/autopilot.md` gives the model and the
//! rules of who wins.

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use jiff::ZonedDateTime;

use crate::events::Events;
use crate::storage::Storage;
use crate::store::JsonStore;
use crate::{rooms, server};

mod drive;
mod engine;
mod model;
mod out;
mod plan;
mod routes;
mod schedule;
mod tick;

#[cfg(test)]
mod force_tests;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod schedule_tests;
#[cfg(test)]
mod stop_tests;
#[cfg(test)]
mod tests;

pub(crate) use engine::Autopilot;
pub(crate) use model::Autopilot as File;
pub(crate) use routes::{routes, watch};

pub(crate) type Store = JsonStore<File>;

/// The engine of the server, on the system clock. It runs from
/// [`Autopilot::launch`].
pub(crate) fn engine(
    storage: Option<&Storage>,
    server: &Arc<server::Store>,
    rooms: &Arc<rooms::Store>,
    events: &Events,
    options: &crate::Options,
) -> io::Result<Arc<Autopilot>> {
    let store = Arc::new(Store::open(storage.map(Storage::autopilot))?);
    Ok(Arc::new(Autopilot::new(
        store,
        Arc::clone(server),
        Arc::clone(rooms),
        events.clone(),
        Arc::new(System),
        Arc::new(System),
        options.awake.clone(),
    )))
}

/// The time and the time zone. The tests give a clock that they move.
pub(crate) trait Clock: Send + Sync + Debug {
    fn now(&self) -> ZonedDateTime;
}

/// The seed of the random scenes of a program that starts.
pub(crate) trait Random: Send + Sync + Debug {
    fn seed(&self) -> u64;
}

#[derive(Debug)]
pub(crate) struct System;

impl Clock for System {
    fn now(&self) -> ZonedDateTime {
        ZonedDateTime::now()
    }
}

impl Random for System {
    fn seed(&self) -> u64 {
        uuid::Uuid::new_v4().as_u64_pair().0
    }
}
