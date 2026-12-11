use anyhow::Context;
use chrono::DateTime;
use riven::models::match_v5::Match;
use the_collector_db::model;
use the_collector_db::repo::r#match::MatchRepository;
use the_collector_db::repo::summoner::SummonerRepository;
use the_collector_db::repo::summoner_match::SummonerMatchRepository;
use the_collector_ipc::r#pub::IpcPublisher;
use the_collector_ipc::SummonerMatchQuery;
use tokio::sync::mpsc::UnboundedReceiver;
use tracing::{debug, error, info};

#[derive(Debug)]
pub struct MatchDataHandler {
    match_repo: MatchRepository,
    summoner_repo: SummonerRepository,
    summoner_match_repo: SummonerMatchRepository,
    rx_channel: UnboundedReceiver<Match>,
    publisher: IpcPublisher<SummonerMatchQuery>,
}

impl MatchDataHandler {
    pub fn new(
        match_repo: MatchRepository,
        summoner_repo: SummonerRepository,
        summoner_match_repo: SummonerMatchRepository,
        rx_channel: UnboundedReceiver<Match>,
        publisher: IpcPublisher<SummonerMatchQuery>,
    ) -> Self {
        Self {
            match_repo,
            summoner_repo,
            summoner_match_repo,
            rx_channel,
            publisher,
        }
    }

    /// Iterate on trying to receive data from [`Self::rx_channel`], and then
    // 1. Insert general data into DB
    // 2. Insert followed data into DB
    // 3. Send match ID to
    #[tracing::instrument]
    pub async fn start(mut self) {
        loop {
            match self.run().await {
                Ok(count) => info!("Inserted {count} summoner matches"),
                Err(e) => error!("Match Data Handler error: {e:?}"),
            }
        }
    }

    async fn run(&mut self) -> anyhow::Result<u8> {
        // Receive data
        let data = self
            .rx_channel
            .recv()
            .await
            .expect("Receiving channel closed unexpectedly");
        debug!("Received Match data: {:?}", data.metadata.match_id);

        // Insert general match data into DB
        // TODO: Batch inserts and/or DB jobs queue
        if let Err(e) = self
            .match_repo
            .insert(&model::Match {
                id: data.metadata.match_id.clone(),
                start_time: DateTime::from_timestamp_millis(data.info.game_start_timestamp)
                    .context("Unable to parse timestamp")?,
                duration: data.info.game_duration * 1000,
                queue_id: i64::from(u16::from(data.info.queue_id)),
                game_version: data.info.game_version.clone(),
                game_mode: data.info.game_mode.to_string(),
                winning_team_id: i64::from(get_winning_team(&data)?),
                surrender: get_surrender(&data)?,
                raw: serde_json::to_value(&data).ok(),
            })
            .await
        {
            // TODO: Retry
            anyhow::bail!("Failed to insert match into database: {e:?}");
        }

        // Insert followed info into DB
        let mut count = 0;
        for puuid in &data.metadata.participants {
            if self.summoner_repo.get(puuid).await?.is_none() {
                continue;
            }

            let Some(summoner_stats) = data.info.participants.iter().find(|p| p.puuid == *puuid)
            else {
                error!("Failed to find matching PUUID in participant data: {puuid}");
                continue;
            };

            if let Err(e) = self
                .summoner_match_repo
                .insert(&model::SummonerMatch {
                    puuid: puuid.into(),
                    match_id: data.metadata.match_id.clone(),
                    kills: summoner_stats.kills.into(),
                    deaths: summoner_stats.deaths.into(),
                    assists: summoner_stats.assists.into(),
                    champion_id: i64::from(i16::from(summoner_stats.champion()?)),
                    position: Some(summoner_stats.team_position.clone()),
                    longest_time_living: summoner_stats.longest_time_spent_living.into(),
                    time_dead: summoner_stats.total_time_spent_dead.into(),
                    team_id: i64::from(u16::from(summoner_stats.team_id)),
                })
                .await
            {
                error!("Failed to insert summoner match data into database: {e:?}");
                continue;
            }

            // TODO: Avoid cloning?
            let message = SummonerMatchQuery {
                puuid: puuid.clone(),
                match_id: data.metadata.match_id.clone(),
            };
            debug!("Sending match query: {message:?}");
            self.publisher.publish(message).await?;
            count += 1;
        }

        Ok(count)
    }
}

fn get_winning_team(data: &Match) -> anyhow::Result<u16> {
    Ok(data
        .info
        .participants
        .iter()
        .find(|participant| participant.win)
        .context("Missing winner")?
        .team_id
        .into())
}

fn get_surrender(data: &Match) -> anyhow::Result<bool> {
    Ok(data
        .info
        .participants
        .first()
        .context("Missing participants")?
        .game_ended_in_surrender)
}
