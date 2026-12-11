use sqlx::{Pool, Postgres};

use crate::error::Error;
use crate::model;
use crate::repo::QueryResult;

#[derive(Debug, Clone)]
pub struct GuildRepository {
    pool: Pool<Postgres>,
}

impl GuildRepository {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }

    /// Get all guilds from the database.
    pub async fn get_all(&self) -> Result<Vec<model::Guild>, Error> {
        sqlx::query_as!(model::Guild, "SELECT * FROM guild")
            .fetch_all(&self.pool)
            .await
            .map_err(Error::SqlxError)
    }

    /// Get all guilds following the given PUUID.
    pub async fn get_followers_of_puuid(
        &self,
        puuid: impl AsRef<str>,
    ) -> Result<Vec<model::Guild>, Error> {
        sqlx::query_as!(
            model::Guild,
            "SELECT guild.* FROM guild_following
            INNER JOIN guild ON guild.id = guild_following.guild_id
            WHERE guild_following.puuid = $1",
            puuid.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    /// Insert a guild. On conflict, does nothing.
    pub async fn insert(&self, guild: &model::Guild) -> Result<QueryResult, Error> {
        sqlx::query!(
            "INSERT INTO guild (id) VALUES ($1) ON CONFLICT (id) DO NOTHING",
            guild.id,
        )
        .execute(&self.pool)
        .await
        .map(Into::into)
        .map_err(Error::SqlxError)
    }

    /// Update the notification channel ID for a given guild. Pass [`None`] to unset.
    pub async fn update_channel(
        &self,
        guild_id: impl Into<i64>,
        channel_id: Option<impl Into<i64>>,
    ) -> Result<QueryResult, Error> {
        sqlx::query!(
            "UPDATE guild SET channel_id = $1 WHERE id = $2",
            channel_id.map(Into::into),
            guild_id.into(),
        )
        .execute(&self.pool)
        .await
        .map(Into::into)
        .map_err(Error::SqlxError)
    }

    /// Delete guild data
    pub async fn delete(&self, guild_id: impl Into<i64>) -> Result<QueryResult, Error> {
        sqlx::query!("DELETE FROM guild WHERE id = $1", guild_id.into())
            .execute(&self.pool)
            .await
            .map(Into::into)
            .map_err(Error::SqlxError)
    }
}
