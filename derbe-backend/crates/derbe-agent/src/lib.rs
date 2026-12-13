//! The leave assistant: turns a chat message into a leave request the user can confirm.
//!
//! It never writes. The model reads the context we load for the signed in user, may call
//! read-only tools that run as that user, and answers with JSON. A proposal is only saved if
//! the user confirms it in the app, which goes through the normal endpoints and their checks.

mod claude;
mod context;
pub mod dto;
pub mod handlers;
mod in_flight;
mod service;
pub mod tools;
mod usage;
