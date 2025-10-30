//! Logging system module

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use chrono::Utc;
use env_logger::{Builder, Target};
use log::{info, warn, error, debug, LevelFilter, Record};
use crate::error::{LogError, LogResult, AppResult};

/// Custom writer that writes to both console and file
struct DualWriter {
    file: Arc<Mutex<std::fs::File>>,
}

impl DualWriter {
    fn new(log_file: std::fs::File) -> Self {
        Self {
            file: Arc::new(Mutex::new(log_file)),
        }
    }
}

impl Write for DualWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Write to console (stdout)
        io::stdout().write_all(buf)?;
        io::stdout().flush()?;
        
        // Write to file
        if let Ok(mut file) = self.file.lock() {
            file.write_all(buf)?;
            file.flush()?;
        }
        
        Ok(buf.len())
    }
    
    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush()?;
        if let Ok(mut file) = self.file.lock() {
            file.flush()?;
        }
        Ok(())
    }
}

/// Processing result summary for logging
#[derive(Debug, Clone)]
pub struct ProcessingResult {
    pub total_metadata_files: usize,
    pub successful_updates: usize,
    pub failed_updates: usize,
    pub media_without_metadata: usize,
    pub errors: Vec<String>,
}

/// Set up comprehensive logging system with both console and file output
pub fn setup_logging() -> AppResult<()> {
    setup_logging_with_file(None)
}

/// Set up logging with optional custom log file path
pub fn setup_logging_with_file(log_file_path: Option<PathBuf>) -> AppResult<()> {
    // Create log file path if not provided
    let log_path = log_file_path.unwrap_or_else(|| {
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        PathBuf::from(format!("google_photos_updater_{}.log", timestamp))
    });
    
    // Ensure log directory exists
    if let Some(parent) = log_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|_| LogError::LogDirectoryNotFound {
                    path: parent.display().to_string(),
                })?;
        }
    }
    
    // Create log file with proper options
    let log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(true)
        .open(&log_path)
        .map_err(|_| LogError::LogFileCreation {
            path: log_path.display().to_string(),
        })?;
    
    // Set up environment variable for log level if not already set
    if std::env::var("RUST_LOG").is_err() {
        std::env::set_var("RUST_LOG", "info");
    }
    
    // Configure env_logger with custom format and dual output
    Builder::from_default_env()
        .target(Target::Stdout)
        .filter_level(LevelFilter::Info)
        .format(|buf, record| {
            let timestamp = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
            let level = record.level();
            let target = record.target();
            let message = record.args();
            
            // Format: timestamp [LEVEL] target - message
            writeln!(buf, "{} [{}] {} - {}", timestamp, level, target, message)
        })
        .init();
    
    // Also write to log file directly for the initialization message
    write_to_log_file(&log_path, &format!(
        "{} [INFO] google_photos_timestamp_updater_rust::logger - Logging initialized - log file: {}",
        Utc::now().format("%Y-%m-%d %H:%M:%S UTC"),
        log_path.display()
    ))?;
    
    info!("Logging initialized - log file: {}", log_path.display());
    
    Ok(())
}

/// Write a message directly to the log file
fn write_to_log_file(log_path: &Path, message: &str) -> AppResult<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(true)
        .open(log_path)
        .map_err(|_| LogError::WriteFailure {
            path: log_path.display().to_string(),
        })?;
    
    writeln!(file, "{}", message)
        .map_err(|_| LogError::WriteFailure {
            path: log_path.display().to_string(),
        })?;
    
    file.flush()
        .map_err(|_| LogError::WriteFailure {
            path: log_path.display().to_string(),
        })?;
    
    Ok(())
}

/// Set up logging with specific log level
pub fn setup_logging_with_level(level: LevelFilter) -> AppResult<()> {
    let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
    let log_path = PathBuf::from(format!("google_photos_updater_{}.log", timestamp));
    
    // Ensure log directory exists
    if let Some(parent) = log_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|_| LogError::LogDirectoryNotFound {
                    path: parent.display().to_string(),
                })?;
        }
    }
    
    // Create log file
    let _log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(true)
        .open(&log_path)
        .map_err(|_| LogError::LogFileCreation {
            path: log_path.display().to_string(),
        })?;
    
    // Configure env_logger with specified level
    Builder::from_default_env()
        .target(Target::Stdout)
        .filter_level(level)
        .format(|buf, record| {
            let timestamp = Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
            writeln!(
                buf,
                "{} [{}] {} - {}",
                timestamp,
                record.level(),
                record.target(),
                record.args()
            )
        })
        .init();
    
    info!("Logging initialized with level {:?} - log file: {}", level, log_path.display());
    
    Ok(())
}

