use serde_json::Value;
use sqlx::pool::PoolOptions;
use sqlx::postgres::PgConnectOptions;
use sqlx::types::chrono::DateTime;
use sqlx::types::chrono::Utc;
use sqlx::Pool;
use sqlx::Postgres;
use std::borrow::Borrow;
use the_collector_db::model;

// TODO: Custom type that implements `sqlx::testing::TestSupport`.
pub async fn connect(
    pool_options: PoolOptions<Postgres>,
    connect_options: PgConnectOptions,
) -> Pool<Postgres> {
    pool_options
        .max_connections(1)
        .connect_with(connect_options)
        .await
        .expect("Successfully connects")
}

pub async fn seed_summoners<I>(pool: &Pool<Postgres>, summoners: I)
where
    I: IntoIterator,
    I::Item: Borrow<model::Summoner>,
{
    // Keep owned items alive for the duration of the function
    let items: Vec<I::Item> = summoners.into_iter().collect();
    if items.is_empty() {
        return;
    }

    let mut puuids = Vec::with_capacity(items.len());
    let mut game_names = Vec::with_capacity(items.len());
    let mut tags = Vec::with_capacity(items.len());
    let mut create_times = Vec::with_capacity(items.len());

    for item in &items {
        let s = item.borrow();
        puuids.push(s.puuid.as_str());
        game_names.push(s.game_name.as_str());
        tags.push(s.tag.as_str());
        create_times.push(s.create_time);
    }

    sqlx::query!(
        "INSERT INTO summoner (puuid, game_name, tag, create_time)
         SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], $4::timestamptz[])",
        &puuids as &[&str],
        &game_names as &[&str],
        &tags as &[&str],
        &create_times as &[DateTime<Utc>],
    )
    .execute(pool)
    .await
    .expect("Seeding is successful");
}

pub async fn seed_guilds<I>(pool: &Pool<Postgres>, guilds: I)
where
    I: IntoIterator,
    I::Item: Borrow<model::Guild>,
{
    let mut ids = Vec::new();
    let mut channel_ids = Vec::new();

    for item in guilds {
        let g = item.borrow();
        ids.push(g.id);
        channel_ids.push(g.channel_id);
    }

    sqlx::query!(
        "INSERT INTO guild (id, channel_id)
         SELECT * FROM UNNEST($1::bigint[], $2::bigint[])",
        &ids as &[i64],
        &channel_ids as &[Option<i64>],
    )
    .execute(pool)
    .await
    .expect("Seeding is successful");
}

pub async fn seed_guild_followings<I>(pool: &Pool<Postgres>, followings: I)
where
    I: IntoIterator,
    I::Item: Borrow<model::GuildFollowing>,
{
    let items: Vec<I::Item> = followings.into_iter().collect();
    if items.is_empty() {
        return;
    }

    let mut guild_ids = Vec::with_capacity(items.len());
    let mut puuids = Vec::with_capacity(items.len());

    for item in &items {
        let f = item.borrow();
        guild_ids.push(f.guild_id);
        puuids.push(f.puuid.as_str());
    }

    sqlx::query!(
        "INSERT INTO guild_following (guild_id, puuid)
         SELECT * FROM UNNEST($1::bigint[], $2::text[])",
        &guild_ids as &[i64],
        &puuids as &[&str],
    )
    .execute(pool)
    .await
    .expect("Seeding is successful");
}

