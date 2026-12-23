use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Word {
    id: i64,
    word: String,
    translation: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WordEntry {
    pub id: i64,
    pub word: String,
    pub translation: String,
    pub params: WordParams,
    pub attempts: u32,
    pub correct_attempts: u32,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(try_from = "RawWordPost")]
pub struct WordPost {
    pub word: String,
    pub translation: String,
    pub params: WordParams,
}

#[derive(Deserialize, Serialize)]
pub struct RawWordPost {
    word: String,
    translation: String,
    params: WordParams,
}

impl TryFrom<RawWordPost> for WordPost {
    type Error = InputError;
    fn try_from(raw: RawWordPost) -> Result<Self, InputError> {
        Self::new(&raw.word, &raw.translation, raw.params)
    }
}

impl WordPost {
    pub fn new(word: &str, translation: &str, word_params: WordParams) -> Result<Self, InputError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(InputError::Empty);
        }
        let translation = translation.trim();
        if translation.is_empty() {
            return Err(InputError::Empty);
        }

        let params = word_params.clone();
        match word_params {
            WordParams::Noun { params } => params.validate()?,
            WordParams::Adjective { params } => params.validate()?,
            WordParams::Verb { params } => params.validate()?,
        };

        Ok(Self {
            word: word.into(),
            translation: translation.into(),
            params,
        })
    }

    pub fn word(&self) -> &str {
        &self.word
    }

    pub fn translation(&self) -> &str {
        &self.translation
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
    fn validate(&self) -> Result<(), InputError> {
        if self.plural.trim().is_empty() {
            Err(InputError::Empty)
        } else {
            Ok(())
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Verb {
    pub past_participle: String,
    pub auxiliary: Auxiliary,
}

impl Validate for Verb {
    fn validate(&self) -> Result<(), InputError> {
        if self.past_participle.trim().is_empty() {
            Err(InputError::Empty)
        } else {
            Ok(())
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Adjective {
    pub superlative: String,
    pub comparative: String,
}

impl Validate for Adjective {
    fn validate(&self) -> Result<(), InputError> {
        if self.superlative.trim().is_empty() || self.comparative.trim().is_empty() {
            Err(InputError::Empty)
        } else {
            Ok(())
        }
    }
}

pub trait Validate {
    fn validate(&self) -> Result<(), InputError>;
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum InputError {
    #[error("field must not be empty")]
    Empty,
}