/// Log progress information during processing with enhanced formatting
pub fn log_progress(current: usize, total: usize, item_type: &str) {
    if total > 0 {
        let percentage = (current as f64 / total as f64) * 100.0;
        info!("Processing {}: {}/{} ({:.1}%)", item_type, current, total, percentage);
        
        // Log milestone progress at 25%, 50%, 75%, and 100%
        if percentage >= 25.0 && (current - 1) as f64 / total as f64 * 100.0 < 25.0 {
            info!("Progress milestone: 25% of {} completed", item_type);
        } else if percentage >= 50.0 && (current - 1) as f64 / total as f64 * 100.0 < 50.0 {
            info!("Progress milestone: 50% of {} completed", item_type);
        } else if percentage >= 75.0 && (current - 1) as f64 / total as f64 * 100.0 < 75.0 {
            info!("Progress milestone: 75% of {} completed", item_type);
        } else if percentage >= 100.0 {
            info!("Progress milestone: 100% of {} completed", item_type);
        }
    } else {
        info!("Processing {}: {} items processed", item_type, current);
    }
}

/// Log progress with estimated time remaining
pub fn log_progress_with_eta(current: usize, total: usize, item_type: &str, start_time: std::time::Instant) {
    if total > 0 && current > 0 {
        let percentage = (current as f64 / total as f64) * 100.0;
        let elapsed = start_time.elapsed();
        let estimated_total = elapsed.as_secs_f64() * (total as f64 / current as f64);
        let eta = estimated_total - elapsed.as_secs_f64();
        
        if eta > 0.0 {
            let eta_minutes = (eta / 60.0) as u64;
            let eta_seconds = (eta % 60.0) as u64;
            info!(
                "Processing {}: {}/{} ({:.1}%) - ETA: {}m {}s",
                item_type, current, total, percentage, eta_minutes, eta_seconds
            );
        } else {
            log_progress(current, total, item_type);
        }
    } else {
        log_progress(current, total, item_type);
    }
}

/// Log batch progress for large operations
pub fn log_batch_progress(batch_num: usize, total_batches: usize, batch_size: usize, item_type: &str) {
    let percentage = (batch_num as f64 / total_batches as f64) * 100.0;
    info!(
        "Processing batch {}/{} ({:.1}%) - {} {} per batch",
        batch_num, total_batches, percentage, batch_size, item_type
    );
}

/// Log processing summary at completion with enhanced details
pub fn log_processing_summary(result: &ProcessingResult) {
    info!("=== Processing Summary ===");
    info!("Total metadata files found: {}", result.total_metadata_files);
    info!("Successful timestamp updates: {}", result.successful_updates);
    info!("Failed updates: {}", result.failed_updates);
    info!("Media files without metadata: {}", result.media_without_metadata);
    
    // Calculate and display success rate
    let success_rate = if result.total_metadata_files > 0 {
        (result.successful_updates as f64 / result.total_metadata_files as f64) * 100.0
    } else {
        0.0
    };
    info!("Success rate: {:.1}%", success_rate);
    
    // Log warnings for issues encountered
    if result.failed_updates > 0 {
        warn!("Failed to update {} files - check permissions and file accessibility", result.failed_updates);
    }
    
    if result.media_without_metadata > 0 {
        warn!("Found {} media files without corresponding metadata", result.media_without_metadata);
    }
    
    // Log detailed error information if present
    if !result.errors.is_empty() {
        error!("Detailed error information ({} errors):", result.errors.len());
        for (i, error_msg) in result.errors.iter().enumerate() {
            error!("  {}. {}", i + 1, error_msg);
        }
    }
    
    // Overall status assessment
    if result.failed_updates == 0 && result.errors.is_empty() {
        info!("Processing completed successfully with no errors");
    } else if success_rate >= 90.0 {
        warn!("Processing completed with minor issues");
    } else if success_rate >= 50.0 {
        warn!("Processing completed with significant issues");
    } else {
        error!("Processing completed with major issues - review errors above");
    }
    
    info!("=== End Summary ===");
}

/// Log processing summary with timing information
pub fn log_processing_summary_with_timing(result: &ProcessingResult, duration: std::time::Duration) {
    info!("=== Processing Summary ===");
    info!("Processing duration: {:.2} seconds", duration.as_secs_f64());
    
    if result.total_metadata_files > 0 {
        let files_per_second = result.total_metadata_files as f64 / duration.as_secs_f64();
        info!("Processing rate: {:.1} files/second", files_per_second);
    }
    
    // Call the regular summary function for detailed results
    log_processing_summary(result);
}

