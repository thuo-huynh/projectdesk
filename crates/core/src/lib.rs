//! ProjectDesk's domain and storage. No Tauri dependency (docs/adr/0002).

mod deps;
mod excel;
mod domain;
mod health;
mod items;
mod members;
mod migrations;
mod planner;
mod projects;
mod seed;
mod sprints;
mod store;
mod views;

pub use domain::*;
pub use excel::*;
pub use store::{Error, Result, Store};
