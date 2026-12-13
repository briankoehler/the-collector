use sqlx::postgres::PgQueryResult;

pub mod guild;
pub mod guild_following;
pub mod r#match;
pub mod summoner;
pub mod summoner_match;

/// Draft, Ranked Solo, Ranked Flex
pub(crate) const QUEUE_IDS: [i64; 3] = [400, 420, 440];

#[derive(Debug)]
pub struct QueryResult {
    pub rows_affected: u64,
}

impl From<PgQueryResult> for QueryResult {
    fn from(value: PgQueryResult) -> Self {
        Self {
            rows_affected: value.rows_affected(),
        }
    }
}

impl QueryResult {
    pub fn affected(&self) -> bool {
        self.rows_affected != 0
    }
}
