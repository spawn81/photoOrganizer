//! Dominio di Organizzatore Foto.
//!
//! Questo crate non dipende da Tauri: tutta la logica (date, piano, esecuzione, undo)
//! si può testare con `cargo test -p photo_core`.

pub mod date;
pub mod error;
pub mod model;

pub use error::{Error, Result};
