use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::core::error::AppError;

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
pub struct Pair {
    pub word: String,
    pub response: String,
}

impl Pair {
    pub async fn from_request(request: &ChallengeRequest, db: &SqlitePool) -> Result<Self, ChallengeError> {
        match request.kind {
            ChallengeKind::PastParticipate => {
                match sql_fetch_verb_pp_pair(db).await {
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
                match sql_fetch_translation_pair(db).await {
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
}

impl ChallengeKind {
    pub fn all() -> [ChallengeKind; 2] {
        [ChallengeKind::PastParticipate, ChallengeKind::Translate]
    }

    pub fn label(&self) -> &'static str {
        match self {
            ChallengeKind::PastParticipate => "Past participle",
            ChallengeKind::Translate => "Translate",
        }
    }
}

#[derive(Debug)]
pub enum ChallengeError {
    Database(String)
}

// Here you want to construct
// word, traduction, past_principle
pub async fn sql_fetch_verb_pp_pair(db: &SqlitePool) -> sqlx::Result<Option<Pair>> {
    let pair = sqlx::query_as!(
        Pair,
        r#"
            SELECT words.word, verbs.past_participle AS response
            FROM verbs
            INNER JOIN words
                ON verbs.word_id=words.id
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?;

    Ok(pair)
}

pub async fn sql_fetch_translation_pair(db: &SqlitePool) -> sqlx::Result<Option<Pair>> {
    let pair = sqlx::query_as!(
        Pair,
        r#"
            SELECT words.word, words.translation AS response
            FROM words
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?;

    Ok(pair)
}
