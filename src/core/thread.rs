use sqlx::SqlitePool;

use crate::core::{model::Core};

pub async fn core_loop(db: &SqlitePool, mut core: Core) {
    loop {
        // Commands from tui
        while let Some(command) = core.command_rx.recv().await {
            if let Err(e_command) = core.handle_command(command, db).await {
                if let Err(e) = core.error_tx.send(e_command).await {
                    eprintln!("{e}");
                };
            } 
        }
    }
}
