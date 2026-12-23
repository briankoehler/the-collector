use anyhow::Context;
use riven::models::account_v1::Account;
use std::sync::Arc;
use the_collector_db::model;
use the_collector_db::repo::summoner::SummonerRepository;
use tracing::debug;

use crate::actor::Actor;

/// Writes each received [`Account`] to DB as a summoner.
#[derive(Debug)]
pub struct SummonerDbWriter {
    summoner_repo: SummonerRepository,
}

impl SummonerDbWriter {
    pub fn new(summoner_repo: SummonerRepository) -> Self {
        Self { summoner_repo }
    }
}

impl Actor for SummonerDbWriter {
    type Input = Arc<Account>;
    type Output = ();

    #[tracing::instrument(skip(self))]
    async fn handle(&mut self, account: Arc<Account>) -> anyhow::Result<()> {
        debug!("Received Account data: {account:?}");

        // Account is shared through an Arc, so clone the fields to keep
        let puuid = account.puuid.clone();
        let game_name = account
            .game_name
            .clone()
            .with_context(|| format!("Failed to get game name for {puuid}"))?;
        let tag = account
            .tag_line
            .clone()
            .with_context(|| format!("Failed to get tag line for {puuid}"))?;

        self.summoner_repo
            .insert(&model::Summoner {
                puuid,
                game_name,
                tag,
                create_time: chrono::Utc::now(),
            })
            .await
            .context("Failed to insert summoner to database")?;

        Ok(())
    }
}
