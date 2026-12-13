use tokio::net::TcpListener;

use crate::{routes::router::create_router};
use crate::config::config::get_config;
use crate::config::state::{db_connect, AppState};

pub mod words;
pub mod auth;
pub mod middleware;
pub mod routes;
pub mod session;
pub mod user;
pub mod config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {

    let config = get_config()?;
    let db = db_connect(&config.database.database_path).await?;
    let state = AppState { db , config };

    let router = create_router(state);


    let address = "127.0.0.1:3000";
    let listener = TcpListener::bind(address).await?;
    println!("Server available at: {address}");

    axum::serve(listener, router).await?;

    Ok(())
}