/// Log file operation with context
pub fn log_file_operation(operation: &str, file_path: &Path, success: bool) {
    if success {
        info!("{}: {}", operation, file_path.display());
    } else {
        error!("Failed {}: {}", operation, file_path.display());
    }
}

/// Log error with context and continue processing
pub fn log_error_and_continue(error: &crate::error::AppError, context: &str) {
    error!("Error in {}: {}", context, error);
    warn!("Continuing with next item...");
}

/// Create a structured log entry for debugging
pub fn log_debug_info(component: &str, details: &str) {
    debug!("[{}] {}", component, details);
}

/// Log structured information for different operation types
pub fn log_operation_start(operation: &str, target: &str) {
    info!("Starting {} for: {}", operation, target);
}

pub fn log_operation_success(operation: &str, target: &str) {
    info!("Successfully completed {} for: {}", operation, target);
}

pub fn log_operation_failure(operation: &str, target: &str, error: &str) {
    error!("Failed {} for: {} - Error: {}", operation, target, error);
}

/// Log scanning operations with structured information
pub fn log_scan_start(directory: &Path) {
    info!("Starting directory scan: {}", directory.display());
}

pub fn log_scan_progress(files_found: usize, directories_scanned: usize) {
    debug!("Scan progress: {} files found, {} directories scanned", files_found, directories_scanned);
}

pub fn log_scan_complete(metadata_files: usize, media_files: usize, orphaned_files: usize) {
    info!("Directory scan complete:");
    info!("  - Metadata files found: {}", metadata_files);
    info!("  - Media files found: {}", media_files);
    if orphaned_files > 0 {
        warn!("  - Orphaned media files (no metadata): {}", orphaned_files);
    }
}

/// Log metadata processing operations
pub fn log_metadata_processing_start(file_path: &Path) {
    debug!("Processing metadata file: {}", file_path.display());
}

pub fn log_metadata_parsing_success(file_path: &Path, timestamp: &str) {
    debug!("Successfully parsed metadata from: {} - timestamp: {}", file_path.display(), timestamp);
}

pub fn log_metadata_parsing_failure(file_path: &Path, error: &str) {
    error!("Failed to parse metadata from: {} - Error: {}", file_path.display(), error);
}

/// Log timestamp update operations
pub fn log_timestamp_update_start(file_path: &Path, timestamp: &str) {
    debug!("Updating timestamps for: {} - new timestamp: {}", file_path.display(), timestamp);
}

pub fn log_timestamp_update_success(file_path: &Path) {
    info!("Successfully updated timestamps for: {}", file_path.display());
}

pub fn log_timestamp_update_failure(file_path: &Path, error: &str) {
    error!("Failed to update timestamps for: {} - Error: {}", file_path.display(), error);
}

/// Log validation operations
pub fn log_validation_start(path: &Path, validation_type: &str) {
    debug!("Starting {} validation for: {}", validation_type, path.display());
}

pub fn log_validation_success(path: &Path, validation_type: &str) {
    debug!("{} validation successful for: {}", validation_type, path.display());
}

pub fn log_validation_failure(path: &Path, validation_type: &str, error: &str) {
    error!("{} validation failed for: {} - Error: {}", validation_type, path.display(), error);
}

/// Log system information and environment details
pub fn log_system_info() {
    info!("System information:");
    info!("  - OS: {}", std::env::consts::OS);
    info!("  - Architecture: {}", std::env::consts::ARCH);
    info!("  - Application: Google Photos Timestamp Updater (Rust)");
    
    if let Ok(current_dir) = std::env::current_dir() {
        info!("  - Working directory: {}", current_dir.display());
    }
}

/// Log configuration and startup information
pub fn log_startup_info(folder_path: &Path) {
    log_system_info();
    info!("Configuration:");
    info!("  - Target folder: {}", folder_path.display());
    info!("  - Log level: {}", log::max_level());
}

/// Log warning for potential issues
pub fn log_warning_with_context(context: &str, warning: &str) {
    warn!("[{}] {}", context, warning);
}

/// Log informational message with context
pub fn log_info_with_context(context: &str, message: &str) {
    info!("[{}] {}", context, message);
}

/// Log error with context and suggested action
pub fn log_error_with_suggestion(context: &str, error: &str, suggestion: &str) {
    error!("[{}] Error: {}", context, error);
    info!("[{}] Suggestion: {}", context, suggestion);
}