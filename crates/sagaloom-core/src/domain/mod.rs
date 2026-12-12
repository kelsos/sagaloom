//! The book's own shapes, typed. Each reads whatever older builds wrote and
//! keeps the fields it doesn't know, so a book saved here still opens in
//! them.

mod bible;
mod chapter;
pub mod edit;
pub mod lenient;
mod meta;
pub mod rename;
mod settings;
pub mod structure;

pub use bible::{Bible, Change, Entry, Lore, NotYet, Relationship, Thread, TimelineEvent};
pub use chapter::{Act, Chapter, Outline, PartRecap};
pub use meta::{Deadline, Meta};
pub use settings::{Backup, Cloud, Connection, ContextSettings, Generation, Settings};
