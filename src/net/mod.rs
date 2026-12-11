//! Online play: one player hosts a room (a WebSocket server inside their game),
//! the others join it over the LAN or through any public HTTP tunnel.

pub mod client;
pub(crate) mod io;
pub mod room;
pub mod server;
pub mod url;
pub mod wire;
