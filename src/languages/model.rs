use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Language {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub role: LanguageRole,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageRole {
    Studied,
    Translation,
}

impl LanguageRole {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            LanguageRole::Studied => "studied",
            LanguageRole::Translation => "translation",
        }
    }

    pub fn from_db_str(value: &str) -> Option<Self> {
        match value {
            "studied" => Some(LanguageRole::Studied),
            "translation" => Some(LanguageRole::Translation),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            LanguageRole::Studied => "Studied",
            LanguageRole::Translation => "Translation",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(try_from = "RawLanguagePost")]
pub struct LanguagePost {
    pub code: String,
    pub name: String,
    pub role: LanguageRole,
}

#[derive(Deserialize, Serialize)]
pub struct RawLanguagePost {
    code: String,
    name: String,
    role: LanguageRole,
}

impl TryFrom<RawLanguagePost> for LanguagePost {
    type Error = LanguageInputError;

    fn try_from(raw: RawLanguagePost) -> Result<Self, LanguageInputError> {
        Self::new(&raw.code, &raw.name, raw.role)
    }
}

impl LanguagePost {
    pub fn new(code: &str, name: &str, role: LanguageRole) -> Result<Self, LanguageInputError> {
        let code = code.trim();
        if code.is_empty() {
            return Err(LanguageInputError::Empty);
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(LanguageInputError::Empty);
        }

        Ok(Self {
            code: code.to_lowercase(),
            name: name.to_string(),
            role,
        })
    }
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum LanguageInputError {
    #[error("field must not be empty")]
    Empty,
}
