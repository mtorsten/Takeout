use log::{info, warn};

mod cli;
mod scanner;
mod metadata;
mod updater;
mod directory_updater;
mod logger;
mod error;
mod profiler;

use error::{AppResult, AppError};

fn main() -> AppResult<()> {
    use std::process;
    
    // Step 1: Initialize logging system with comprehensive error handling
    if let Err(e) = logger::setup_logging() {
        eprintln!("FATAL: Failed to initialize logging system: {}", e);
        eprintln!("Cannot continue without logging. Please check permissions and disk space.");
        process::exit(1);
    }
    
    // Log startup information
    info!("=== Google Photos Timestamp Updater (Rust) ===");
    logger::log_system_info();
    
    // Step 2: Parse and validate command line arguments
    let args = match cli::parse_args() {
        Ok(args) => {
            logger::log_startup_info(&args.folder_path);
            args
        }
        Err(e) => {
            log::error!("Command-line argument validation failed: {}", e);
            eprintln!("Error: {}", e);
            
            // Provide specific guidance based on error type
            match &e {
                AppError::Cli(error::CliError::MissingFolderPath) => {
                    eprintln!("Usage: {} <folder_path>", std::env::args().next().unwrap_or_else(|| "program".to_string()));
                    eprintln!("Example: {} \"/path/to/Google Photos Export\"", std::env::args().next().unwrap_or_else(|| "program".to_string()));
                }
                AppError::Cli(error::CliError::PathNotFound { path }) => {
                    eprintln!("The specified directory does not exist: {}", path);
                    eprintln!("Please verify the path and try again.");
                }
                AppError::Cli(error::CliError::PermissionDenied { path }) => {
                    eprintln!("Permission denied accessing directory: {}", path);
                    eprintln!("Please check directory permissions and try again.");
                }
                AppError::Cli(error::CliError::NotADirectory { path }) => {
                    eprintln!("The specified path is not a directory: {}", path);
                    eprintln!("Please provide a valid directory path.");
                }
                AppError::Cli(error::CliError::WriteAccessDenied { path }) => {
                    eprintln!("Cannot write to directory: {}", path);
                    eprintln!("Write access is required to update file timestamps.");
                }
                _ => {
                    eprintln!("Please check your command-line arguments and try again.");
                }
            }
            
            process::exit(2);
        }
    };
    
    info!("Target directory: {}", args.folder_path.display());
    
    // Step 3: Execute main processing workflow with comprehensive error handling
    let processing_result = run_processing(&args.folder_path);
    
    // Step 4: Handle processing results and determine exit code
    match processing_result {
        Ok(()) => {
            info!("=== Processing completed successfully ===");
            info!("All operations completed without critical errors.");
            info!("Check the log file for detailed information about the processing.");
            process::exit(0);
        }
        Err(e) => {
            log::error!("=== Processing failed with critical error ===");
            log::error!("Critical error: {}", e);
            eprintln!("CRITICAL ERROR: {}", e);
            
            // Provide detailed user-friendly error messages and recovery suggestions
            match &e {
                AppError::Cli(cli_err) => {
                    eprintln!("\nCommand-line argument issue:");
                    eprintln!("- Check that the folder path is correct and accessible");
                    eprintln!("- Ensure you have read and write permissions to the directory");
                    eprintln!("- Verify the path contains Google Photos export data");
                }
                AppError::Scan(scan_err) => {
                    eprintln!("\nDirectory scanning issue:");
                    eprintln!("- Verify the directory structure is intact");
                    eprintln!("- Check that .supplemental-metadata.json files exist");
                    eprintln!("- Ensure you have read permissions for all subdirectories");
                    eprintln!("- The directory should contain a Google Photos export");
                }
                AppError::Metadata(meta_err) => {
                    eprintln!("\nMetadata processing issue:");
                    eprintln!("- Verify the metadata files are from a valid Google Photos export");
                    eprintln!("- Check that the JSON files are not corrupted");
                    eprintln!("- Ensure the export was completed successfully");
                }
                AppError::Update(update_err) => {
                    eprintln!("\nFile update issue:");
                    eprintln!("- Check that you have write permissions to the media files");
                    eprintln!("- Ensure the files are not currently open in other applications");
                    eprintln!("- Verify the filesystem supports timestamp modifications");
                    eprintln!("- Check available disk space");
                }
                AppError::Logger(log_err) => {
                    eprintln!("\nLogging system issue:");
                    eprintln!("- Check disk space for log file creation");
                    eprintln!("- Verify write permissions in the current directory");
                }
                AppError::Io(io_err) => {
                    eprintln!("\nFile system I/O issue:");
                    eprintln!("- Check disk space and file system health");
                    eprintln!("- Verify file and directory permissions");
                    eprintln!("- Ensure the storage device is functioning properly");
                }
                _ => {
                    eprintln!("\nGeneral processing issue:");
                    eprintln!("- Check the log file for detailed error information");
                    eprintln!("- Verify the Google Photos export is complete and valid");
                    eprintln!("- Ensure sufficient system resources are available");
                }
            }
            
            eprintln!("\nFor detailed error information, check the log file in the current directory.");
            eprintln!("Log files are named: google_photos_updater_YYYYMMDD_HHMMSS.log");
            
            // Exit with appropriate error code based on error type
            let exit_code = match &e {
                AppError::Cli(_) => 2,           // Command-line argument errors
                AppError::Scan(_) => 3,          // Directory scanning errors  
                AppError::Metadata(_) => 4,      // Metadata processing errors
                AppError::Update(_) => 5,        // File update errors
                AppError::Logger(_) => 6,        // Logging errors
                AppError::Io(_) => 7,           // I/O errors
                _ => 1,                         // General errors
            };
            
            process::exit(exit_code);
        }
    }
}

