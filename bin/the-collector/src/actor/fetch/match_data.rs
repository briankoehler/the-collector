use crate::actor::Actor;
use anyhow::Context;
use riven::consts::RegionalRoute;
use riven::models::match_v5::Match;
use riven::{RiotApi, RiotApiError};
use std::future::Future;
use std::sync::Arc;
use tracing::debug;

type PublishedMatch = Arc<Match>;

pub(crate) trait GetMatch {
    type Error: std::error::Error + Send + Sync + 'static;
    fn get_match(
        &self,
        route: RegionalRoute,
        match_id: impl AsRef<str> + Send,
    ) -> impl Future<Output = Result<Option<Match>, Self::Error>> + Send;
}

impl GetMatch for Arc<RiotApi> {
    type Error = RiotApiError;

    async fn get_match(
        &self,
        route: RegionalRoute,
        match_id: impl AsRef<str> + Send,
    ) -> Result<Option<Match>, Self::Error> {
        self.match_v5().get_match(route, match_id.as_ref()).await
    }
}

/// Fetcher for [`Match`] data from the Riot API given match IDs.
#[derive(Debug)]
pub struct MatchFetcher<M: GetMatch> {
    riot_api: M,
}

impl<M: GetMatch> MatchFetcher<M> {
    pub fn new(riot_api: M) -> Self {
        Self { riot_api }
    }
}

impl<M: GetMatch + Send + Sync + 'static> Actor for MatchFetcher<M> {
    type Input = String;
    type Output = PublishedMatch;

    async fn handle(&mut self, match_id: String) -> anyhow::Result<PublishedMatch> {
        let match_data = self
            .riot_api
            .get_match(RegionalRoute::AMERICAS, &match_id)
            .await?
            .with_context(|| format!("No match with ID {match_id:?} found"))?;
        debug!(
            "Fetched match data for match: {:?}",
            match_data.metadata.match_id
        );
        Ok(Arc::new(match_data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::fetch::test_util::MockRiotApi;
    use riven::consts::{GameMode, GameType, Map, Queue};
    use riven::models::match_v5::{Info, Metadata};

    impl GetMatch for MockRiotApi<Option<Match>> {
        type Error = std::io::Error;

        async fn get_match(
            &self,
            _route: RegionalRoute,
            _match_id: impl AsRef<str> + Send,
        ) -> Result<Option<Match>, std::io::Error> {
            self.returns.lock().await.pop_front().expect("Not empty")
        }
    }

    /// `Match` with placeholder values and no participants or teams.
    fn fake_match(match_id: &str) -> Match {
        Match {
            metadata: Metadata {
                data_version: "2".into(),
                match_id: match_id.into(),
                participants: vec![],
            },
            info: Info {
                end_of_game_result: None,
                game_creation: 0,
                game_duration: 0,
                game_end_timestamp: None,
                game_id: 0,
                game_mode: GameMode::CLASSIC,
                game_name: String::new(),
                game_start_timestamp: 0,
                game_type: Some(GameType::MATCHED_GAME),
                game_version: String::new(),
                map_id: Map::SUMMONERS_RIFT,
                participants: vec![],
                platform_id: "NA1".into(),
                queue_id: Queue::SUMMONERS_RIFT_5V5_RANKED_SOLO,
                teams: vec![],
                tournament_code: None,
                game_mode_mutators: None,
            },
        }
    }

    #[tokio::test]
    async fn test_handle_success() {
        let match_id = "NA123";
        let riot_api = MockRiotApi::new([Ok(Some(fake_match(match_id)))]);
        let mut fetcher = MatchFetcher::new(riot_api);

        let result = fetcher.handle(match_id.into()).await.expect("Success");
        assert_eq!(result.metadata.match_id, match_id);
    }

    #[tokio::test]
    async fn test_handle_not_found() {
        let riot_api = MockRiotApi::new([Ok(None)]);
        let mut fetcher = MatchFetcher::new(riot_api);

        let error = fetcher.handle("NA123".into()).await.unwrap_err();
        assert_eq!(error.to_string(), r#"No match with ID "NA123" found"#);
    }

    #[tokio::test]
    async fn test_handle_api_error() {
        const ERROR_MESSAGE: &str = "SERVICE UNAVAILABLE";
        let riot_api = MockRiotApi::new([Err(std::io::Error::other(ERROR_MESSAGE))]);
        let mut fetcher = MatchFetcher::new(riot_api);

        let error = fetcher.handle("NA123".into()).await.unwrap_err();
        assert!(error.to_string().contains(ERROR_MESSAGE));
    }
}
