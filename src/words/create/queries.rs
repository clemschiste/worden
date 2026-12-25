use sqlx::SqliteConnection;

use crate::words::model::WordParams;

pub(crate) async fn sql_find_word_id(
    conn: &mut SqliteConnection,
    word: &str,
    language_id: i64,
) -> sqlx::Result<Option<i64>> {
    let word_id = sqlx::query_scalar(
        r#"
            SELECT id
            FROM words
            WHERE language_id = ? AND word = ?
        "#,
    )
    .bind(language_id)
    .bind(word)
    .fetch_optional(&mut *conn)
    .await?;

    Ok(word_id)
}

pub(crate) async fn sql_translation_link_exists(
    conn: &mut SqliteConnection,
    word_id: i64,
    translation_id: i64,
) -> sqlx::Result<bool> {
    let exists: i64 = sqlx::query_scalar(
        r#"
            SELECT EXISTS(
                SELECT 1
                FROM translations
                WHERE word_id = ? AND translation_word_id = ?
            )
        "#,
    )
    .bind(word_id)
    .bind(translation_id)
    .fetch_one(&mut *conn)
    .await?;

    Ok(exists != 0)
}

pub(crate) async fn sql_insert_word_row(
    conn: &mut SqliteConnection,
    word: &str,
    language_id: i64,
) -> sqlx::Result<i64> {
    let word_id = sqlx::query_scalar(
        r#"
            INSERT INTO words (language_id, word)
            VALUES (?, ?)
            RETURNING id
        "#,
    )
    .bind(language_id)
    .bind(word)
    .fetch_one(&mut *conn)
    .await?;

    Ok(word_id)
}

pub(crate) async fn sql_insert_progress_row(
    conn: &mut SqliteConnection,
    word_id: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        r#"
            INSERT INTO word_progress (word_id)
            VALUES (?)
        "#,
    )
    .bind(word_id)
    .execute(&mut *conn)
    .await?;

    Ok(())
}

pub(crate) async fn sql_insert_word_params(
    conn: &mut SqliteConnection,
    word_id: i64,
    word_params: &WordParams,
) -> sqlx::Result<()> {
    match word_params {
        WordParams::Noun { params } => {
            sqlx::query(
                r#"
                    INSERT INTO nouns (word_id, gender, plural)
                    VALUES (?, ?, ?)
                "#,
            )
            .bind(word_id)
            .bind(params.gender.as_db_str())
            .bind(&params.plural)
            .execute(&mut *conn)
            .await?;
        }
        WordParams::Adjective { params } => {
            sqlx::query(
                r#"
                    INSERT INTO adjectives (word_id, comparative, superlative)
                    VALUES (?, ?, ?)
                "#,
            )
            .bind(word_id)
            .bind(&params.comparative)
            .bind(&params.superlative)
            .execute(&mut *conn)
            .await?;
        }
        WordParams::Verb { params } => {
            sqlx::query(
                r#"
                    INSERT INTO verbs (word_id, past_participle, auxiliary)
                    VALUES (?, ?, ?)
                "#,
            )
            .bind(word_id)
            .bind(&params.past_participle)
            .bind(params.auxiliary.as_db_str())
            .execute(&mut *conn)
            .await?;
        }
    }

    Ok(())
}

pub(crate) async fn sql_insert_translation_link(
    conn: &mut SqliteConnection,
    word_id: i64,
    translation_id: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        r#"
            INSERT INTO translations (word_id, translation_word_id)
            VALUES (?, ?)
        "#,
    )
    .bind(word_id)
    .bind(translation_id)
    .execute(&mut *conn)
    .await?;

    Ok(())
}
