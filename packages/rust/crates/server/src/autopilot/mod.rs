//! Autopilot: a program shows a room on its own, from a start by hand or by
//! schedule, until a stop. `docs/autopilot.md` gives the model and the
//! rules of who wins.

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use jiff::ZonedDateTime;

use crate::events::Events;
use crate::storage::Storage;
use crate::store::{JsonStore, Refusal};
use crate::{rooms, server, storage};

mod drive;
mod engine;
mod hands;
mod model;
mod out;
mod plan;
mod routes;
mod schedule;
mod take;
mod tick;

#[cfg(test)]
mod force_tests;
#[cfg(test)]
mod hands_tests;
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
pub(crate) use out::AUTOPILOT;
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

impl Autopilot {
    /// The number of programs of `room`.
    pub(crate) fn programs_of(&self, room: &str) -> usize {
        let file = self.store.get();
        file.programs.iter().filter(|p| p.room == room).count()
    }

    /// Stops the program that runs when it shows `room`, then deletes the
    /// programs of `room`.
    pub(crate) async fn forget_room(&self, room: &str) -> Result<(), Refusal> {
        let file = self.store.get();
        let active = file.active.as_ref().and_then(|a| file.program(&a.program));
        if active.is_some_and(|program| program.room == room) {
            self.stop().await?;
        }
        let store = Arc::clone(&self.store);
        let room = room.to_owned();
        storage::blocking(move || {
            store.edit(|programs| {
                programs.retain(|program| program.room != room);
                Ok(())
            })
        })
        .await?;
        Ok(())
    }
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
