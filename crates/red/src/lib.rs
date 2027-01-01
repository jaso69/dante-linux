//! Lo que PatchRed sabe hacer con una red Dante, sin interfaz: encontrar los equipos,
//! leer sus canales, conectarlos y guardar cómo estaban.

pub mod idioma;
mod link;
mod model;
mod net;
pub mod preset;

pub use link::{Link, check_name};
pub use model::{Change, Device, Health, Kind, Rx, Source, Status, Tx};
pub use net::{Net, Notice, Options};
