use sqlx::{FromRow, SqlitePool};

use crate::words::model::{
    Adjective, Auxiliary, Gender, Noun, Verb, WordEntry, WordParams,
};

#[derive(FromRow)]
struct WordListRow {
    id: i64,
    word: String,
    translation: String,
    gender: Option<String>,
    plural: Option<String>,
    past_participle: Option<String>,
    auxiliary: Option<String>,
    comparative: Option<String>,
    superlative: Option<String>,
    attempts: i64,
    correct_attempts: i64,
}

pub async fn sql_list_words(db: &SqlitePool) -> sqlx::Result<Vec<WordEntry>> {
    let rows = sqlx::query_as::<_, WordListRow>(
        r#"
            SELECT
                words.id,
                words.word,
                words.translation,
                nouns.gender,
                nouns.plural,
                verbs.past_participle,
                verbs.auxiliary,
                adjectives.comparative,
                adjectives.superlative,
                COALESCE(word_progress.attempts, 0) AS attempts,
                COALESCE(word_progress.correct_attempts, 0) AS correct_attempts
            FROM words
            LEFT JOIN nouns ON nouns.word_id = words.id
            LEFT JOIN verbs ON verbs.word_id = words.id
            LEFT JOIN adjectives ON adjectives.word_id = words.id
            LEFT JOIN word_progress ON word_progress.word_id = words.id
            ORDER BY words.word COLLATE NOCASE ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    let entries = rows
        .into_iter()
        .filter_map(|row| {
            let params = if let (Some(gender), Some(plural)) = (row.gender, row.plural) {
                WordParams::Noun {
                    params: Noun {
                        gender: Gender::from_db_str(&gender)?,
                        plural,
                    },
                }
            } else if let Some(past_participle) = row.past_participle {
                let auxiliary = row
                    .auxiliary
                    .as_deref()
                    .and_then(Auxiliary::from_db_str)
                    .unwrap_or(Auxiliary::Hebben);
                WordParams::Verb {
                    params: Verb {
                        past_participle,
                        auxiliary,
                    },
                }
            } else if let (Some(superlative), Some(comparative)) =
                (row.superlative, row.comparative)
            {
                WordParams::Adjective {
                    params: Adjective {
                        superlative,
                        comparative,
                    },
                }
            } else {
                return None;
            };

            Some(WordEntry {
                id: row.id,
                word: row.word,
                translation: row.translation,
                params,
                attempts: row.attempts.max(0) as u32,
                correct_attempts: row.correct_attempts.max(0) as u32,
            })
        })
        .collect();

    Ok(entries)
}
