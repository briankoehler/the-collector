use sqlx::{Pool, Postgres};

use crate::error::Error;
use crate::model;
use crate::repo::QueryResult;

/// Draft, Ranked Solo, Ranked Flex
const QUEUE_IDS: [u16; 3] = [400, 420, 440];

#[derive(Debug, Clone)]
pub struct SummonerMatchRepository {
    pool: Pool<Postgres>,
}

impl SummonerMatchRepository {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }

    /// Get [`SummonerMatch`] from a PUUID and match ID. Returns [`None`] if no matching pair found.
    pub async fn get(
        &self,
        puuid: impl AsRef<str>,
        match_id: impl AsRef<str>,
    ) -> Result<Option<model::SummonerMatch>, Error> {
        sqlx::query_as!(
            model::SummonerMatch,
            "SELECT * FROM summoner_match WHERE puuid = $1 AND match_id = $2",
            puuid.as_ref(),
            match_id.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Get the leaderboard of [`SummonerMatch`].
    pub async fn get_leaderboard(
        &self,
        guild_id: impl Into<i64>,
        size: impl Into<i64>,
    ) -> Result<Vec<model::SummonerMatch>, Error> {
        // TODO: Only get ints?
        // TODO: Handle if not enough matches for SIZE yet

        let queue_ids: Vec<i64> = QUEUE_IDS
            .iter()
            .map(|&q| i64::from(Into::<i32>::into(q)))
            .collect();

        sqlx::query_as!(
            model::SummonerMatch,
            r#"
            SELECT summoner_match.*
            FROM summoner_match
            INNER JOIN guild_following ON guild_following.puuid = summoner_match.puuid
            INNER JOIN match ON summoner_match.match_id = match.id
            WHERE guild_following.guild_id = $1
              AND match.queue_id = ANY($2)
            ORDER BY deaths DESC
            LIMIT $3
            "#,
            guild_id.into(),
            &queue_ids,
            size.into(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Insert a summoner match.
    pub async fn insert(&self, data: &model::SummonerMatch) -> Result<QueryResult, Error> {
        sqlx::query!("INSERT INTO summoner_match (puuid, match_id, kills, deaths, assists, champion_id, position, longest_time_living, time_dead, team_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            data.puuid,
            data.match_id,
            data.kills,
            data.deaths,
            data.assists,
            data.champion_id,
            data.position,
            data.longest_time_living,
            data.time_dead,
            data.team_id,
            )
            .execute(&self.pool)
            .await
            .map(Into::into)
            .map_err(Error::SqlxError)
    }
}
