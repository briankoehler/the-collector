use crate::util::{connect, dummy_match, seed_matches};
use rstest::rstest;
use sqlx::pool::PoolOptions;
use sqlx::postgres::PgConnectOptions;
use sqlx::{PgPool, Postgres};
use the_collector_db::model;
use the_collector_db::repo::r#match::MatchRepository;

async fn query_for(pool: &PgPool, id: impl AsRef<str>) -> Option<model::Match> {
    sqlx::query_as!(
        model::Match,
        "SELECT id, start_time, duration, queue_id, game_version, game_mode, winning_team_id, surrender
        FROM match WHERE id = $1",
        id.as_ref()
    )
    .fetch_optional(pool)
    .await
    .expect("Successfully queries")
}

mod get {
    use super::*;

    #[rstest]
    #[case::has_matches(true)]
    #[case::no_matches(false)]
    #[sqlx::test]
    async fn test_get_success(
        #[case] has_matches: bool,
        #[ignore] pool_options: PoolOptions<Postgres>,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let match_data = dummy_match("123abc");
        if has_matches {
            seed_matches(&pool, [&match_data]).await;
        }

        let repo = MatchRepository::new(pool);
        let result = repo.get(&match_data.id).await.expect("Successful query");
        if has_matches {
            assert_eq!(result, Some(match_data));
        } else {
            assert!(result.is_none());
        }
    }
}

mod get_by_ids {
    use super::*;
    use std::collections::HashSet;

    #[rstest]
    #[case::has_matches(true)]
    #[case::no_matches(false)]
    #[sqlx::test]
    async fn test_get_by_ids_success(
        #[case] has_matches: bool,
        #[ignore] pool_options: PoolOptions<Postgres>,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let match_ids = ["a", "b", "c", "d"].map(ToString::to_string);
        let mut matches = HashSet::new();
        for id in &match_ids {
            matches.insert(dummy_match(id));
        }
        if has_matches {
            seed_matches(&pool, &matches).await;
        }

        // Seed others to make sure they're not selected by the query
        let extra_match = dummy_match("shouldntbeselected");
        seed_matches(&pool, [extra_match]).await;

        let repo = MatchRepository::new(pool);
        let result: HashSet<model::Match> = repo
            .get_by_ids(match_ids)
            .await
            .expect("Successful query")
            .into_iter()
            .collect();

        if has_matches {
            assert_eq!(result, matches);
        } else {
            assert!(result.is_empty());
        }
    }

    #[sqlx::test]
    async fn test_get_by_ids_empty_when_none_requested(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let match_ids = ["a", "b", "c", "d"].map(ToString::to_string);
        let mut matches = HashSet::new();
        for id in &match_ids {
            matches.insert(dummy_match(id));
        }
        seed_matches(&pool, &matches).await;

        let repo = MatchRepository::new(pool);
        let result = repo.get_by_ids([]).await.expect("Successful query");
        assert!(result.is_empty());
    }
}

mod get_latest_for_puuid {
    use super::*;
    use crate::util::{seed_summoner_matches, seed_summoners};
    use sqlx::types::chrono::DateTime;

    #[rstest]
    #[case::has_latest(true)]
    #[case::no_latest(false)]
    #[sqlx::test]
    async fn test_get_latest_for_puuid_success(
        #[case] has_latest: bool,
        #[ignore] pool_options: PoolOptions<Postgres>,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "uniquepuuid".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let old_match = model::Match {
            start_time: DateTime::from_timestamp(2, 0).expect("Valid date").to_utc(),
            ..dummy_match("oldmatch")
        };
        let new_match = model::Match {
            start_time: DateTime::from_timestamp(4, 0).expect("Valid date").to_utc(),
            ..dummy_match("newmatch")
        };
        let mut summoner_matches = Vec::new();
        for m in [&old_match, &new_match] {
            summoner_matches.push(model::SummonerMatch {
                puuid: summoner.puuid.clone(),
                match_id: m.id.clone(),
                kills: 0,
                deaths: 0,
                assists: 0,
                champion_id: 1,
                position: None,
                longest_time_living: 0,
                time_dead: 0,
                team_id: 100,
            });
        }

        seed_summoners(&pool, [&summoner]).await;
        if has_latest {
            seed_matches(&pool, [&old_match, &new_match]).await;
            seed_summoner_matches(&pool, &summoner_matches).await;
        }

        let repo = MatchRepository::new(pool);
        let result = repo
            .get_latest_for_puuid(&summoner.puuid)
            .await
            .expect("Successful query");
        if has_latest {
            assert_eq!(result, Some(new_match));
        } else {
            assert!(result.is_none());
        }
    }

    #[sqlx::test]
    async fn test_get_latest_for_puuid_none_when_no_matching_puuid(
        pool_options: PoolOptions<Postgres>,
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

        let repo = MatchRepository::new(pool);
        let result = repo
            .get_latest_for_puuid("wrongpuuid")
            .await
            .expect("Successful query");
        assert!(result.is_none());
    }
}

mod insert {
    use super::*;
    use std::assert_matches;
    use the_collector_db::error::Error;

    #[sqlx::test]
    async fn test_insert_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let repo = MatchRepository::new(pool.clone());
        let dummy_match = dummy_match("123abc");
        let result = repo.insert(&dummy_match).await.expect("Successful query");
        assert_eq!(result.rows_affected, 1);

        let found = query_for(&pool, &dummy_match.id).await;
        assert_eq!(found, Some(dummy_match));
    }

    #[sqlx::test]
    async fn test_insert_fails_on_existing(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let match_data = dummy_match("123abc");
        seed_matches(&pool, [&match_data]).await;

        let repo = MatchRepository::new(pool);
        let result = repo.insert(&match_data).await;
        assert_matches!(result, Err(Error::SqlxError(_)));
    }
}
