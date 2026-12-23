use crate::actor::Actor;
use anyhow::Context;
use chrono::DateTime;
use riven::models::match_v5::Match;
use std::sync::Arc;
use the_collector_db::model;
use the_collector_db::repo::r#match::MatchRepository;
use the_collector_db::repo::summoner::SummonerRepository;
use the_collector_db::repo::summoner_match::SummonerMatchRepository;
use the_collector_ipc::SummonerMatchQuery;
use tracing::{debug, error, info};

/// Writes match data to the database, and outputs a query
/// for each followed summoner that was inserted.
#[derive(Debug)]
pub struct MatchDbWriter {
    match_repo: MatchRepository,
    summoner_repo: SummonerRepository,
    summoner_match_repo: SummonerMatchRepository,
}

impl MatchDbWriter {
    pub fn new(
        match_repo: MatchRepository,
        summoner_repo: SummonerRepository,
        summoner_match_repo: SummonerMatchRepository,
    ) -> Self {
        Self {
            match_repo,
            summoner_repo,
            summoner_match_repo,
        }
    }
}

impl Actor for MatchDbWriter {
    type Input = Arc<Match>;
    type Output = Arc<[SummonerMatchQuery]>;

    #[tracing::instrument(skip(self, data))]
    async fn handle(&mut self, data: Arc<Match>) -> anyhow::Result<Self::Output> {
        debug!("Received Match data: {:?}", data.metadata.match_id);

        // Insert general match data into DB
        // TODO: Batch inserts and/or DB jobs queue
        // TODO: Retry
        self.match_repo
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
                raw: serde_json::to_value(data.as_ref()).ok(),
            })
            .await
            .map_err(|e| anyhow::anyhow!("Failed to insert match into database: {e:?}"))?;

        // Insert followed info into DB
        let mut queries = Vec::new();
        for puuid in &data.metadata.participants {
            match self.summoner_repo.get(puuid).await {
                Ok(Some(_)) => {}
                Ok(None) => continue,
                Err(e) => {
                    error!("Failed to look up summoner {puuid}: {e:?}");
                    continue;
                }
            }

            let Some(stats) = data.info.participants.iter().find(|p| p.puuid == *puuid) else {
                error!("Failed to find matching PUUID in participant data: {puuid}");
                continue;
            };

            let champion = match stats.champion() {
                Ok(champion) => champion,
                Err(e) => {
                    error!("Unknown champion for {puuid}: {e:?}");
                    continue;
                }
            };

            if let Err(e) = self
                .summoner_match_repo
                .insert(&model::SummonerMatch {
                    puuid: puuid.into(),
                    match_id: data.metadata.match_id.clone(),
                    kills: stats.kills.into(),
                    deaths: stats.deaths.into(),
                    assists: stats.assists.into(),
                    champion_id: i64::from(i16::from(champion)),
                    position: Some(stats.team_position.clone()),
                    longest_time_living: stats.longest_time_spent_living.into(),
                    time_dead: stats.total_time_spent_dead.into(),
                    team_id: i64::from(u16::from(stats.team_id)),
                })
                .await
            {
                error!("Failed to insert summoner match data into database: {e:?}");
                continue;
            }

            queries.push(SummonerMatchQuery {
                puuid: puuid.clone(),
                match_id: data.metadata.match_id.clone(),
            });
        }

        info!("Inserted {} summoner matches", queries.len());
        Ok(queries.into())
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
