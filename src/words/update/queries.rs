use sqlx::SqlitePool;

use crate::words::model::WordParams;

pub async fn sql_update_word(
    db: &SqlitePool,
    word_id: i64,
    word: String,
    translation: String,
    word_params: WordParams,
) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;

    let result = sqlx::query(
        r#"
            UPDATE words
            SET word = ?, translation = ?
            WHERE id = ?
        "#,
    )
    .bind(&word)
    .bind(&translation)
    .bind(word_id)
    .execute(&mut *tx)
    .await?;

    if result.rows_affected() == 0 {
        return Err(sqlx::Error::RowNotFound);
    }

    let result = match word_params {
        WordParams::Noun { params } => {
            sqlx::query(
                r#"
                    UPDATE nouns
                    SET gender = ?, plural = ?
                    WHERE word_id = ?
                "#,
            )
            .bind(params.gender.as_db_str())
            .bind(params.plural)
            .bind(word_id)
            .execute(&mut *tx)
            .await?
        }
        WordParams::Verb { params } => {
            sqlx::query(
                r#"
                    UPDATE verbs
                    SET past_participle = ?, auxiliary = ?
                    WHERE word_id = ?
                "#,
            )
            .bind(params.past_participle)
            .bind(params.auxiliary.as_db_str())
            .bind(word_id)
            .execute(&mut *tx)
            .await?
        }
        WordParams::Adjective { params } => {
            sqlx::query(
                r#"
                    UPDATE adjectives
                    SET comparative = ?, superlative = ?
                    WHERE word_id = ?
                "#,
            )
            .bind(params.comparative)
            .bind(params.superlative)
            .bind(word_id)
            .execute(&mut *tx)
            .await?
        }
    };

    if result.rows_affected() == 0 {
        return Err(sqlx::Error::RowNotFound);
    }

    tx.commit().await?;

    Ok(())
}
