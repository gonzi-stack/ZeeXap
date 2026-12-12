pub mod archive;
pub mod backup;
pub mod commands;
pub mod config;
pub mod connections;
pub mod deploy;
pub mod download;
pub mod error;
pub mod fsutil;
pub mod layout;
pub mod logging;
pub mod mcp;
pub mod mysql_ini;
pub mod phpmyadmin;
pub mod platform;
pub mod ports;
pub mod process;
pub mod repair;
pub mod schedule;
pub mod schemas;
pub mod service;
pub mod settings;
pub mod sql;
pub mod stack;
pub mod state;
pub mod supervisor;

pub use error::{Result, ZeexapError};

pub const APP_NAME: &str = "zeexap";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ATTRIBUTION: &str =
    "zeexap, panel de control de gonzi-stack (https://github.com/gonzi-stack)";
pub const PORT_SEARCH_SPAN: u16 = 120;
