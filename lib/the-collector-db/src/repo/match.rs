use sqlx::{Pool, Postgres};

use crate::error::Error;
use crate::model;
use crate::repo::QueryResult;

#[derive(Debug, Clone)]
pub struct MatchRepository {
    pool: Pool<Postgres>,
}

impl MatchRepository {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }

    /// Get a specific match. Returns [`None`] if not found.
    pub async fn get(&self, match_id: impl AsRef<str>) -> Result<Option<model::Match>, Error> {
        sqlx::query_as!(
            model::Match,
            "SELECT id, start_time, duration, queue_id, game_version, game_mode, winning_team_id, surrender
            FROM match WHERE id = $1",
            match_id.as_ref()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Get several matches.
    pub async fn get_by_ids(
        &self,
        match_ids: impl AsRef<[String]>,
    ) -> Result<Vec<model::Match>, Error> {
        sqlx::query_as!(
            model::Match,
            "SELECT id, start_time, duration, queue_id, game_version, game_mode, winning_team_id, surrender
            FROM match WHERE id = ANY($1)",
            match_ids.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Get the latest match information for a PUUID.
    pub async fn get_latest_for_puuid(
        &self,
        puuid: impl AsRef<str>,
    ) -> Result<Option<model::Match>, Error> {
        sqlx::query_as!(
            model::Match,
            "SELECT match.id, match.start_time, match.duration, match.queue_id, match.game_version,
                    match.game_mode, match.winning_team_id, match.surrender
            FROM match INNER JOIN summoner_match ON match.id = summoner_match.match_id
            WHERE summoner_match.puuid = $1 ORDER BY start_time DESC LIMIT 1",
            puuid.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Insert match data
    pub async fn insert(&self, data: &model::Match) -> Result<QueryResult, Error> {
        sqlx::query!("INSERT INTO match (id, start_time, duration, queue_id, game_version, game_mode, winning_team_id, surrender)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            data.id,
            data.start_time,
            data.duration,
            data.queue_id,
            data.game_version,
            data.game_mode,
            data.winning_team_id,
            data.surrender,
        )
            .execute(&self.pool)
            .await
            .map(Into::into)
            .map_err(Error::SqlxError)
    }
}
