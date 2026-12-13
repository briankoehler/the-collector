use anyhow::Context as _;
use the_collector_db::model;

use crate::command::{CommandError, Data};

/// Subscribes the guild to the provided summoner
#[poise::command(slash_command, guild_only)]
pub async fn follow(
    ctx: poise::Context<'_, Data, CommandError>,
    #[description = "Summoner Name"] name: String,
    #[description = "Summoner Tag"] tag: String,
) -> Result<(), CommandError> {
    let guild_id = ctx.guild_id().context("Trying to get guild ID")?;

    // TODO: Check for puuid in database first
    let Some(account) = ctx
        .data()
        .riot_api
        .account_v1()
        .get_by_riot_id(riven::consts::RegionalRoute::AMERICAS, &name, &tag)
        .await?
    else {
        let message = format!("No summoner exists with name {name}#{tag}.");
        ctx.reply(message).await?;
        return Ok(());
    };

    // TODO: Refactor this to be more efficient and robust
    let following = ctx
        .data()
        .data_repo
        .guild_following_repo
        .get_by_guild_id(guild_id)
        .await?;
    if following
        .iter()
        .any(|following| following.puuid == account.puuid)
    {
        let message = format!("Already following {name}#{tag}.");
        ctx.reply(message).await?;
        return Ok(());
    }

    if let Some(follow_limit) = ctx.data().follow_limit {
        let limit_met =
            u64::try_from(following.len()).map_or(true, |len| len >= follow_limit.get());
        if limit_met {
            let message = format!("Follow limit already met: {follow_limit}");
            ctx.reply(message).await?;
            return Ok(());
        }
    }

    ctx.data()
        .data_repo
        .summoner_repo
        .insert(&model::Summoner {
            puuid: account.puuid.clone(),
            game_name: account.game_name.context("No game name found")?,
            tag: account.tag_line.context("No tag line found")?,
            create_time: chrono::Utc::now(),
        })
        .await?;
    ctx.data()
        .data_repo
        .guild_following_repo
        .insert(&model::GuildFollowing {
            guild_id: guild_id.into(),
            puuid: account.puuid,
        })
        .await?;

    // TODO: Use name from API to have correct casing
    let message = format!("Followed {name}#{tag}");
    ctx.reply(message).await?;
    Ok(())
}
