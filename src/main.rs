use std::collections::HashMap;

use tokio::sync::{mpsc, watch};
use crate::challenges::model::Challenge;
use crate::config::config::AppConfig;
use crate::config::state::db_connect;
use crate::core::error::AppError;
use crate::core::model::{Core, CoreCommand, CoreHandle, Snapshot};
use crate::core::thread::core_loop;

pub mod words;
pub mod config;
pub mod challenges;
pub mod tui;
pub mod core;

#[tokio::main]
async fn main() -> anyhow::Result<()> {

    let config = AppConfig::new("worden")?;
    let db_core = db_connect(config.database_path).await?;

    let word_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM words")
        .fetch_one(&db_core)
        .await
        .unwrap_or(0);

    let initial_snapshot = Snapshot {
        word_count: word_count.max(0) as u32,
    };

    let (command_tx, command_rx) = mpsc::channel::<CoreCommand>(10);
    let (challenge_tx, challenge_rx) = mpsc::channel::<Challenge>(10);
    let (error_tx, error_rx) = mpsc::channel::<AppError>(3);
    let (snapshot_tx, snapshot_rx) = watch::channel(initial_snapshot);


    let core = Core {
        command_rx,
        snapshot_tx,
        challenge_tx,
        error_tx,
        challenge_book: HashMap::new()
    };

    let core_handle = CoreHandle {
        command_tx,
        snapshot_rx,
        challenge_rx,
        error_rx,
    };

    // Core loop
    tokio::spawn(async move {
        core_loop(&db_core, core).await
    });

    // Ratatui interface for visualizing
    ratatui::run(|terminal| core_handle.run(terminal))?;
    

    Ok(())
}
