use crate::util::{connect, seed_guilds};
use sqlx::pool::PoolOptions;
use sqlx::postgres::PgConnectOptions;
use sqlx::{Pool, Postgres};
use the_collector_db::model;
use the_collector_db::repo::guild::GuildRepository;

async fn query_for(pool: &Pool<Postgres>, id: i64) -> Option<model::Guild> {
    sqlx::query_as!(model::Guild, "SELECT * FROM guild WHERE id = $1", id)
        .fetch_optional(pool)
        .await
        .expect("Successfully queries")
}

mod get_all {
    use super::*;

    #[sqlx::test]
    async fn test_get_all_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let mut guilds = Vec::new();
        for i in 0..3 {
            guilds.push(model::Guild {
                id: i,
                channel_id: None,
            });
        }
        seed_guilds(&pool, &guilds).await;

        let repo = GuildRepository::new(pool);
        let result = repo.get_all().await.expect("Query successful");
        assert_eq!(result, guilds);
    }

    #[sqlx::test]
    async fn test_get_all_success_empty_vec_when_none(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = GuildRepository::new(pool);
        let result = repo.get_all().await.expect("Query successful");
        assert!(result.is_empty());
    }
}

mod get_followers_of_puuid {
    use super::*;
    use crate::util::{seed_guild_followings, seed_summoners};
    use rstest::rstest;
    use sqlx::types::chrono::DateTime;

    #[rstest]
    #[case::some_followers(true)]
    #[case::no_followers(false)]
    #[sqlx::test]
    async fn test_get_followers_of_puuid_success(
        #[case] should_seed: bool,
        #[ignore] pool_options: PoolOptions<Postgres>,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let mut guilds = Vec::new();
        if should_seed {
            guilds.push(model::Guild {
                id: 123,
                channel_id: None,
            });
            guilds.push(model::Guild {
                id: 456,
                channel_id: None,
            });
        }
        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let mut guild_following = Vec::new();
        for guild in &guilds {
            guild_following.push(model::GuildFollowing {
                guild_id: guild.id,
                puuid: summoner.puuid.clone(),
            });
        }

        seed_guilds(&pool, &guilds).await;
        seed_summoners(&pool, [&summoner]).await;
        seed_guild_followings(&pool, &guild_following).await;

        let repo = GuildRepository::new(pool);
        let result = repo
            .get_followers_of_puuid(summoner.puuid)
            .await
            .expect("Successful query");
        assert_eq!(result, guilds);
    }

    #[sqlx::test]
    async fn test_get_followers_of_puuid_empty_when_no_puuid_match(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = GuildRepository::new(pool);
        let result = repo
            .get_followers_of_puuid("invalidpuuid")
            .await
            .expect("Successful query");
        assert!(result.is_empty());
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

        let guild = model::Guild {
            id: 999,
            channel_id: None,
        };

        let repo = GuildRepository::new(pool.clone());
        let result = repo.insert(&guild).await.expect("Insert successful");
        assert_eq!(result.rows_affected, 1);

        let found = query_for(&pool, guild.id).await;
        assert_eq!(found, Some(guild));
    }

    #[sqlx::test]
    async fn test_insert_conflict_does_nothing(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 1,
            channel_id: None,
        };
        let repo = GuildRepository::new(pool.clone());
        repo.insert(&guild)
            .await
            .expect("Initial insert successful");
        let found = query_for(&pool, 1).await;
        assert!(found.is_some());

        let guild_to_conflict = model::Guild {
            id: 1,
            channel_id: Some(2),
        };

        let result = repo
            .insert(&guild_to_conflict)
            .await
            .expect("Insert successful");
        assert_eq!(result.rows_affected, 0);

        let found = query_for(&pool, guild_to_conflict.id).await;
        assert_eq!(found, Some(guild));
    }
}

mod update_channel {
    use super::*;

    #[sqlx::test]
    async fn test_update_channel_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 1,
            channel_id: None,
        };
        seed_guilds(&pool, [&guild]).await;

        let repo = GuildRepository::new(pool.clone());
        let result = repo
            .update_channel(guild.id, Some(123))
            .await
            .expect("Successful query");
        assert_eq!(result.rows_affected, 1);

        let found = query_for(&pool, guild.id).await;
        assert_eq!(
            found,
            Some(model::Guild {
                id: 1,
                channel_id: Some(123),
            })
        );
    }

    #[sqlx::test]
    async fn test_update_channel_success_when_no_match(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let repo = GuildRepository::new(pool);
        let result = repo
            .update_channel(1, None::<i64>)
            .await
            .expect("Successful query");
        assert!(!result.affected());
    }
}

mod delete {
    use super::*;

    #[sqlx::test]
    async fn test_delete_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 1,
            channel_id: None,
        };
        seed_guilds(&pool, [&guild]).await;

        let repo = GuildRepository::new(pool.clone());
        let result = repo.delete(guild.id).await.expect("Successful query");
        assert_eq!(result.rows_affected, 1);

        let remaining = query_for(&pool, guild.id).await;
        assert!(remaining.is_none());
    }

    #[sqlx::test]
    async fn test_delete_success_when_no_match(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = GuildRepository::new(pool.clone());
        let result = repo.delete(0).await.expect("Successful query");
        assert!(!result.affected());
    }
}
