//! ALDER local web interface. `alder ui` starts a small HTTP server on 127.0.0.1 and serves the
//! screens of the app shell (navigation, theme, routing, one JS file per screen under assets/screens/). All logic lives in
//! `service` so it is tested without a browser; `server` only routes requests to it.

pub mod analyses;
pub mod api;
pub mod app;
pub mod assets;
#[cfg(feature = "server")]
pub mod server;
pub mod service;
mod state;
