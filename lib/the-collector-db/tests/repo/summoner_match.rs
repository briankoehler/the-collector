use crate::util::{connect, dummy_match, seed_matches, seed_summoner_matches, seed_summoners};
use rstest::rstest;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::types::chrono::DateTime;
use the_collector_db::model;
use the_collector_db::repo::summoner_match::SummonerMatchRepository;

async fn query_for(
    pool: &PgPool,
    puuid: impl AsRef<str>,
    match_id: impl AsRef<str>,
) -> Option<model::SummonerMatch> {
    sqlx::query_as!(
        model::SummonerMatch,
        "SELECT * FROM summoner_match WHERE puuid = $1 AND match_id = $2",
        puuid.as_ref(),
        match_id.as_ref(),
    )
    .fetch_optional(pool)
    .await
    .expect("Successfully queries")
}

mod get {
    use super::*;

    #[rstest]
    #[case::some_on_match(true)]
    #[case::none_on_no_match(false)]
    #[sqlx::test]
    async fn test_get_success(
        #[case] has_match: bool,
        #[ignore] pool_options: PgPoolOptions,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "uniquepuuid".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let match_data = dummy_match("matchid");
        let summoner_match = model::SummonerMatch {
            puuid: summoner.puuid.clone(),
            match_id: match_data.id.clone(),
            kills: 0,
            deaths: 0,
            assists: 0,
            champion_id: 1,
            position: None,
            longest_time_living: 0,
            time_dead: 0,
            team_id: 100,
        };

        seed_summoners(&pool, [&summoner]).await;
        seed_matches(&pool, [&match_data]).await;
        if has_match {
            seed_summoner_matches(&pool, [&summoner_match]).await;
        }

        let repo = SummonerMatchRepository::new(pool);
        let result = repo
            .get(&summoner.puuid, &match_data.id)
            .await
            .expect("Successful query");
        if has_match {
            assert_eq!(result, Some(summoner_match));
        } else {
            assert!(result.is_none());
        }
    }
}

mod get_leaderboard {
    use super::*;
    use crate::util::{seed_guild_followings, seed_guilds};

    #[ignore]
    #[sqlx::test]
    async fn test_get_leaderboard_is_ordered(
        _pool_options: PgPoolOptions,
        _connect_options: PgConnectOptions,
    ) {
        todo!("After implementing ordering");
    }

    #[sqlx::test]
    async fn test_get_leaderboard_gets_only_specified_guild_follows(
        pool_options: PgPoolOptions,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        // 4 summoners
        let mut summoners = Vec::new();
        for i in 0..4 {
            summoners.push(model::Summoner {
                puuid: i.to_string(),
                game_name: format!("Summoner{i}"),
                tag: "NA1".into(),
                create_time: DateTime::UNIX_EPOCH,
            });
        }

        // 2 guilds
        let mut guilds = Vec::new();
        for i in 0..2 {
            guilds.push(model::Guild {
                id: i,
                channel_id: None,
            });
        }

        // Guild 1 follows first 2 summoners; Guild 2 follows other 2
        let mut guild_followings = Vec::new();
        for i in 0..summoners.len() {
            let guild_index = match i < summoners.len() / 2 {
                true => 0,
                false => 1,
            };
            guild_followings.push(model::GuildFollowing {
                guild_id: guilds[guild_index].id,
                puuid: summoners[i].puuid.clone(),
            });
        }

        // 40 matches
        let mut matches = Vec::new();
        for i in 0..40 {
            matches.push(model::Match {
                queue_id: 400,
                ..dummy_match(i)
            });
        }

        // All 4 summoners played in all 40 matches with a 0/10/2 stat line
        let mut summoner_matches = Vec::new();
        for m in &matches {
            for summoner in &summoners {
                summoner_matches.push(model::SummonerMatch {
                    puuid: summoner.puuid.clone(),
                    match_id: m.id.clone(),
                    kills: 0,
                    deaths: 10,
                    assists: 2,
                    champion_id: 100,
                    position: None,
                    longest_time_living: 0,
                    time_dead: 0,
                    team_id: 100,
                });
            }
        }

        seed_summoners(&pool, &summoners).await;
        seed_guilds(&pool, &guilds).await;
        seed_guild_followings(&pool, &guild_followings).await;
        seed_matches(&pool, &matches).await;
        seed_summoner_matches(&pool, &summoner_matches).await;

        let repo = SummonerMatchRepository::new(pool);
        let result = repo
            .get_leaderboard(guilds[0].id, 10)
            .await
            .expect("Successful query");

        dbg!(&result);

        // Verify all summoner matches in the leaderboard are one of the summoners followed guild #1
        assert_eq!(result.len(), 10);
        assert!(
            result
                .iter()
                .all(|summoner_match| summoner_match.puuid == summoners[0].puuid
                    || summoner_match.puuid == summoners[1].puuid)
        );
    }

