use sqlx::{Pool, Postgres};

use crate::error::Error;
use crate::model;
use crate::repo::QueryResult;

#[derive(Debug, Clone)]
pub struct GuildFollowingRepository {
    pool: Pool<Postgres>,
}

impl GuildFollowingRepository {
    pub fn new(pool: Pool<Postgres>) -> Self {
        Self { pool }
    }

    /// Get guild followings that match the provided guild ID.
    pub async fn get_by_guild_id(
        &self,
        guild_id: impl Into<i64>,
    ) -> Result<Vec<model::GuildFollowing>, Error> {
        sqlx::query_as!(
            model::GuildFollowing,
            "SELECT * FROM guild_following WHERE guild_id = $1",
            guild_id.into(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Error::SqlxError)
    }

    // TODO: Handle conflicts?
    /// Insert new guild following.
    pub async fn insert(
        &self,
        guild_following: &model::GuildFollowing,
    ) -> Result<QueryResult, Error> {
        sqlx::query!(
            "INSERT INTO guild_following (guild_id, puuid) VALUES ($1, $2)",
            guild_following.guild_id,
            guild_following.puuid,
        )
        .execute(&self.pool)
        .await
        .map(Into::into)
        .map_err(Error::SqlxError)
    }

    /// Delete a guild following by guild ID and PUUID.
    pub async fn delete(
        &self,
        guild_id: impl Into<i64>,
        puuid: impl AsRef<str>,
    ) -> Result<QueryResult, Error> {
        sqlx::query!(
            "DELETE FROM guild_following WHERE guild_id = $1 AND puuid = $2",
            guild_id.into(),
            puuid.as_ref(),
        )
        .execute(&self.pool)
        .await
        .map(Into::into)
        .map_err(Error::SqlxError)
    }
}
