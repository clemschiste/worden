use sqlx::SqlitePool;

use crate::core::{error::AppError, model::Core};

pub async fn core_loop(db: &SqlitePool, mut core: Core) -> Result<(), AppError> {
    while let Some(command) = core.command_rx.recv().await {
        if let Err(error) = core.handle_command(command, db).await {
            core.error_tx
                .send(error)
                .await
                .map_err(|_| AppError::ChannelSend)?;
        }
    }

    Ok(())
}
