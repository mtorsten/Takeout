//! Command-line interface and argument parsing module

use std::fs;
use std::path::PathBuf;
use clap::Parser;
use crate::error::{AppResult, CliError, CliResult};

/// Command-line arguments for the Google Photos Timestamp Updater
#[derive(Parser, Debug)]
#[command(name = "google-photos-timestamp-updater-rust")]
#[command(about = "Updates file timestamps based on Google Photos metadata")]
#[command(version)]
pub struct Args {
    /// Path to the folder containing Google Photos export data
    pub folder_path: PathBuf,
}

/// Parse command-line arguments and validate them
pub fn parse_args() -> AppResult<Args> {
    let args = Args::parse();
    
    // Validate the provided path
    validate_path(&args.folder_path)?;
    
    Ok(args)
}

/// Validate that the provided path exists, is a directory, and has proper permissions
pub fn validate_path(path: &PathBuf) -> CliResult<()> {
    // Check if path exists
    if !path.exists() {
        return Err(CliError::PathNotFound {
            path: path.display().to_string(),
        });
    }
    
    // Check if it's a directory
    if !path.is_dir() {
        return Err(CliError::NotADirectory {
            path: path.display().to_string(),
        });
    }
    
    // Test read access
    match fs::read_dir(path) {
        Ok(_) => {},
        Err(err) => {
            return Err(CliError::from_path_validation(path, &err.kind()));
        }
    }
    
    // Test write access by creating a temporary file
    test_write_access(path)?;
    
    Ok(())
}

/// Test write access by attempting to create and delete a temporary file
fn test_write_access(path: &PathBuf) -> CliResult<()> {
    let temp_file = path.join(".temp_write_test");
    
    match fs::write(&temp_file, b"test") {
        Ok(_) => {
            // Clean up the temporary file
            let _ = fs::remove_file(&temp_file);
            Ok(())
        }
        Err(_) => Err(CliError::WriteAccessDenied {
            path: path.display().to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;

    #[test]
    fn test_validate_path_valid_directory() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        let result = validate_path(&path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_path_nonexistent() {
        let path = PathBuf::from("/nonexistent/path");
        
        let result = validate_path(&path);
        assert!(result.is_err());
        
        if let Err(CliError::PathNotFound { path: error_path }) = result {
            assert!(error_path.contains("nonexistent"));
        } else {
            panic!("Expected PathNotFound error");
        }
    }

    #[test]
    fn test_validate_path_file_not_directory() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test_file.txt");
        fs::write(&file_path, "test content").unwrap();
        
        let result = validate_path(&file_path);
        assert!(result.is_err());
        
        if let Err(CliError::NotADirectory { .. }) = result {
            // Expected error type
        } else {
            panic!("Expected NotADirectory error");
        }
    }

    #[test]
    fn test_write_access_success() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        let result = test_write_access(&path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_write_access_readonly() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_path_buf();
        
        // Make directory read-only (this test may not work on all platforms)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o444); // Read-only
            fs::set_permissions(&path, perms).unwrap();
            
            let result = test_write_access(&path);
            assert!(result.is_err());
        }
    }
}