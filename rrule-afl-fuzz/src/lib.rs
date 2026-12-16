#![allow(
    clippy::missing_panics_doc,
    reason = "fuzzing helpers; a panic here is a harness bug"
)]

//! Helper for fuzzing

pub mod take_data;
pub mod take_rrule;
