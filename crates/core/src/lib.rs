//! ProjectDesk domain and storage. See CONTEXT.md for the vocabulary and
//! docs/adr/0002 for why this crate has no Tauri dependency.

mod domain;
mod migrations;
mod seed;
mod store;

pub use domain::{Member, State, StateGroup, WorkItem, WorkItemType};
pub use store::{Error, ProjectSummary, Store};
