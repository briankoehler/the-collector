use std::time::Duration;

use anyhow::Context as _;
use command::Data;
use config::Config;
use ddragon::DataDragon;
use governor::{Quota, RateLimiter};
use handler::bot::BotHandler;
use handler::message::MessageHandler;
use message::MessageBuilder;
use poise::serenity_prelude::{Client, GatewayIntents};
use poise::{Framework, FrameworkOptions};
use riven::RiotApi;
use secrecy::ExposeSecret;
use the_collector_db::repo::guild::GuildRepository;
use the_collector_db::repo::guild_following::GuildFollowingRepository;
use the_collector_db::repo::r#match::MatchRepository;
use the_collector_db::repo::summoner::SummonerRepository;
use the_collector_db::repo::summoner_match::SummonerMatchRepository;
use the_collector_db::PgPoolOptions;
use the_collector_ipc::{sub::IpcSubscriber, IPC_SUMMONER_MATCH_PATH};
use tokio::sync::Mutex;
use tracing::info;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::command::DataRepository;

mod command;
mod config;
mod ddragon;
mod evaluator;
mod handler;
mod message;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if dotenv::dotenv().is_ok() {
        info!("Loaded .env file");
    }
    setup_tracing_subscriber();

    info!("Loading configuration");
    let config = Config::load(std::env::args().nth(1)).await?;
    info!("Loaded configuation: {config:?}");

    info!("Setting up DB client");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(config.database_url.expose_secret())
        .await
        .context("Failed to connect to database")?;
    let guild_repo = GuildRepository::new(pool.clone());
    let guild_following_repo = GuildFollowingRepository::new(pool.clone());
    let match_repo = MatchRepository::new(pool.clone());
    let summoner_repo = SummonerRepository::new(pool.clone());
    let summoner_match_repo = SummonerMatchRepository::new(pool.clone());

    // Setup Riot API
    info!("Setting up Riot API client");
    let riot_api = RiotApi::new(config.rgapi_key.expose_secret());

    let data_repo = DataRepository {
        summoner_repo: summoner_repo.clone(),
        summoner_match_repo: summoner_match_repo.clone(),
        guild_repo: guild_repo.clone(),
        guild_following_repo: guild_following_repo.clone(),
        match_repo: match_repo.clone(),
    };
    let framework = Framework::builder()
        .options(FrameworkOptions {
            commands: vec![
                command::about(),
                command::follow(),
                command::here(),
                command::leaderboard(),
                command::list(),
                command::stats(),
                command::unfollow(),
                command::unhere(),
            ],
            ..Default::default()
        })
        .setup(move |ctx, _ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;
                Ok(Data {
                    data_repo,
                    data_dragon: Mutex::new(DataDragon::new()),
                    riot_api,
                    rate_limiter: config.rate_limit_config.map(|config| {
                        RateLimiter::keyed(
                            Quota::with_period(Duration::from_secs(config.period_secs.into()))
                                .expect("Duration is non-zero")
                                .allow_burst(config.burst_limit),
                        )
                    }),
                    follow_limit: config.follow_limit,
                })
            })
        })
        .build();

    // TODO: Consolidate the event handler to the poise framework builder
    let mut client = Client::builder(config.discord_token.expose_secret(), GatewayIntents::all())
        .framework(framework)
        .event_handler(BotHandler {
            guild_repo: guild_repo.clone(),
        })
        .await
        .context("Failed to create client")?;

    let summoner_match_handler = MessageHandler {
        summoner_repo,
        summoner_match_repo,
        guild_repo: guild_repo.clone(),
        match_repo,
        subscriber: IpcSubscriber::new(IPC_SUMMONER_MATCH_PATH)?,
        evaluator: config.match_stats_evaluator,
        message_builder: MessageBuilder::new(config.message_templates_path).await?,
        http: client.http.clone(),
    };
    info!("Starting Summoner Match Handler");
    tokio::task::spawn(async move { summoner_match_handler.start().await });

    info!("Starting client");
    client.start().await.context("Client exited its loop")?;

    Ok(())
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
