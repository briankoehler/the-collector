use crate::actor::Actor;
use riven::consts::RegionalRoute;
use riven::{RiotApi, RiotApiError};
use std::sync::Arc;
use tracing::debug;

// Max value that Riot API accepts for getting match IDs
const MAX_MATCHES: i32 = 100;

type PublishableMatchIds = Arc<[String]>;

pub(crate) trait GetMatchIdsByPuuid {
    type Error: std::error::Error + Send + Sync + 'static;
    fn get_match_ids_by_puuid(
        &self,
        route: RegionalRoute,
        query: GetMatchIdsQuery,
    ) -> impl std::future::Future<Output = Result<Vec<String>, Self::Error>> + Send;
}

impl GetMatchIdsByPuuid for Arc<RiotApi> {
    type Error = RiotApiError;

    async fn get_match_ids_by_puuid(
        &self,
        route: RegionalRoute,
        query: GetMatchIdsQuery,
    ) -> Result<Vec<String>, Self::Error> {
        self.match_v5()
            .get_match_ids_by_puuid(
                route,
                &query.puuid,
                query.count.or(Some(MAX_MATCHES)),
                None,
                None,
                query.start_time,
                None,
                None,
            )
            .await
    }
}

#[derive(Debug)]
pub struct GetMatchIdsQuery {
    pub puuid: String,
    pub start_time: Option<i64>,
    pub count: Option<i32>,
}

/// Fetcher for Match IDs from the Riot API given a [`GetMatchesQuery`].
#[derive(Debug)]
pub struct MatchIdsFetcher<M: GetMatchIdsByPuuid> {
    riot_api: M,
}

impl<M: GetMatchIdsByPuuid> MatchIdsFetcher<M> {
    pub fn new(riot_api: M) -> Self {
        Self { riot_api }
    }
}

impl<M: GetMatchIdsByPuuid + Send + Sync + 'static> Actor for MatchIdsFetcher<M> {
    type Input = GetMatchIdsQuery;
    type Output = PublishableMatchIds;

    async fn handle(&mut self, query: GetMatchIdsQuery) -> anyhow::Result<PublishableMatchIds> {
        let mut match_ids = self
            .riot_api
            .get_match_ids_by_puuid(RegionalRoute::AMERICAS, query)
            .await?;
        // Reverse the match IDs to iterate in chronological order
        match_ids.reverse();
        debug!("Got match IDs: {match_ids:?}");
        Ok(match_ids.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::fetch::test_util::MockRiotApi;
    use rstest::rstest;

    impl GetMatchIdsByPuuid for MockRiotApi<Vec<String>> {
        type Error = std::io::Error;

        async fn get_match_ids_by_puuid(
            &self,
            _route: RegionalRoute,
            _query: GetMatchIdsQuery,
        ) -> Result<Vec<String>, std::io::Error> {
            self.returns.lock().await.pop_front().expect("Not empty")
        }
    }

    #[rstest]
    #[case::found(&["NA123", "NA456", "NA789"])]
    #[case::empty(&[])]
    #[tokio::test]
    async fn test_handle_success(#[case] seeded_ids: &[&'static str]) {
        let seeded_ids: Vec<String> = seeded_ids.iter().map(ToString::to_string).collect();
        let riot_api = MockRiotApi::new([Ok(seeded_ids.clone())]);
        let mut fetcher = MatchIdsFetcher::new(riot_api);

        let result = fetcher
            .handle(GetMatchIdsQuery {
                puuid: "somepuuid".into(),
                start_time: None,
                count: Some(MAX_MATCHES),
            })
            .await
            .expect("Success");

        // Matches are reversed because RGAPI sends them back in reverse-chronological order
        assert_eq!(
            result.to_vec(),
            seeded_ids.into_iter().rev().collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn test_handle_api_error() {
        const ERROR_MESSAGE: &str = "NOT FOUND";
        let riot_api = MockRiotApi::new([Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            ERROR_MESSAGE,
        ))]);
        let mut fetcher = MatchIdsFetcher::new(riot_api);

        let error = fetcher
            .handle(GetMatchIdsQuery {
                puuid: "somepuuid".into(),
                start_time: None,
                count: None,
            })
            .await
            .unwrap_err();

        assert!(error.to_string().contains(ERROR_MESSAGE));
    }
}