/// Main processing workflow orchestration function
/// 
/// This function coordinates all modules to process Google Photos metadata files:
/// 1. Scans directory for metadata and media files
/// 2. Processes each metadata file with error recovery
/// 3. Updates directory timestamps based on file timestamps
/// 4. Tracks processing statistics and progress
/// 5. Provides comprehensive error handling and recovery
fn run_processing(folder_path: &std::path::Path) -> AppResult<()> {
    use std::time::Instant;
    
    let start_time = Instant::now();
    info!("Starting main processing workflow for: {}", folder_path.display());
    
    // Initialize processing statistics
    let mut processing_stats = ProcessingStats::new();
    let mut processed_file_timestamps = Vec::new();
    
    // Step 1: Scan directory for metadata and media files
    logger::log_operation_start("directory scan", &folder_path.display().to_string());
    let scan_results = scanner::scan_directory(folder_path)?;
    logger::log_scan_complete(
        scan_results.metadata_files.len(),
        scan_results.media_files.len(),
        scan_results.orphaned_media.len()
    );
    
    // Update statistics with scan results
    processing_stats.total_metadata_files = scan_results.metadata_files.len();
    processing_stats.media_without_metadata = scan_results.orphaned_media.len();
    
    // Step 2: Process each metadata file with error recovery
    info!("Processing {} metadata files...", scan_results.metadata_files.len());
    
    for (index, metadata_path) in scan_results.metadata_files.iter().enumerate() {
        let current_file = index + 1;
        
        // Log progress periodically
        if current_file % 10 == 0 || current_file == scan_results.metadata_files.len() {
            logger::log_progress_with_eta(
                current_file,
                scan_results.metadata_files.len(),
                "metadata files",
                start_time
            );
        }
        
        // Process individual metadata file with error recovery
        match process_single_metadata_file_with_timestamp_tracking(metadata_path) {
            Ok(Some((media_path, timestamp))) => {
                processing_stats.successful_updates += 1;
                processed_file_timestamps.push((media_path, timestamp));
                logger::log_operation_success(
                    "timestamp update",
                    &metadata_path.display().to_string()
                );
            }
            Ok(None) => {
                // File was processed but no timestamp was recorded (e.g., file not found)
                processing_stats.failed_updates += 1;
            }
            Err(e) => {
                processing_stats.failed_updates += 1;
                processing_stats.errors.push(format!(
                    "Failed to process {}: {}",
                    metadata_path.display(),
                    e
                ));
                
                // Log error but continue processing
                logger::log_error_and_continue(&e, &format!("processing {}", metadata_path.display()));
            }
        }
    }
    
    // Step 3: Update directory timestamps based on processed files
    if !processed_file_timestamps.is_empty() {
        info!("Updating directory timestamps based on {} processed files...", processed_file_timestamps.len());
        
        // Collect directories from scan results
        let directories = directory_updater::collect_directories_from_scan(
            &scan_results.metadata_files,
            &scan_results.media_files
        );
        
        // Build timestamp map from processed files
        let file_timestamp_map = directory_updater::build_file_timestamp_map(&processed_file_timestamps);
        
        // Update directory timestamps
        match directory_updater::update_directory_timestamps(&directories, &file_timestamp_map) {
            Ok(dir_stats) => {
                info!("Directory timestamp updates completed:");
                info!("  Directories updated: {}", dir_stats.directories_updated);
                info!("  Directories skipped: {}", dir_stats.directories_skipped);
                if !dir_stats.errors.is_empty() {
                    warn!("  Directory update errors: {}", dir_stats.errors.len());
                    for error in &dir_stats.errors {
                        warn!("    {}", error);
                    }
                }
            }
            Err(e) => {
                warn!("Failed to update directory timestamps: {}", e);
                // Don't fail the entire process for directory timestamp errors
            }
        }
    } else {
        info!("No files were successfully processed, skipping directory timestamp updates");
    }
    
    // Step 4: Generate and log final processing summary
    let processing_duration = start_time.elapsed();
    let final_result = logger::ProcessingResult {
        total_metadata_files: processing_stats.total_metadata_files,
        successful_updates: processing_stats.successful_updates,
        failed_updates: processing_stats.failed_updates,
        media_without_metadata: processing_stats.media_without_metadata,
        errors: processing_stats.errors,
    };
    
    logger::log_processing_summary_with_timing(&final_result, processing_duration);
    
    // Determine overall success/failure
    if processing_stats.failed_updates == 0 {
        info!("All metadata files processed successfully!");
        Ok(())
    } else if processing_stats.successful_updates > 0 {
        let success_rate = (processing_stats.successful_updates as f64 / processing_stats.total_metadata_files as f64) * 100.0;
        if success_rate >= 90.0 {
            info!("Processing completed with minor issues ({:.1}% success rate)", success_rate);
            Ok(())
        } else {
            log::warn!("Processing completed with significant issues ({:.1}% success rate)", success_rate);
            Ok(())
        }
    } else {
        log::error!("Processing failed - no files were successfully updated");
        Err(AppError::Update(error::UpdateError::FilesystemError {
            path: folder_path.display().to_string(),
        }))
    }
}

