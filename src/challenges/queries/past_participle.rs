use sqlx::SqlitePool;

use crate::challenges::model::AnswerSheet;
use crate::words::model::Word;

pub async fn sql_fetch_verb_pp(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let word = sqlx::query_as::<_, Word>(
        r#"
            SELECT words.id, words.word
            FROM words
            INNER JOIN languages
                ON languages.id = words.language_id
                AND languages.role = 'studied'
            INNER JOIN verbs
                ON verbs.word_id = words.id
            ORDER BY RANDOM()
            LIMIT 1
        "#,
    )
    .fetch_optional(db)
    .await?;

    let Some(word) = word else {
        return Ok(None);
    };

    let past_participle = sqlx::query_scalar(
        r#"
            SELECT past_participle
            FROM verbs
            WHERE word_id = ?
        "#,
    )
    .bind(word.id)
    .fetch_optional(db)
    .await?;

    let Some(past_participle) = past_participle else {
        return Ok(None);
    };

    Ok(Some(AnswerSheet {
        word_id: word.id,
        word: word.word,
        accepted: vec![past_participle],
    }))
}
