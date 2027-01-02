//! What the toolchain writes for other programs and reads back.
//!
//! * [`Json`]: one value, two layouts ([`Json::to_string`] on one line,
//!   [`Json::pretty`] for files under version control), and a reader that
//!   refuses what is not JSON and says where. The bytes are a function of the
//!   value: an object keeps its keys in the order they were set.
//! * [`rpc`]: the JSON-RPC messages of a server and the loop that answers them.
//! * [`Sha256`]: the hash that names declarations, files and results.
//! * [`Scratch`]: a folder to hand files over in, gone when it is dropped.
//! * [`shown`]: a path, the same on every system; [`typed`]: the same as a word of a command.
//!
//! No dependencies, inside the workspace or out.

mod json;
mod read;
pub mod rpc;
mod scratch;
mod sha256;
mod shown;
mod write;

pub use json::{Json, Number, Object};
pub use read::{JsonError, MAX_DEPTH};
pub use scratch::Scratch;
pub use sha256::{Sha256, sha256};
pub use shown::{of_windows, shown, typed};
