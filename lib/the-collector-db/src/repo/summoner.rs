use sqlx::{Pool, Postgres};

use crate::error::Error;
use crate::model;
use crate::repo::{QUEUE_IDS, QueryResult};

#[derive(Debug, Clone)]
pub struct SummonerRepository {
    pool: Pool<Postgres>,
}

impl SummonerRepository {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }

    /// Get a summoner from the database given the PUUID.
    pub async fn get(&self, puuid: impl AsRef<str>) -> Result<Option<model::Summoner>, Error> {
        sqlx::query_as!(
            model::Summoner,
            "SELECT puuid, game_name, tag, create_time FROM summoner WHERE puuid = $1",
            puuid.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Get all summoners from the database.
    pub async fn get_all(&self) -> Result<Vec<model::Summoner>, Error> {
        sqlx::query_as!(
            model::Summoner,
            "SELECT puuid, game_name, tag, create_time FROM summoner"
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Get a summoner by name and tag line.
    pub async fn get_by_name(
        &self,
        name: impl AsRef<str>,
        tag: impl AsRef<str>,
    ) -> Result<Option<model::Summoner>, Error> {
        sqlx::query_as!(
            model::Summoner,
            "SELECT puuid, game_name, tag, create_time FROM summoner WHERE game_name = $1 AND tag = $2",
            name.as_ref(),
            tag.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Insert a summoner. On conflict, does nothing.
    pub async fn insert(&self, summoner: &model::NewSummoner) -> Result<QueryResult, Error> {
        sqlx::query!(
            "INSERT INTO summoner (puuid, game_name, tag)
            VALUES ($1, $2, $3)
            ON CONFLICT DO NOTHING",
            summoner.puuid,
            summoner.game_name,
            summoner.tag,
        )
        .execute(&self.pool)
        .await
        .map(Into::into)
        .map_err(Error::SqlxError)
    }

    /// Upsert a summoner.
    pub async fn upsert(&self, summoner: &model::NewSummoner) -> Result<QueryResult, Error> {
        sqlx::query!(
            "
            INSERT INTO summoner (puuid, game_name, tag)
            VALUES ($1, $2, $3)
            ON CONFLICT (puuid)
            DO UPDATE SET
                game_name = EXCLUDED.game_name,
                tag = EXCLUDED.tag
            ",
            summoner.puuid,
            summoner.game_name,
            summoner.tag,
        )
        .execute(&self.pool)
        .await
        .map(Into::into)
        .map_err(Error::SqlxError)
    }

    /// Get aggregate stats for a summoner
    pub async fn get_stats(
        &self,
        name: impl AsRef<str>,
        tag: impl AsRef<str>,
    ) -> Result<Option<model::SummonerAggregateStats>, Error> {
        sqlx::query_as!(
            model::SummonerAggregateStats,
            r#"
            SELECT
                game_name AS "game_name!",
                tag AS "tag!",
                COUNT(*) AS "num_matches!",
                SUM(kills)::bigint AS "kills!",
                SUM(deaths)::bigint AS "deaths!",
                SUM(assists)::bigint AS "assists!",
                SUM(duration)::bigint AS "total_duration!",
                SUM(time_dead)::bigint AS "total_time_dead!",
                create_time AS "summoner_create_time!"
            FROM summoner_match
            INNER JOIN summoner ON summoner_match.puuid = summoner.puuid
            INNER JOIN match ON summoner_match.match_id = match.id
            WHERE game_name = $1 AND tag = $2 AND match.queue_id = ANY($3)
            GROUP BY summoner.puuid, game_name, tag
            LIMIT 1
            "#,
            name.as_ref(),
            tag.as_ref(),
            &QUEUE_IDS,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }
}
