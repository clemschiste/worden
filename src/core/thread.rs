use sqlx::SqlitePool;

use crate::{core::model::Core};

pub async fn core_loop(db: &SqlitePool, mut core: Core) {
    loop {
        // Commands from tui
        while let Some(command) = core.command_rx.recv().await {
            if core.handle_command(command, db).await.is_err() {
                eprintln!("ciao");
                break;
            }
        }
    }
}

