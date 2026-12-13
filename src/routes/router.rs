use axum::{
    Extension, Router, extract::State, http::StatusCode, middleware::{from_fn, from_fn_with_state}, response::Html, routing::{delete, get, post},
};
use askama::Template;
use tower_http::services::ServeDir;

use crate::auth::middleware::{AuthContext, middleware_auth};
use crate::middleware::logger::*;
use crate::middleware::origin::*;
use crate::words::{create::handler::post_word, delete::handler::delete_word};
use crate::{auth, config::state::AppState};
use crate::routes::paths;

pub fn create_router(state: AppState) -> Router {
    // Protected routes (requires valide Authorization header)
    let protected_routes = Router::new()
        .route(paths::DASHBOARD, get(app_view)) // Display the dashboard.html template (last heartbeat loaded)
        .route(paths::ROOT, get(|| async {})) // redirect either to dashboard or login (see auth middleware)
        .route("/word", post(post_word))
        .route("/word/{word_id}", delete(delete_word))
        .merge(auth::protected_routes())
        .layer(from_fn_with_state(state.clone(), middleware_origin))
        .layer(from_fn_with_state(state.clone(), middleware_auth));

    // Full router
    Router::new()
        .merge(protected_routes)
        .merge(auth::public_routes())
        .nest_service(paths::STATIC, ServeDir::new("static"))
        .layer(from_fn(middleware_logger))
        .with_state(state)
}


pub async fn app_view(
    State(state): State<AppState>,
    Extension(auth_context): Extension<AuthContext>
) -> Result<Html<String>, (StatusCode, String)> {
    let username = sql_username_from_id(&state.db, &auth_context.user_id).await?;

    let template = AppTemplate { username };
    let html = template.render().map_err(|e| {
      (
          StatusCode::INTERNAL_SERVER_ERROR,
          format!("Template error: {e}"),
      )
    })?;

    Ok(Html(html))

}

#[derive(Template)] // this will generate the code...
#[template(path = "dashboard.html")]
struct AppTemplate {
    username: String,
}

async fn sql_username_from_id(db: &sqlx::SqlitePool, user_id: &i64) -> Result<String, (StatusCode, String)> {
    sqlx::query_scalar("SELECT username FROM users WHERE id = (?)")
        .bind(user_id)
        .fetch_one(db)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Database error : {e}")))
}
