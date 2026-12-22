use std::{fs::OpenOptions, path::PathBuf};
use sqlx::{Pool, Sqlite, SqlitePool, migrate::Migrator, sqlite::{SqliteConnectOptions, SqlitePoolOptions}};

use crate::{config::config::AppConfig, core::error::AppError};

#[derive(Clone, Debug)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: AppConfig,
}

pub async fn db_connect(path: PathBuf) -> Result<Pool<Sqlite>, AppError> {
    // Check if path exists
    let db_exists = path.try_exists()?;

    let db_path = path.join("worden.db");
    let db_path = db_path.to_str().ok_or(AppError::PathError)?;

    // If it does not exists, create it
    if !db_exists {
        let dir_path = path.clone();
        let dir_path = dir_path.to_str().ok_or(AppError::PathError)?;
        print!("Creating a new database in {:?}... ", path);

        std::fs::DirBuilder::new()
            .create(dir_path).map_err(AppError::DatabaseInitError)?;

        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(db_path)
            .map_err(AppError::DatabaseInitError)?;
    } else {
        println!("Using existing database in {:?}.", db_path);
    }

    let database_url = format!("sqlite://{:?}", db_path);

    print!("Connecting to db at {}... ", database_url);

    let db = SqlitePoolOptions::new()
        .max_connections(3)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(db_path)
                .foreign_keys(true)
            )
        .await.map_err(AppError::Database)?;

    print!("Checking for migrations... ");
    MIGRATOR.run(&db).await.map_err(AppError::MigrateError)?;

    println!("Done.");
    Ok(db)

}
// Embeds migrations into the compiled binary
// Empty -> default to "./migrations"
static MIGRATOR: Migrator = sqlx::migrate!();
