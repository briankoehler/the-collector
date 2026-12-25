use crate::actor::Actor;
use anyhow::Context;
use riven::consts::RegionalRoute;
use riven::models::match_v5::Timeline;
use riven::{RiotApi, RiotApiError};
use std::future::Future;
use std::sync::Arc;

type PublishedTimeline = Arc<Timeline>;

pub(crate) trait GetTimeline {
    type Error: std::error::Error + Send + Sync + 'static;
    fn get_timeline(
        &self,
        route: RegionalRoute,
        match_id: impl AsRef<str> + Send,
    ) -> impl Future<Output = Result<Option<Timeline>, Self::Error>> + Send;
}

impl GetTimeline for Arc<RiotApi> {
    type Error = RiotApiError;

    async fn get_timeline(
        &self,
        route: RegionalRoute,
        match_id: impl AsRef<str> + Send,
    ) -> Result<Option<Timeline>, Self::Error> {
        self.match_v5().get_timeline(route, match_id.as_ref()).await
    }
}

pub struct TimelineFetcher<T: GetTimeline> {
    riot_api: T,
}

impl<T: GetTimeline> TimelineFetcher<T> {
    pub fn new(riot_api: T) -> Self {
        Self { riot_api }
    }
}

impl<T: GetTimeline + Send + Sync + 'static> Actor for TimelineFetcher<T> {
    type Input = String;
    type Output = PublishedTimeline;

    async fn handle(&mut self, input: Self::Input) -> anyhow::Result<Self::Output> {
        let timeline = self
            .riot_api
            .get_timeline(RegionalRoute::AMERICAS, &input)
            .await?
            .with_context(|| format!("No match timeline for match ID {input:?}"))?;
        Ok(PublishedTimeline::new(timeline))
    }
}

#[cfg(test)]
mod tests {
    use riven::models::match_v5::{InfoTimeLine, MetadataTimeLine};

    use crate::actor::fetch::test_util::MockRiotApi;

    use super::*;

    impl GetTimeline for MockRiotApi<Option<Timeline>> {
        type Error = std::io::Error;

        async fn get_timeline(
            &self,
            _route: RegionalRoute,
            _match_id: impl AsRef<str> + Send,
        ) -> Result<Option<Timeline>, std::io::Error> {
            self.returns.lock().await.pop_front().expect("Not empty")
        }
    }

    /// `Timeline` with placeholder values
    fn fake_timeline(match_id: &str) -> Timeline {
        Timeline {
            metadata: MetadataTimeLine {
                data_version: "0.0".into(),
                match_id: match_id.into(),
                participants: Vec::new(),
            },
            info: InfoTimeLine {
                end_of_game_result: None,
                frame_interval: 1,
                game_id: None,
                participants: None,
                frames: Vec::new(),
            },
        }
    }

    #[tokio::test]
    async fn test_handle_success() {
        let match_id = "NA123";
        let riot_api = MockRiotApi::new([Ok(Some(fake_timeline(match_id)))]);
        let mut fetcher = TimelineFetcher::new(riot_api);

        let result = fetcher.handle(match_id.into()).await.expect("Success");
        assert_eq!(result.metadata.match_id, match_id);
    }

    #[tokio::test]
    async fn test_handle_not_found() {
        let riot_api = MockRiotApi::new([Ok(None)]);
        let mut fetcher = TimelineFetcher::new(riot_api);

        let error = fetcher.handle("NA123".into()).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            r#"No match timeline for match ID "NA123""#
        );
    }

    #[tokio::test]
    async fn test_handle_api_error() {
        const ERROR_MESSAGE: &str = "SERVICE UNAVAILABLE";
        let riot_api = MockRiotApi::new([Err(std::io::Error::other(ERROR_MESSAGE))]);
        let mut fetcher = TimelineFetcher::new(riot_api);

        let error = fetcher.handle("NA123".into()).await.unwrap_err();
        assert!(error.to_string().contains(ERROR_MESSAGE));
    }
}
