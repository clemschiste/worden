use std::{fs::OpenOptions, path::Path};
use sqlx::{Pool, Sqlite, SqlitePool, sqlite::SqlitePoolOptions, migrate::Migrator};

use crate::config::config::AppConfig;

#[derive(Clone, Debug)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: AppConfig,

}

pub async fn db_connect(path: &str) -> Result<Pool<Sqlite>, sqlx::Error> {
    // Check if path exists
    dbg!(&path);
    let db_exists = Path::new(path).try_exists()?;

    // If it does not exists, create it
    if !db_exists {
        print!("Creating a new database in {}... ", path);

        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(sqlx::Error::Io)?;
    } else {
        println!("Using existing database in {}.", path);
    }

    let database_url = format!("sqlite://{}", path);

    print!("Connecting to db at {}... ", database_url);

    // this piece of code is also common to bin/setup.rs file
    let db = SqlitePoolOptions::new()
        .max_connections(3)
        .connect(&database_url)
        .await?;

    print!("Checking for migrations... ");
    MIGRATOR.run(&db).await?;

    println!("Done.");
    Ok(db)

}
// Embeds migrations into the compiled binary
// Empty -> default to "./migrations"
static MIGRATOR: Migrator = sqlx::migrate!();
