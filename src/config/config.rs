use directories::ProjectDirs;
use serde::Serialize;
use std::path::PathBuf;

use crate::core::error::AppError;

#[derive(Debug, Serialize, Clone)]
pub struct AppConfig {
    pub database_path: PathBuf,
}

impl AppConfig {
    pub fn new(app_name: &str) -> Result<AppConfig, AppError> {
        if let Some(app_dirs) = ProjectDirs::from("", "", app_name) {
            Ok(AppConfig {
                database_path: app_dirs.data_dir().to_path_buf(),
            })
        } else {
            Err(AppError::InitializationError)
        }
    }
}
