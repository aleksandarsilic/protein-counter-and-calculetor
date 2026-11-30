//! Self-hosted API for Protein Calculator and Counter.
//!
//! Built on Axum and SQLx, with one storage contract over two backends: SQLite
//! for local development and tests, MySQL in production.

pub mod app;
pub mod billing;
pub mod config;
pub mod db;
pub mod docs;
pub mod error;
pub mod flows;
pub mod foods;
pub mod limits;
pub mod logging;
pub mod mailer;
pub mod middleware;
pub mod routers;
pub mod security;
pub mod sessions;
pub mod users;
