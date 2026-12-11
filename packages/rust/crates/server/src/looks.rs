//! The routes of the presets, the basic scenes and the Pads.

use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post, put};

use crate::{basic_scenes, pads, presets, store};

pub(crate) fn looks(
    presets: Arc<presets::Store>,
    basic: Arc<basic_scenes::Store>,
    pads: Arc<pads::Store>,
) -> Router {
    use basic_scenes::BasicScenes;
    use pads::Pads;
    use presets::Presets;
    use store::{add, get as list, remove, replace};
    Router::new()
        .route("/presets", get(list::<Presets>).post(add::<Presets>))
        .route(
            "/presets/{id}",
            put(replace::<Presets>).delete(remove::<Presets>),
        )
        .with_state(presets)
        .merge(
            Router::new()
                .route(
                    "/basic-scenes",
                    get(list::<BasicScenes>).post(add::<BasicScenes>),
                )
                .route("/basic-scenes/active", put(basic_scenes::activate))
                .route(
                    "/basic-scenes/{id}",
                    put(replace::<BasicScenes>).delete(remove::<BasicScenes>),
                )
                .with_state(basic),
        )
        .merge(
            Router::new()
                .route("/pads", get(list::<Pads>))
                .route("/pads/grids", post(add::<Pads>))
                .route(
                    "/pads/grids/{id}",
                    put(replace::<Pads>).delete(remove::<Pads>),
                )
                .with_state(pads),
        )
}
