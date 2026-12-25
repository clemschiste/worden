use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct Word {
    pub id: i64,
    pub word: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WordEntry {
    pub id: i64,
    pub word: String,
    pub language_code: String,
    pub params: WordParams,
    pub translations: Vec<WordTranslationEntry>,
    pub attempts: u32,
    pub correct_attempts: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WordTranslationEntry {
    pub id: i64,
    pub word: String,
    pub language_code: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct WordEntryPost {
    pub entry: WordPost,
    pub translation: WordTranslationPost,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(try_from = "RawWordPost")]
pub struct WordPost {
    pub word: String,
    pub language_code: String, // String en vrai
    pub params: WordParams,
}

#[derive(Deserialize, Serialize)]
pub struct RawWordPost {
    word: String,
    language_code: String,
    params: WordParams,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(try_from = "RawWordTranslationPost")]
pub struct WordTranslationPost {
    pub word: String,
    pub language_code: String, // String en vrai
}

#[derive(Deserialize, Serialize)]
pub struct RawWordTranslationPost {
    word: String,
    language_code: String,
}

impl TryFrom<RawWordPost> for WordPost {
    type Error = InputError;
    fn try_from(raw: RawWordPost) -> Result<Self, InputError> {
        Self::new(&raw.word, &raw.language_code, raw.params)
    }
}

impl TryFrom<RawWordTranslationPost> for WordTranslationPost {
    type Error = InputError;
    fn try_from(raw: RawWordTranslationPost) -> Result<Self, InputError> {
        Self::new(&raw.word, &raw.language_code)
    }
}

impl WordTranslationPost {
    pub fn new(word: &str, language_code: &str) -> Result<Self, InputError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(InputError::Empty);
        }
        let language_code = language_code.trim();
        if language_code.is_empty() {
            return Err(InputError::Empty);
        }

        Ok(Self {
            word: word.to_lowercase(),
            language_code: language_code.to_lowercase(),
        })
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn language_code(&self) -> &str {
        &self.language_code
    }
}

impl WordPost {
    pub fn new(
        word: &str,
        language_code: &str,
        word_params: WordParams,
    ) -> Result<Self, InputError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(InputError::Empty);
        }
        let language_code = language_code.trim();
        if language_code.is_empty() {
            return Err(InputError::Empty);
        }

        let params = match word_params {
            WordParams::Noun { params } => WordParams::Noun {
                params: params.validate()?,
            },
            WordParams::Adjective { params } => WordParams::Adjective {
                params: params.validate()?,
            },
            WordParams::Verb { params } => WordParams::Verb {
                params: params.validate()?,
            },
        };

        Ok(Self {
            word: word.to_lowercase(),
            language_code: language_code.to_lowercase(),
            params,
        })
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn language_code(&self) -> &str {
        &self.language_code
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum WordParams {
    Noun { params: Noun },
    Adjective { params: Adjective },
    Verb { params: Verb },
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub enum Gender {
    Het,
    De,
}

impl Gender {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Gender::Het => "het",
            Gender::De => "de",
        }
    }

    pub fn from_db_str(value: &str) -> Option<Self> {
        match value {
            "het" => Some(Gender::Het),
            "de" => Some(Gender::De),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Auxiliary {
    Zijn,
    Hebben,
    Both,
}

impl Auxiliary {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Auxiliary::Zijn => "zijn",
            Auxiliary::Hebben => "hebben",
            Auxiliary::Both => "both",
        }
    }

    pub fn from_db_str(value: &str) -> Option<Self> {
        match value {
            "zijn" => Some(Auxiliary::Zijn),
            "hebben" => Some(Auxiliary::Hebben),
            "both" => Some(Auxiliary::Both),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Auxiliary::Zijn => "zijn",
            Auxiliary::Hebben => "hebben",
            Auxiliary::Both => "both",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Noun {
    pub gender: Gender,
    pub plural: String,
}

impl Validate for Noun {
    fn validate(self) -> Result<Self, InputError> {
        if self.plural.trim().is_empty() {
            Err(InputError::Empty)
        } else {
            Ok(Self {
                gender: self.gender,
                plural: self.plural.trim().to_lowercase(),
            })
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Verb {
    pub past_participle: String,
    pub auxiliary: Auxiliary,
}

impl Validate for Verb {
    fn validate(self) -> Result<Self, InputError> {
        if self.past_participle.trim().is_empty() {
            Err(InputError::Empty)
        } else {
            Ok(Self {
                past_participle: self.past_participle.trim().to_lowercase(),
                auxiliary: self.auxiliary,
            })
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Adjective {
    pub superlative: String,
    pub comparative: String,
}

impl Validate for Adjective {
    fn validate(self) -> Result<Self, InputError> {
        if self.superlative.trim().is_empty() || self.comparative.trim().is_empty() {
            Err(InputError::Empty)
        } else {
            Ok(Self {
                superlative: self.superlative.trim().to_lowercase(),
                comparative: self.comparative.trim().to_lowercase(),
            })
        }
    }
}

pub trait Validate: Sized {
    fn validate(self) -> Result<Self, InputError>;
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum InputError {
    #[error("field must not be empty")]
    Empty,
}
