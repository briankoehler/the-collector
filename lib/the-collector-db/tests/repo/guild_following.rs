use crate::util::{connect, seed_guild_followings, seed_guilds, seed_summoners};
use rstest::rstest;
use sqlx::pool::PoolOptions;
use sqlx::postgres::PgConnectOptions;
use sqlx::types::chrono::DateTime;
use sqlx::{Pool, Postgres};
use std::assert_matches;
use the_collector_db::error::Error;
use the_collector_db::model;
use the_collector_db::repo::guild_following::GuildFollowingRepository;

async fn query_for(
    pool: &Pool<Postgres>,
    guild_id: i64,
    puuid: impl AsRef<str>,
) -> Option<model::GuildFollowing> {
    sqlx::query_as!(
        model::GuildFollowing,
        "SELECT * FROM guild_following WHERE guild_id = $1 and puuid = $2",
        guild_id,
        puuid.as_ref()
    )
    .fetch_optional(pool)
    .await
    .expect("Successfully queries")
}

mod get_by_guild_id {
    use super::*;

    #[sqlx::test]
    async fn test_get_by_guild_id_success(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 123,
            channel_id: None,
        };
        let summoner1 = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let summoner2 = model::Summoner {
            puuid: "456def".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA2".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let mut guild_following = Vec::new();
        for summoner in [&summoner1, &summoner2] {
            guild_following.push(model::GuildFollowing {
                guild_id: guild.id,
                puuid: summoner.puuid.clone(),
            });
        }

        seed_guilds(&pool, [&guild]).await;
        seed_summoners(&pool, [&summoner1, &summoner2]).await;
        seed_guild_followings(&pool, &guild_following).await;

        let repo = GuildFollowingRepository::new(pool);
        let result = repo
            .get_by_guild_id(guild.id)
            .await
            .expect("Successful query");
        assert_eq!(result, guild_following);
    }

    #[sqlx::test]
    async fn test_get_by_guild_id_empty_when_no_matches(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;
        let repo = GuildFollowingRepository::new(pool);
        let result = repo.get_by_guild_id(0).await.expect("Successful query");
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
            id: 123,
            channel_id: None,
        };
        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let guild_following = model::GuildFollowing {
            guild_id: guild.id,
            puuid: summoner.puuid.clone(),
        };

        seed_guilds(&pool, [&guild]).await;
        seed_summoners(&pool, [&summoner]).await;

        let repo = GuildFollowingRepository::new(pool.clone());
        let result = repo.insert(&guild_following).await.expect("Query success");
        assert_eq!(result.rows_affected, 1);

        let found = query_for(&pool, guild.id, summoner.puuid).await;
        assert_eq!(found, Some(guild_following));
    }

    #[sqlx::test]
    async fn test_insert_fails_on_existing_follow(
        pool_options: PoolOptions<Postgres>,
        connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 123,
            channel_id: None,
        };
        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let guild_following = model::GuildFollowing {
            guild_id: guild.id,
            puuid: summoner.puuid.clone(),
        };

        seed_guilds(&pool, [&guild]).await;
        seed_summoners(&pool, [&summoner]).await;
        seed_guild_followings(&pool, [&guild_following]).await;

        let repo = GuildFollowingRepository::new(pool.clone());
        let result = repo.insert(&guild_following).await;
        assert_matches!(result, Err(Error::SqlxError(_)));
    }

    #[rstest]
    #[case::guild(false, true)]
    #[case::summoner(true, false)]
    #[case::neither(false, false)]
    #[sqlx::test]
    async fn test_insert_fails_on_invalid_id(
        #[case] seed_guild: bool,
        #[case] seed_summoner: bool,
        #[ignore] pool_options: PoolOptions<Postgres>,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 123,
            channel_id: None,
        };
        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let guild_following = model::GuildFollowing {
            guild_id: guild.id,
            puuid: summoner.puuid.clone(),
        };

        if seed_guild {
            seed_guilds(&pool, [&guild]).await;
        }
        if seed_summoner {
            seed_summoners(&pool, [&summoner]).await;
        }

        let repo = GuildFollowingRepository::new(pool);
        let result = repo.insert(&guild_following).await;
        assert_matches!(result, Err(Error::SqlxError(_)));
    }
}

mod delete {
    use super::*;

    #[rstest]
    #[case::match_found(true)]
    #[case::no_match_found(false)]
    #[sqlx::test]
    async fn test_delete_success(
        #[case] matching_record: bool,
        #[ignore] pool_options: PoolOptions<Postgres>,
        #[ignore] connect_options: PgConnectOptions,
    ) {
        let pool = connect(pool_options, connect_options).await;

        let guild = model::Guild {
            id: 123,
            channel_id: None,
        };
        let summoner = model::Summoner {
            puuid: "123abc".into(),
            game_name: "RandomSummoner".into(),
            tag: "NA1".into(),
            create_time: DateTime::UNIX_EPOCH,
        };
        let guild_following = model::GuildFollowing {
            guild_id: guild.id,
            puuid: summoner.puuid.clone(),
        };

        if matching_record {
            seed_guilds(&pool, [&guild]).await;
            seed_summoners(&pool, [&summoner]).await;
            seed_guild_followings(&pool, [&guild_following]).await;
        }

        let repo = GuildFollowingRepository::new(pool);
        let result = repo
            .delete(guild.id, &summoner.puuid)
            .await
            .expect("Successful query");
        let expected = match matching_record {
            true => 1,
            false => 0,
        };
        assert_eq!(result.rows_affected, expected);
    }
}
