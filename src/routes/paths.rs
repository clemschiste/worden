//! Single source of truth for route paths: registration, redirects, templates and tests use these.
//! `{name}` segments are path parameters; fill them with the builder functions below.
use std::fmt::Display;

pub const ROOT: &str = "/";
pub const DASHBOARD: &str = "/dashboard";
pub const STATIC: &str = "/static";

pub const LOGIN: &str = "/login";
pub const REGISTER: &str = "/register";
pub const LOGOUT: &str = "/logout";
pub const LOGOUT_ALL: &str = "/logout/all";
pub const API_LOGOUT: &str = "/api/logout";
pub const API_LOGOUT_ALL: &str = "/api/logout/all";
pub const API_LOGIN: &str = "/api/login";
pub const API_REGISTER: &str = "/api/register";

pub const WORD: &str = "/word";
pub const WORD_ID: &str = "/word/{word_id}";

fn fill(pattern: &str, name: &str, value: impl Display) -> String {
    pattern.replace(&format!("{{{name}}}"), &value.to_string())
}

pub fn word(id: impl Display) -> String {
    fill(WORD, "escapade_id", id)
}

pub fn word_id(id: impl Display) -> String {
    fill(WORD_ID, "escapade_id", id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_fills_parameter() {
        assert_eq!(word_id(42), "/word/42");
    }
}
