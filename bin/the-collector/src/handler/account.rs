use riven::models::account_v1::Account;
use the_collector_db::model;
use the_collector_db::repo::summoner::SummonerRepository;
use tokio::sync::mpsc::UnboundedReceiver;
use tracing::{debug, error};

#[derive(Debug)]
pub struct AccountHandler {
    summoner_repo: SummonerRepository,
    rx_channel: UnboundedReceiver<Account>,
}

impl AccountHandler {
    pub fn new(summoner_repo: SummonerRepository, rx_channel: UnboundedReceiver<Account>) -> Self {
        Self {
            summoner_repo,
            rx_channel,
        }
    }

    /// Iterate on trying to receive data from [`Self::rx_channel`], and handle
    /// by inserting the data into the DB.
    #[tracing::instrument]
    pub async fn start(mut self) {
        loop {
            let account = self
                .rx_channel
                .recv()
                .await
                .expect("Receiving channel closed unexpectedly");
            debug!("Received Account data: {account:?}");

            let puuid = account.puuid;
            let Some(game_name) = account.game_name else {
                error!("Failed to get game name for {puuid}");
                continue;
            };
            let Some(tag) = account.tag_line else {
                error!("Failed to get tag line for {puuid}");
                continue;
            };

            if let Err(e) = self
                .summoner_repo
                .insert(&model::Summoner {
                    puuid,
                    game_name,
                    tag,
                    create_time: chrono::Utc::now(),
                })
                .await
            {
                error!("Failed to insert summoner to database: {e:?}");
            }
        }
    }
}