/// Process a single metadata file with comprehensive error handling
/// 
/// This function handles the complete workflow for a single metadata file:
/// 1. Parse the metadata JSON file
/// 2. Extract timestamp information
/// 3. Resolve corresponding media file path
/// 4. Update media file timestamps
fn process_single_metadata_file(metadata_path: &std::path::Path) -> AppResult<()> {
    logger::log_metadata_processing_start(metadata_path);
    
    // Step 1: Parse metadata file
    let metadata = metadata::parse_metadata_file(metadata_path)?;
    
    // Step 2: Extract timestamp from metadata
    let timestamp = metadata::extract_timestamp(&metadata)?;
    
    // Step 3: Resolve corresponding media file path
    let media_path = metadata::resolve_and_validate_media_file(metadata_path)?;
    
    // Step 4: Update media file timestamps
    logger::log_timestamp_update_start(&media_path, &metadata.photo_taken_time.timestamp);
    updater::update_file_timestamps_cross_platform(&media_path, timestamp)?;
    logger::log_timestamp_update_success(&media_path);
    
    Ok(())
}

/// Process a single metadata file with timestamp tracking for directory updates
/// 
/// This function is similar to process_single_metadata_file but also returns
/// the media file path and timestamp for directory timestamp calculations.
/// 
/// Returns:
/// - Ok(Some((media_path, timestamp))) if processing was successful
/// - Ok(None) if processing failed but should continue
/// - Err(error) if a critical error occurred
fn process_single_metadata_file_with_timestamp_tracking(
    metadata_path: &std::path::Path
) -> AppResult<Option<(std::path::PathBuf, std::time::SystemTime)>> {
    logger::log_metadata_processing_start(metadata_path);
    
    // Step 1: Parse metadata file
    let metadata = metadata::parse_metadata_file(metadata_path)?;
    
    // Step 2: Extract timestamp from metadata
    let timestamp = metadata::extract_timestamp(&metadata)?;
    
    // Step 3: Resolve corresponding media file path
    let media_path = metadata::resolve_and_validate_media_file(metadata_path)?;
    
    // Step 4: Update media file timestamps
    logger::log_timestamp_update_start(&media_path, &metadata.photo_taken_time.timestamp);
    updater::update_file_timestamps_cross_platform(&media_path, timestamp)?;
    logger::log_timestamp_update_success(&media_path);
    
    // Return the media path and timestamp for directory processing
    Ok(Some((media_path, timestamp)))
}

/// Processing statistics tracking structure
#[derive(Debug, Default)]
struct ProcessingStats {
    total_metadata_files: usize,
    successful_updates: usize,
    failed_updates: usize,
    media_without_metadata: usize,
    errors: Vec<String>,
}

impl ProcessingStats {
    fn new() -> Self {
        Self::default()
    }
}