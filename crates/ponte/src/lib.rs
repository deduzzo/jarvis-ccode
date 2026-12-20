//! Il ponte fra il telefono e il custode: canale iroh da una parte, `custode.sock` dall'altra.

pub mod filtro;

pub use filtro::{Livello, ammessa};
pub mod archivio;
pub mod dosatore;
pub mod ponte;
