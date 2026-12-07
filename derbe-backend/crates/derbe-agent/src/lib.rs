//! The leave assistant: turns a chat message into a leave request the user can confirm.
//!
//! It never writes. The model gets no tools: it reads the context we load for the signed in
//! user and answers with JSON. A proposal is only saved if the user confirms it in the app,
//! which goes through the normal `POST /leaveRequests` endpoint and all of its checks.

mod claude;
mod context;
pub mod dto;
pub mod handlers;
mod in_flight;
mod service;
mod usage;
