use sqlx::{FromRow, SqlitePool};

use crate::words::model::{
    Adjective, Auxiliary, Gender, Noun, Verb, WordEntry, WordParams, WordTranslationEntry,
};

#[derive(FromRow)]
struct WordListRow {
    id: i64,
    word: String,
    language_code: String,
    gender: Option<String>,
    plural: Option<String>,
    past_participle: Option<String>,
    auxiliary: Option<String>,
    comparative: Option<String>,
    superlative: Option<String>,
    translation_id: Option<i64>,
    translation_word: Option<String>,
    translation_language_code: Option<String>,
    attempts: i64,
    correct_attempts: i64,
}

pub async fn sql_list_words(db: &SqlitePool) -> sqlx::Result<Vec<WordEntry>> {
    let rows = sqlx::query_as::<_, WordListRow>(
        r#"
            SELECT
                words.id,
                words.word,
                word_language.code AS language_code,
                nouns.gender,
                nouns.plural,
                verbs.past_participle,
                verbs.auxiliary,
                adjectives.comparative,
                adjectives.superlative,
                translation_word.id AS translation_id,
                translation_word.word AS translation_word,
                translation_language.code AS translation_language_code,
                COALESCE(word_progress.attempts, 0) AS attempts,
                COALESCE(word_progress.correct_attempts, 0) AS correct_attempts
            FROM words
            INNER JOIN languages AS word_language
                ON word_language.id = words.language_id
                AND word_language.role = 'studied'
            LEFT JOIN nouns ON nouns.word_id = words.id
            LEFT JOIN verbs ON verbs.word_id = words.id
            LEFT JOIN adjectives ON adjectives.word_id = words.id
            LEFT JOIN word_progress ON word_progress.word_id = words.id
            LEFT JOIN translations ON translations.word_id = words.id
            LEFT JOIN words AS translation_word
                ON translation_word.id = translations.translation_word_id
            LEFT JOIN languages AS translation_language
                ON translation_language.id = translation_word.language_id
            ORDER BY words.word COLLATE NOCASE ASC, words.id ASC, translation_language.code ASC
        "#,
    )
    .fetch_all(db)
    .await?;

    let mut entries: Vec<WordEntry> = Vec::new();

    for row in rows {
        let params = if let (Some(gender), Some(plural)) = (&row.gender, &row.plural) {
            let Some(gender) = Gender::from_db_str(gender) else {
                continue;
            };
            WordParams::Noun {
                params: Noun {
                    gender,
                    plural: plural.clone(),
                },
            }
        } else if let Some(past_participle) = &row.past_participle {
            let auxiliary = row
                .auxiliary
                .as_deref()
                .and_then(Auxiliary::from_db_str)
                .unwrap_or(Auxiliary::Hebben);
            WordParams::Verb {
                params: Verb {
                    past_participle: past_participle.clone(),
                    auxiliary,
                },
            }
        } else if let (Some(superlative), Some(comparative)) =
            (&row.superlative, &row.comparative)
        {
            WordParams::Adjective {
                params: Adjective {
                    superlative: superlative.clone(),
                    comparative: comparative.clone(),
                },
            }
        } else {
            continue;
        };

        let translation = match (
            row.translation_id,
            row.translation_word,
            row.translation_language_code,
        ) {
            (Some(id), Some(word), Some(language_code)) => Some(WordTranslationEntry {
                id,
                word,
                language_code,
            }),
            _ => None,
        };

        if let Some(last) = entries.last_mut().filter(|entry| entry.id == row.id) {
            if let Some(translation) = translation {
                last.translations.push(translation);
            }
            continue;
        }

        entries.push(WordEntry {
            id: row.id,
            word: row.word,
            language_code: row.language_code,
            params,
            translations: translation.into_iter().collect(),
            attempts: row.attempts.max(0) as u32,
            correct_attempts: row.correct_attempts.max(0) as u32,
        });
    }

    Ok(entries)
}
