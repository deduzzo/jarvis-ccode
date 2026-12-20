//! Il ponte fra il telefono e il custode: canale iroh da una parte, `custode.sock` dall'altra.

pub mod filtro;

pub use filtro::{Livello, ammessa, evento_al_telefono};
pub mod archivio;
pub mod coda;
pub mod dosatore;
pub mod freno;
pub mod mockup;
pub mod ponte;
pub mod postino;
pub mod vedetta;
