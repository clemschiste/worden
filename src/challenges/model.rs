use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::{challenges::queries::{article::sql_fetch_noun_article, past_participle::sql_fetch_verb_pp, translation::{sql_fetch_translation, sql_fetch_translation_rev}}, core::error::AppError};

#[derive(Debug)]
pub struct ChallengeRequest {
    pub kind: ChallengeKind,
    pub oneshot: oneshot::Sender<Result<(), AppError>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Challenge {
    pub id: Uuid,
    pub context: String,
    pub word: String,
    pub empty: bool,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AnswerSheet {
    pub word_id: i64,
    pub word: String,
    pub accepted: Vec<String>,
}

impl AnswerSheet {
    pub async fn from_challenge_kind(challenge_kind: &ChallengeKind, db: &SqlitePool) -> Result<Self, ChallengeError> {
        match challenge_kind {
            ChallengeKind::PastParticipate => {
                match sql_fetch_verb_pp(db).await {
                    Ok(opt_pair) => {
                        match opt_pair {
                            Some(pair) => Ok(pair),
                            None => Err(ChallengeError::Database("No value available for this challenge.".to_string()))
                        }
                    },
                    Err(e) => Err(ChallengeError::Database(e.to_string()))
                }
            },
            ChallengeKind::Translate => {
                match sql_fetch_translation(db).await {
                    Ok(opt_pair) => {
                        match opt_pair {
                            Some(pair) => Ok(pair),
                            None => Err(ChallengeError::Database("No value available for this challenge.".to_string()))
                        }
                    },
                    Err(e) => Err(ChallengeError::Database(e.to_string()))
                }
            },
            ChallengeKind::TranslateReverse => {
                match sql_fetch_translation_rev(db).await {
                    Ok(opt_multiple) => {
                        match opt_multiple {
                            Some(multi) => Ok(multi),
                            None => Err(ChallengeError::Database("No value available for this challenge.".to_string()))
                        }
                    },
                    Err(e) => Err(ChallengeError::Database(e.to_string()))
                }
            },
            ChallengeKind::Article => {
                match sql_fetch_noun_article(db).await {
                    Ok(opt_pair) => {
                        match opt_pair {
                            Some(pair) => Ok(pair),
                            None => Err(ChallengeError::Database("No value available for this challenge.".to_string()))
                        }
                    },
                    Err(e) => Err(ChallengeError::Database(e.to_string()))
                }
            },
        }
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Copy, Clone)]
pub enum ChallengeKind {
    PastParticipate,
    Translate,
    TranslateReverse,
    Article,
}

impl ChallengeKind {
    pub fn all() -> [ChallengeKind; 4] {
        [
            ChallengeKind::PastParticipate,
            ChallengeKind::Translate,
            ChallengeKind::TranslateReverse,
            ChallengeKind::Article,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            ChallengeKind::PastParticipate => "Past participle",
            ChallengeKind::Translate => "Translate",
            ChallengeKind::TranslateReverse => "Translate reverse",
            ChallengeKind::Article => "Article",
        }
    }
}

#[derive(Debug)]
pub enum ChallengeError {
    Database(String)
}
