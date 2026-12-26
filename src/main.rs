use std::collections::HashMap;

use crate::challenges::model::Challenge;
use crate::config::{AppConfig, db_connect};
use crate::core::error::AppError;
use crate::core::model::{Core, CoreCommand, CoreHandle, Snapshot};
use crate::core::thread::core_loop;
use crate::languages::model::LanguageRole;
use crate::languages::service::{default_language_code, list_languages};
use crate::words::list::service::list_words;
use tokio::sync::{mpsc, watch};

pub mod challenges;
pub mod config;
pub mod core;
pub mod languages;
pub mod tui;
pub mod words;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = AppConfig::new("worden")?;
    let db_core = db_connect(config.database_path).await?;

    let words = list_words(&db_core).await.unwrap_or_default();
    let languages = list_languages(&db_core).await.unwrap_or_default();
    let default_studied_language = default_language_code(&db_core, LanguageRole::Studied)
        .await
        .unwrap_or_default();
    let default_translation_language = default_language_code(&db_core, LanguageRole::Translation)
        .await
        .unwrap_or_default();
    let initial_snapshot = Snapshot {
        word_count: words.len() as u32,
        words,
        languages,
        default_studied_language,
        default_translation_language,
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
        challenge_book: HashMap::new(),
    };

    let core_handle = CoreHandle {
        command_tx,
        snapshot_rx,
        challenge_rx,
        error_rx,
    };

    // Core loop
    tokio::spawn(async move { core_loop(&db_core, core).await });

    // Ratatui interface for visualizing
    ratatui::run(|terminal| core_handle.run(terminal))?;

    Ok(())
}
