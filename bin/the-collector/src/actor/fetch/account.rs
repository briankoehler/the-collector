use crate::actor::Actor;
use anyhow::Context;
use riven::consts::RegionalRoute;
use riven::RiotApiError;
use riven::{models::account_v1::Account, RiotApi};
use std::future::Future;
use std::sync::Arc;

type PublishedAccount = Arc<Account>;

pub(crate) trait GetAccount {
    type Error: std::error::Error + Send + Sync + 'static;
    fn get_account(
        &self,
        route: RegionalRoute,
        account_info: UsernameAndTag,
    ) -> impl Future<Output = Result<Option<Account>, Self::Error>> + Send;
}

impl GetAccount for Arc<RiotApi> {
    type Error = RiotApiError;

    async fn get_account(
        &self,
        route: RegionalRoute,
        account_info: UsernameAndTag,
    ) -> Result<Option<Account>, Self::Error> {
        self.account_v1()
            .get_by_riot_id(route, &account_info.0, &account_info.1)
            .await
    }
}

#[derive(Debug, Clone)]
pub struct UsernameAndTag(pub String, pub String);

/// Fetcher [`Account`] information from Riot API, given a [`UsernameAndTag`].
#[derive(Debug)]
pub struct AccountFetcher<A: GetAccount> {
    riot_api: A,
}

impl<A: GetAccount> AccountFetcher<A> {
    pub fn new(riot_api: A) -> Self {
        Self { riot_api }
    }
}

impl<A: GetAccount + Send + Sync + 'static> Actor for AccountFetcher<A> {
    type Input = UsernameAndTag;
    type Output = PublishedAccount;

    async fn handle(&mut self, info: UsernameAndTag) -> anyhow::Result<PublishedAccount> {
        let name = format!("{info:?}");
        let account = self
            .riot_api
            .get_account(RegionalRoute::AMERICAS, info)
            .await?
            .with_context(|| format!("No account found for {name}"))?;
        Ok(Arc::new(account))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::fetch::test_util::MockRiotApi;

    impl GetAccount for MockRiotApi<Option<Account>> {
        type Error = std::io::Error;

        async fn get_account(
            &self,
            _route: RegionalRoute,
            _account_info: UsernameAndTag,
        ) -> Result<Option<Account>, Self::Error> {
            self.returns.lock().await.pop_front().expect("Not empty")
        }
    }

    #[tokio::test]
    async fn test_handle_success() {
        let seeded_account = Account {
            puuid: "123abc".into(),
            game_name: Some("Summoner".into()),
            tag_line: Some("NA1".into()),
        };
        let riot_api = MockRiotApi::new([Ok(Some(seeded_account.clone()))]);
        let mut fetcher = AccountFetcher::new(riot_api);

        let result = fetcher
            .handle(UsernameAndTag("Summoner".into(), "NA1".into()))
            .await
            .expect("Successful call");
        assert_eq!(result.puuid, seeded_account.puuid);
    }

    #[tokio::test]
    async fn test_handle_not_found() {
        let riot_api = MockRiotApi::new([Ok(None)]);
        let mut fetcher = AccountFetcher::new(riot_api);

        let account_info = UsernameAndTag("Summoner".into(), "NA1".into());
        let err = fetcher.handle(account_info.clone()).await.unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("No account found for {account_info:?}")
        );
    }

    #[tokio::test]
    async fn test_handle_api_error() {
        const ERROR_MESSAGE: &str = "TEST ERROR";
        let seeded_error = std::io::Error::new(std::io::ErrorKind::NotFound, ERROR_MESSAGE);
        let riot_api = MockRiotApi::new([Err(seeded_error)]);
        let mut fetcher = AccountFetcher::new(riot_api);

        let err = fetcher
            .handle(UsernameAndTag("Summoner".into(), "NA1".into()))
            .await
            .unwrap_err();
        assert!(err.to_string().contains(ERROR_MESSAGE));
    }
}
