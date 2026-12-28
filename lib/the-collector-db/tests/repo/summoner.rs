use crate::util::{connect, seed_summoners};
use sqlx::pool::PoolOptions;
use sqlx::postgres::PgConnectOptions;
use sqlx::types::chrono::DateTime;
use sqlx::{Pool, Postgres};
use the_collector_db::model;
use the_collector_db::repo::summoner::SummonerRepository;

async fn query_for(pool: &Pool<Postgres>, puuid: impl AsRef<str>) -> Option<model::Summoner> {
    sqlx::query_as!(
        model::Summoner,
        "SELECT * FROM summoner WHERE puuid = $1",
        puuid.as_ref(),
    )
    .fetch_optional(pool)
    .await
    .expect("Successfully queries")
}

mod get {
    use super::*;

    #[sqlx::test]
    async fn test_get_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "TestSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        seed_summoners(&pool, [&summoner]).await;

        let repo = SummonerRepository::new(pool);
        let result = repo.get(&summoner.puuid).await;
        assert_eq!(result.unwrap(), Some(summoner));
    }

    #[sqlx::test]
    async fn test_get_missing_returns_none(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = SummonerRepository::new(pool);
        let result = repo.get("somepuuidwithnorecord").await;
        assert_eq!(result.unwrap(), None);
    }
}

mod get_all {
    use super::*;

    #[sqlx::test]
    async fn test_get_all_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let mut summoners = Vec::new();
        for i in 0..4 {
            summoners.push(model::Summoner {
                puuid: format!("testpuuid{i}"),
                game_name: format!("summoner{i}"),
                tag: "NA1".into(),
                create_time: DateTime::UNIX_EPOCH,
            })
        }

        seed_summoners(&pool, &summoners).await;

        let repo = SummonerRepository::new(pool);
        let found = repo.get_all().await.expect("Query succeeds");

        for summoner in summoners {
            assert!(found.contains(&summoner));
        }
    }

    #[sqlx::test]
    async fn test_get_all_missing_returns_empty_vec(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = SummonerRepository::new(pool);
        let result = repo.get_all().await.expect("Query successful");
        assert!(result.is_empty());
    }
}

mod get_by_name {
    use super::*;

    #[sqlx::test]
    async fn test_get_by_name_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "Player123".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };

        seed_summoners(&pool, [&summoner]).await;

        let repo = SummonerRepository::new(pool);
        let result = repo
            .get_by_name(&summoner.game_name, &summoner.tag)
            .await
            .expect("Query successful");
        assert_eq!(result, Some(summoner));
    }

    #[sqlx::test]
    async fn test_get_by_name_missing_returns_none(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = SummonerRepository::new(pool);
        let result = repo
            .get_by_name("missingname", "missingtag")
            .await
            .expect("Query successful");
        assert!(result.is_none());
    }
}

mod insert {
    use super::*;

    #[sqlx::test]
    async fn test_insert_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::NewSummoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
        };

        let before = query_for(&pool, &summoner.puuid).await;
        assert!(before.is_none());

        let repo = SummonerRepository::new(pool.clone());
        repo.insert(&summoner).await.expect("Successful insertion");

        let after = query_for(&pool, &summoner.puuid).await;
        assert!(after.is_some());
    }

    #[sqlx::test]
    async fn test_insert_success_on_existing(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::NewSummoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
        };

        let repo = SummonerRepository::new(pool.clone());
        repo.insert(&summoner).await.expect("Successful insertion");

        let existing = query_for(&pool, &summoner.puuid).await;
        assert_eq!(existing.as_ref().expect("Should exist"), &summoner);

        let new_summoner = model::NewSummoner {
            puuid: "123abc".into(),
            game_name: "SomeNewRandomPlayer".into(),
            tag: "NA3".into(),
        };

        let result = repo.insert(&new_summoner).await;
        assert!(result.is_ok());
        let new = query_for(&pool, &new_summoner.puuid).await;
        assert_ne!(new.expect("Should exist"), new_summoner);
        let existing = query_for(&pool, &summoner.puuid).await;
        assert_eq!(existing.expect("Should exist"), summoner);
    }
}

mod upsert {
    use super::*;

    #[sqlx::test]
    async fn test_upsert_inserts_when_none(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner = model::NewSummoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
        };

        let before = query_for(&pool, &summoner.puuid).await;
        assert!(before.is_none());

        let repo = SummonerRepository::new(pool.clone());
        repo.upsert(&summoner).await.expect("Successful insertion");

        let after = query_for(&pool, &summoner.puuid).await;
        assert!(after.is_some());
    }

    #[sqlx::test]
    async fn test_upsert_updates_when_existing(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let original_summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "SomeNewRandomPlayer".into(),
            tag: "NA3".into(),
            create_time: DateTime::UNIX_EPOCH,
        };

        seed_summoners(&pool, [&original_summoner]).await;

        let original = query_for(&pool, &original_summoner.puuid).await;
        assert_eq!(original.expect("Should exist"), original_summoner);

        let new_summoner = model::NewSummoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
        };

        let repo = SummonerRepository::new(pool.clone());
        repo.upsert(&new_summoner)
            .await
            .expect("Successful insertion");

        let after = query_for(&pool, &new_summoner.puuid).await;
        assert_eq!(
            after,
            Some(model::Summoner {
                game_name: new_summoner.game_name,
                tag: new_summoner.tag,
                ..original_summoner
            })
        )
    }
}

mod get_stats {
    use crate::util::{dummy_match, seed_matches, seed_summoner_matches};

    use super::*;

    #[sqlx::test]
    async fn test_get_stats_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let summoner1 = model::Summoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let summoner2 = model::Summoner {
            puuid: "456def".into(),
            game_name: "SomeOtherPlayer".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let summoners = vec![&summoner1, &summoner2];
        let mut matches = Vec::new();
        for i in 0..10 {
            matches.push(model::Match {
                queue_id: 400,
                ..dummy_match(i.to_string())
            });
        }
        for i in 10..20 {
            matches.push(model::Match {
                queue_id: 100,
                ..dummy_match(i.to_string())
            });
        }

        let mut summoner_matches = Vec::new();
        for m in &matches {
            for summoner in &summoners {
                summoner_matches.push(model::SummonerMatch {
                    puuid: summoner.puuid.clone(),
                    match_id: m.id.clone(),
                    kills: 1,
                    deaths: 2,
                    assists: 3,
                    champion_id: 100,
                    position: None,
                    longest_time_living: 4,
                    time_dead: 5,
                    team_id: 6,
                });
            }
        }

        seed_summoners(&pool, summoners).await;
        seed_matches(&pool, &matches).await;
        seed_summoner_matches(&pool, &summoner_matches).await;

        let repo = SummonerRepository::new(pool.clone());
        let result = repo
            .get_stats(&summoner1.game_name, &summoner1.tag)
            .await
            .expect("Successful query")
            .expect("Is found");
        // TODO: Probably better to asser the entire thing
        assert_eq!(result.kills, 10);
        assert_eq!(result.deaths, 20);
        assert_eq!(result.assists, 30);
        assert_eq!(result.num_matches, 10);
    }

    #[sqlx::test]
    async fn test_gets_stats_none_when_not_found(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = SummonerRepository::new(pool.clone());
        let result = repo
            .get_stats("wrongpuuid", "NA1")
            .await
            .expect("Successful query");
        assert!(result.is_none());
    }
}