pub async fn seed_summoner_matches<I>(pool: &Pool<Postgres>, summoner_matches: I)
where
    I: IntoIterator,
    I::Item: Borrow<model::SummonerMatch>,
{
    let items: Vec<I::Item> = summoner_matches.into_iter().collect();
    if items.is_empty() {
        return;
    }

    let mut puuids = Vec::with_capacity(items.len());
    let mut match_ids = Vec::with_capacity(items.len());
    let mut kills = Vec::with_capacity(items.len());
    let mut deaths = Vec::with_capacity(items.len());
    let mut assists = Vec::with_capacity(items.len());
    let mut champion_ids = Vec::with_capacity(items.len());
    let mut positions = Vec::with_capacity(items.len());
    let mut longest_times_living = Vec::with_capacity(items.len());
    let mut times_dead = Vec::with_capacity(items.len());
    let mut team_ids = Vec::with_capacity(items.len());

    for item in &items {
        let sm = item.borrow();
        puuids.push(sm.puuid.as_str());
        match_ids.push(sm.match_id.as_str());
        kills.push(sm.kills);
        deaths.push(sm.deaths);
        assists.push(sm.assists);
        champion_ids.push(sm.champion_id);
        positions.push(sm.position.as_deref());
        longest_times_living.push(sm.longest_time_living);
        times_dead.push(sm.time_dead);
        team_ids.push(sm.team_id);
    }

    sqlx::query!(
        "INSERT INTO summoner_match (
            puuid,
            match_id,
            kills,
            deaths,
            assists,
            champion_id,
            position,
            longest_time_living,
            time_dead,
            team_id
         )
         SELECT * FROM UNNEST(
            $1::text[],
            $2::text[],
            $3::bigint[],
            $4::bigint[],
            $5::bigint[],
            $6::bigint[],
            $7::text[],
            $8::bigint[],
            $9::bigint[],
            $10::bigint[]
         )",
        &puuids as &[&str],
        &match_ids as &[&str],
        &kills as &[i64],
        &deaths as &[i64],
        &assists as &[i64],
        &champion_ids as &[i64],
        &positions as &[Option<&str>],
        &longest_times_living as &[i64],
        &times_dead as &[i64],
        &team_ids as &[i64],
    )
    .execute(pool)
    .await
    .expect("Seeding is successful");
}

pub async fn seed_matches<I>(pool: &Pool<Postgres>, matches: I)
where
    I: IntoIterator,
    I::Item: Borrow<model::Match>,
{
    let items: Vec<I::Item> = matches.into_iter().collect();
    if items.is_empty() {
        return;
    }

    let mut ids = Vec::with_capacity(items.len());
    let mut start_times = Vec::with_capacity(items.len());
    let mut durations = Vec::with_capacity(items.len());
    let mut queue_ids = Vec::with_capacity(items.len());
    let mut game_versions = Vec::with_capacity(items.len());
    let mut game_modes = Vec::with_capacity(items.len());
    let mut winning_team_ids = Vec::with_capacity(items.len());
    let mut surrenders = Vec::with_capacity(items.len());
    let mut raws = Vec::with_capacity(items.len());

    for item in &items {
        let m = item.borrow();
        ids.push(m.id.as_str());
        start_times.push(m.start_time);
        durations.push(m.duration);
        queue_ids.push(m.queue_id);
        game_versions.push(m.game_version.as_str());
        game_modes.push(m.game_mode.as_str());
        winning_team_ids.push(m.winning_team_id);
        surrenders.push(m.surrender);
        raws.push(m.raw.as_ref());
    }

    sqlx::query!(
        "INSERT INTO match (
            id,
            start_time,
            duration,
            queue_id,
            game_version,
            game_mode,
            winning_team_id,
            surrender,
            raw
         )
         SELECT * FROM UNNEST(
            $1::text[],
            $2::timestamptz[],
            $3::bigint[],
            $4::bigint[],
            $5::text[],
            $6::text[],
            $7::bigint[],
            $8::boolean[],
            $9::jsonb[]
         )",
        &ids as &[&str],
        &start_times as &[DateTime<Utc>],
        &durations as &[i64],
        &queue_ids as &[i64],
        &game_versions as &[&str],
        &game_modes as &[&str],
        &winning_team_ids as &[i64],
        &surrenders as &[bool],
        &raws as &[Option<&Value>],
    )
    .execute(pool)
    .await
    .expect("Seeding is successful");
}

/// Convenience function to get a dummy match with a specific ID. Other
/// field values are preset dummy values.
pub fn dummy_match(id: impl ToString) -> model::Match {
    model::Match {
        id: id.to_string(),
        start_time: DateTime::UNIX_EPOCH,
        duration: 1,
        queue_id: 200,
        game_version: "1.1.1".into(),
        game_mode: "CHERRY".into(),
        winning_team_id: 200,
        surrender: false,
        raw: None,
    }
}
