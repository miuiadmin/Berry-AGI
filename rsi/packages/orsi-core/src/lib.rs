//! ORSI runtime core: event log, projection, CAS, state machine, adapter protocol.
//!
//! M0 scope: append-only event chain, SQLite projection, content-addressed store,
//! minimal task/run/step/proposal state machines, CLI support, and adapter handshake.

pub mod adapter;
pub mod canonical;
pub mod cas;
pub mod command;
pub mod doctor;
pub mod error;
pub mod event;
pub mod home;
pub mod kernel;
pub mod projection;
pub mod schema;
pub mod state;
pub mod store;
pub mod types;

pub use error::{OrsiError, Result};
pub use types::{
    Actor, ActorKind, Command, EntityStatus, Event, EventDraft, ProposalStatus, RunStatus,
    StepStatus, TaskStatus,
};
