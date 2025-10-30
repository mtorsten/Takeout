//! Google Photos Timestamp Updater (Rust)
//! 
//! A command-line tool that processes Google Photos export data to update file timestamps
//! based on metadata. The tool reads supplemental metadata files containing photoTakenTime
//! information and applies these timestamps to the corresponding media files.

pub mod cli;
pub mod scanner;
pub mod metadata;
pub mod updater;
pub mod directory_updater;
pub mod logger;
pub mod error;
pub mod profiler;

pub use error::AppError;