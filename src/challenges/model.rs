use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::core::error::AppError;
use crate::words::model::Word;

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
    pub word: String,
    pub accepted: Vec<String>,
}

impl AnswerSheet {
    pub async fn from_challenge_kind(challenge_kind: &ChallengeKind, db: &SqlitePool) -> Result<Self, ChallengeError> {
        match challenge_kind {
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
            ChallengeKind::TranslateReverse => {
                match sql_fetch_translation_pair_reverse(db).await {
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
                match sql_fetch_noun_article_pair(db).await {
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

// Here you want to construct
// word, traduction, past_principle
pub async fn sql_fetch_verb_pp_pair(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    if let Some(word) = sqlx::query_as!(
        Word,
        r#"
            SELECT words.id, words.word, words.translation
            FROM words
            INNER JOIN verbs
                ON verbs.word_id=words.id
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?

    &&

    let Some(past_participle) = sqlx::query_scalar(
        r#"
            SELECT past_participle
            FROM verbs
            WHERE word_id = (?);
        "#
    )
    .bind(word.id)
    .fetch_optional(db)
    .await?
    {
        let sheet = AnswerSheet {
            word: word.word,
            accepted: vec![past_participle]
        };
        Ok(Some(sheet))
    } else {
        Ok(None)
    }
}

pub async fn sql_fetch_translation_pair(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let opt_word: Option<String> = sqlx::query_scalar(
        r#"
            SELECT word
            FROM words
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?;

    if let Some(word) = opt_word

    &&

    let Some(answer) = sqlx::query_scalar(
        r#"
             SELECT translation
             FROM words
             WHERE words.word = (?);   
        "#
    )
    .bind(word.clone())
    .fetch_optional(db)
    .await?

    {
        let sheet = AnswerSheet {
            word,
            accepted: vec![answer]
        };

        Ok(Some(sheet))
    } else {
        Ok(None)
    }
}

pub async fn sql_fetch_noun_article_pair(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    if let Some(word) = sqlx::query_as!(
        Word,
        r#"
            SELECT words.id, words.word, words.translation
            FROM words
            INNER JOIN nouns
                ON nouns.word_id=words.id
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?

    &&

    let Some(answer) = sqlx::query_scalar(
        r#"
            SELECT gender
            FROM nouns
            WHERE nouns.word_id = (?)
        "#
    )
    .bind(word.id)
    .fetch_optional(db)
    .await?

    {
        let sheet = AnswerSheet {
            word: word.word,
            accepted: vec![answer]
        };
        Ok(Some(sheet))
    } else {
        Ok(None)
    }
}

// here there can be multiple answers
pub async fn sql_fetch_translation_pair_reverse(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let opt_translation: Option<String> = sqlx::query_scalar(
        r#"
            SELECT translation
            FROM words
            ORDER BY RANDOM()
            LIMIT 1
        "#
    )
    .fetch_optional(db)
    .await?;


    if let Some(translation) = opt_translation {
        let answers = sqlx::query_scalar(
            r#"
                 SELECT word
                 FROM words
                 WHERE words.translation = (?);   
            "#
        )
        .bind(translation.clone())
        .fetch_all(db)
        .await?;

        Ok(
            Some(AnswerSheet {
                word: translation,
                accepted: answers,
            })
        )
    } else {
        Ok(None)
    }
}
