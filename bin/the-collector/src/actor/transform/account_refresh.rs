use crate::actor::Actor;
use riven::models::account_v1::Account;
use riven::models::match_v5::Match;
use std::sync::Arc;
use the_collector_db::repo::summoner::SummonerRepository;
use tracing::info;

pub struct AccountRefresher {
    repo: SummonerRepository,
}

impl AccountRefresher {
    pub fn new(repo: SummonerRepository) -> Self {
        Self { repo }
    }
}

impl Actor for AccountRefresher {
    type Input = Arc<Match>;
    type Output = Arc<[Account]>;

    #[tracing::instrument(skip(self))]
    async fn handle(&mut self, input: Self::Input) -> anyhow::Result<Self::Output> {
        let mut result = Vec::new();

        for participant in &input.info.participants {
            let Some(game_name) = &participant.riot_id_game_name else {
                continue;
            };
            let Some(tag_line) = &participant.riot_id_tagline else {
                continue;
            };

            if let Some(existing) = self.repo.get(&participant.puuid).await?
                && (existing.game_name != *game_name || existing.tag != *tag_line)
            {
                let account = Account {
                    puuid: participant.puuid.clone(),
                    game_name: Some(game_name.clone()),
                    tag_line: Some(tag_line.clone()),
                };
                info!("Pushing update: {account:?}");
                result.push(account);
            }
        }

        Ok(result.into())
    }
}