    #[ignore]
    #[sqlx::test]
    async fn test_get_leaderboard_empty_if_no_matches(
        pool_options: PgPoolOptions,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let guild = model::Guild {
            id: 1,
            channel_id: None,
        };
        let guild_following = model::GuildFollowing {
            puuid: summoner.puuid.clone(),
            guild_id: guild.id,
        };

        seed_summoners(&pool, [&summoner]).await;
        seed_guilds(&pool, [&guild]).await;
        seed_guild_followings(&pool, [&guild_following]).await;

        let repo = SummonerMatchRepository::new(pool);
        let result = repo
            .get_leaderboard(guild.id, 10)
            .await
            .expect("Successful query");
        assert!(result.is_empty());
    }

    #[sqlx::test]
    async fn test_get_leaderboard_returns_as_many_as_possible_if_not_enough(
        pool_options: PgPoolOptions,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let guild = model::Guild {
            id: 1,
            channel_id: None,
        };
        let guild_following = model::GuildFollowing {
            puuid: summoner.puuid.clone(),
            guild_id: guild.id,
        };
        let mut matches = Vec::new();
        for i in 0..5 {
            matches.push(model::Match {
                queue_id: 400,
                ..dummy_match(i.to_string())
            });
        }
        let mut summoner_matches = Vec::new();
        for m in &matches {
            summoner_matches.push(model::SummonerMatch {
                puuid: summoner.puuid.clone(),
                match_id: m.id.clone(),
                kills: 0,
                deaths: 3,
                assists: 0,
                champion_id: 100,
                position: None,
                longest_time_living: 0,
                time_dead: 0,
                team_id: 200,
            });
        }

        seed_summoners(&pool, [&summoner]).await;
        seed_guilds(&pool, [&guild]).await;
        seed_guild_followings(&pool, [&guild_following]).await;
        seed_matches(&pool, &matches).await;
        seed_summoner_matches(&pool, &summoner_matches).await;

        let repo = SummonerMatchRepository::new(pool);
        let result = repo
            .get_leaderboard(guild.id, 10)
            .await
            .expect("Successful query");
        assert_eq!(result.len(), matches.len());
    }
}

mod insert {
    use super::*;
    use std::assert_matches;
    use the_collector_db::error::Error;

    #[sqlx::test]
    async fn test_insert_success(pool_options: PgPoolOptions, connect_options: PgConnectOptions) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "uniquepuuid".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let match_data = dummy_match("matchid");
        let summoner_match = model::SummonerMatch {
            puuid: summoner.puuid.clone(),
            match_id: match_data.id.clone(),
            kills: 0,
            deaths: 0,
            assists: 0,
            champion_id: 1,
            position: None,
            longest_time_living: 0,
            time_dead: 0,
            team_id: 100,
        };

        seed_summoners(&pool, [&summoner]).await;
        seed_matches(&pool, [&match_data]).await;

        let repo = SummonerMatchRepository::new(pool.clone());
        let result = repo
            .insert(&summoner_match)
            .await
            .expect("Successful query");
        assert_eq!(result.rows_affected, 1);

        let found = query_for(&pool, &summoner.puuid, &match_data.id).await;
        assert_eq!(found, Some(summoner_match));
    }

    #[sqlx::test]
    async fn test_insert_fails_on_existing(
        pool_options: PgPoolOptions,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "uniquepuuid".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let match_data = dummy_match("matchid");
        let summoner_match = model::SummonerMatch {
            puuid: summoner.puuid.clone(),
            match_id: match_data.id.clone(),
            kills: 0,
            deaths: 0,
            assists: 0,
            champion_id: 1,
            position: None,
            longest_time_living: 0,
            time_dead: 0,
            team_id: 100,
        };

        seed_summoners(&pool, [&summoner]).await;
        seed_matches(&pool, [&match_data]).await;
        seed_summoner_matches(&pool, [&summoner_match]).await;

        let repo = SummonerMatchRepository::new(pool);
        let result = repo.insert(&summoner_match).await;
        assert_matches!(result, Err(Error::SqlxError(_)));
    }
}
