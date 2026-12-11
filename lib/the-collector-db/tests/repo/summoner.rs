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

        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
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

        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "SomeRandomPlayer".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };

        let repo = SummonerRepository::new(pool.clone());
        repo.insert(&summoner).await.expect("Successful insertion");

        let existing = query_for(&pool, &summoner.puuid).await;
        assert_eq!(existing.as_ref(), Some(&summoner));

        let new_summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "SomeNewRandomPlayer".into(),
            tag: "NA3".into(),
            create_time: DateTime::UNIX_EPOCH,
        };

        let result = repo.insert(&new_summoner).await;
        assert!(result.is_ok());
        let new = query_for(&pool, &new_summoner.puuid).await;
        assert_ne!(new, Some(new_summoner));
        let existing = query_for(&pool, &summoner.puuid).await;
        assert_eq!(existing, Some(summoner));
    }
}
