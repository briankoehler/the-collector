use crate::actor::Actor;
use crate::actor::fetch::account::AccountFetcher;
use crate::actor::fetch::match_data::MatchFetcher;
use crate::actor::fetch::match_ids::{GetMatchIdsQuery, MatchIdsFetcher};
use crate::actor::fetch::timeline::TimelineFetcher;
use crate::actor::filter::match_ids::NewMatchIdsFilter;
use crate::actor::transform::account_refresh::AccountRefresher;
use crate::actor::write::account::SummonerDbWriter;
use crate::actor::write::ipc::IpcWriter;
use crate::actor::write::match_data::MatchDbWriter;
use crate::actor::write::s3::S3JsonWriter;
use chrono::TimeDelta;
use config::Config;
use opendal::Operator;
use opendal::services::Garage;
use riven::RiotApi;
use riven::models::match_v5::{Match, Timeline};
use secrecy::ExposeSecret;
use std::sync::Arc;
use the_collector_db::PgPoolOptions;
use the_collector_db::repo::r#match::MatchRepository;
use the_collector_db::repo::summoner::SummonerRepository;
use the_collector_db::repo::summoner_match::SummonerMatchRepository;
use the_collector_ipc::SummonerMatchQuery;
use the_collector_ipc::{IPC_SUMMONER_MATCH_PATH, r#pub::IpcPublisher};
use tracing::{debug, info};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

mod actor;
mod config;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if dotenv::dotenv().is_ok() {
        info!("Loaded .env file");
    }
    setup_tracing_subscriber();

    info!("Loading configuration");
    let config = Config::load(std::env::args().nth(1)).await?;
    info!("Loaded configuration: {config:?}");

    // Setup Riot API
    info!("Setting up Riot API client");
    let riot_api = Arc::new(RiotApi::new(config.rgapi_key.expose_secret()));

    // Setup DB Repositories
    info!("Setting up DB client");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(config.database_url.expose_secret())
        .await?;
    let match_repo = MatchRepository::new(pool.clone());
    let summoner_repo = SummonerRepository::new(pool.clone());
    let summoner_match_repo = SummonerMatchRepository::new(pool.clone());

    info!("Starting actors");

    // Account pipeline
    let account_fetcher = AccountFetcher::new(riot_api.clone()).spawn();
    let account_refresher = AccountRefresher::new(summoner_repo.clone()).spawn();
    let summoner_writer = SummonerDbWriter::new(summoner_repo.clone()).spawn();

    // Match pipeline
    let match_ids_fetcher = MatchIdsFetcher::new(riot_api.clone()).spawn();
    let new_ids_filter = NewMatchIdsFilter::new(match_repo.clone()).spawn();
    let match_fetcher = MatchFetcher::new(riot_api.clone()).spawn();
    let match_writer = MatchDbWriter::new(
        match_repo.clone(),
        summoner_repo.clone(),
        summoner_match_repo.clone(),
    )
    .spawn();
    let summoner_match_ipc_writer = IpcWriter::<SummonerMatchQuery>::new(
        IpcPublisher::new(IPC_SUMMONER_MATCH_PATH).expect("Exists"),
    )
    .spawn();

    // Wiring
    account_fetcher.pipe_to(&summoner_writer)?;
    account_refresher.pipe_each_to(&summoner_writer)?;
    match_ids_fetcher.pipe_to(&new_ids_filter)?;
    match_fetcher.pipe_to(&match_writer)?;
    match_fetcher.pipe_to(&account_refresher)?;
    match_writer.pipe_to(&summoner_match_ipc_writer)?;
    new_ids_filter.pipe_each_to(&match_fetcher)?;

    // Optional features
    if let Some(s3_config) = config.s3_config
        && s3_config.enabled
    {
        let operator = Operator::new(
            Garage::default()
                .endpoint(&s3_config.endpoint)
                .bucket(&s3_config.bucket)
                .region(&s3_config.region)
                .access_key_id(&s3_config.access_key_id)
                .secret_access_key(s3_config.secret_access_key.expose_secret()),
        )?;

        // Timelines only fetched if S3 enabled, as that's the only use case currently
        let timeline_fetcher = TimelineFetcher::new(riot_api.clone()).spawn();
        let timeline_s3_writer = S3JsonWriter::<Timeline>::new(operator.clone()).spawn();
        let match_data_s3_writer = S3JsonWriter::<Match>::new(operator).spawn();

        match_fetcher.pipe_to(&match_data_s3_writer)?;
        new_ids_filter.pipe_each_to(&timeline_fetcher)?;
        timeline_fetcher.pipe_to(&timeline_s3_writer)?;
    }

    info!("Starting main loop");
    loop {
        debug!("Sleeping {}s...", config.iteration_secs);
        tokio::time::sleep(std::time::Duration::from_secs(config.iteration_secs)).await;

        // Start with looping summoners, because that's what we're using to query
        // the API. If we started with guilds or followings, we might end up sending
        // duplicate requests (or have to implement logic to avoid duplicates)
        let summoners = summoner_repo.get_all().await?;
        for summoner in summoners {
            // If we have a latest match to use, use that to determine when to query from.
            // Otherwise, use the time of the summoner being added to the database. This
            // avoids the workaround used for a long time in which the last match prior to
            // the summoner being added to the database had to be added and processed first.
            let start_time = match match_repo.get_latest_for_puuid(&summoner.puuid).await? {
                Some(latest_match) => latest_match
                    .start_time
                    .checked_add_signed(TimeDelta::milliseconds(latest_match.duration))
                    .expect("Time fits"),
                None => summoner.create_time,
            }
            .timestamp();

            let query = GetMatchIdsQuery {
                puuid: summoner.puuid,
                start_time: Some(start_time),
                count: None,
            };
            debug!("GetMatchIdsQuery: {query:?}");

            match_ids_fetcher.send(query)?;
        }
    }
}

fn setup_tracing_subscriber() {
    let layer = fmt::layer()
        .pretty()
        .with_level(true)
        .with_file(true)
        .with_line_number(true)
        .with_thread_names(true)
        .with_thread_ids(false)
        .with_target(false);
    tracing_subscriber::registry()
        .with(layer)
        .with(EnvFilter::from_default_env())
        .init();
}
