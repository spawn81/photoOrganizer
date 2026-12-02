//! Dominio di Organizzatore Foto.
//!
//! Questo crate non dipende da Tauri: tutta la logica (date, piano, esecuzione, undo)
//! si può testare con `cargo test -p photo_core`.

pub mod cancel;
pub mod conflict;
pub mod date;
pub mod error;
pub mod exec;
pub mod fsops;
pub mod hashing;
pub mod layout;
pub mod manifest;
pub mod model;
pub mod paths;
pub mod plan;
pub mod scan;
pub mod settings;
pub mod undo;
pub mod view;

pub use error::{Error, Result};
