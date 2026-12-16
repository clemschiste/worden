use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug)]
pub struct ChallengeRequest {
    pub kind: ChallengeKind,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Challenge {
    pub id: Uuid,
    pub context: String,
    pub word: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Pair {
    pub word: String,
    pub response: String,
}

impl Pair {
    pub async fn from_request(request: ChallengeRequest, db: &SqlitePool) -> Result<Self, ChallengeError> {
        match request.kind {
            ChallengeKind::PastParticipate => {
                let mut list = sql_fetch_verb_pp_challenges(db).await.map_err(|_| ChallengeError::Database)?;
                let pair = list.pop().unwrap(); // A adapter après
                Ok(pair)
            },
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub enum ChallengeKind {
    PastParticipate,
    // Conjugate,
}

pub enum ChallengeError {
    Database
}

// Here you want to construct
// word, traduction, past_principle
pub async fn sql_fetch_verb_pp_challenges(db: &SqlitePool) -> sqlx::Result<Vec<Pair>> {
    let challenge_list = sqlx::query_as!(
        Pair,
        r#"
            SELECT words.word, verbs.past_participle AS response
            FROM verbs
            INNER JOIN words
                ON verbs.word_id=words.id
            LIMIT 20;
        "#
    )
    .fetch_all(db)
    .await?;

    Ok(challenge_list)
}
