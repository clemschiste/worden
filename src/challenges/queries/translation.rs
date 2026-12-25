use sqlx::SqlitePool;

use crate::challenges::model::AnswerSheet;

pub async fn sql_fetch_translation(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let row: Option<(i64, String)> = sqlx::query_as(
        r#"
            SELECT words.id, words.word
            FROM words
            INNER JOIN languages
                ON languages.id = words.language_id
                AND languages.role = 'studied'
            INNER JOIN translations
                ON translations.word_id = words.id
            ORDER BY RANDOM()
            LIMIT 1
        "#,
    )
    .fetch_optional(db)
    .await?;

    let Some((word_id, word)) = row else {
        return Ok(None);
    };

    let answers = sqlx::query_scalar(
        r#"
            SELECT translation_word.word
            FROM translations
            INNER JOIN words AS translation_word
                ON translation_word.id = translations.translation_word_id
            WHERE translations.word_id = ?
        "#,
    )
    .bind(word_id)
    .fetch_all(db)
    .await?;

    if answers.is_empty() {
        return Ok(None);
    }

    Ok(Some(AnswerSheet {
        word_id,
        word,
        accepted: answers,
    }))
}

// here there can be multiple answers
pub async fn sql_fetch_translation_rev(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let row: Option<(i64, i64, String)> = sqlx::query_as(
        r#"
            SELECT translation_word.id, words.id, translation_word.word
            FROM translations
            INNER JOIN words AS translation_word
                ON translation_word.id = translations.translation_word_id
            INNER JOIN words
                ON words.id = translations.word_id
            INNER JOIN languages
                ON languages.id = words.language_id
                AND languages.role = 'studied'
            ORDER BY RANDOM()
            LIMIT 1
        "#,
    )
    .fetch_optional(db)
    .await?;

    let Some((translation_id, word_id, translation)) = row else {
        return Ok(None);
    };

    let answers = sqlx::query_scalar(
        r#"
            SELECT studied_word.word
            FROM translations
            INNER JOIN words AS studied_word
                ON studied_word.id = translations.word_id
            WHERE translations.translation_word_id = ?
        "#,
    )
    .bind(translation_id)
    .fetch_all(db)
    .await?;

    if answers.is_empty() {
        return Ok(None);
    }

    Ok(Some(AnswerSheet {
        word_id,
        word: translation,
        accepted: answers,
    }))
}
