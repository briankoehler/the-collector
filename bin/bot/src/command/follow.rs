use anyhow::Context as _;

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
        .db_handler
        .get_guild_follows(guild_id.into())
        .await?;
    if following
        .iter()
        .any(|following| following.puuid == account.puuid)
    {
        let message = format!("Already following {name}#{tag}.");
        ctx.reply(message).await?;
        return Ok(());
    }

    ctx.data()
        .db_handler
        .insert_summoner(account.clone())
        .await?;
    ctx.data()
        .db_handler
        .insert_guild_following(guild_id.into(), &account.puuid)
        .await?;

    // TODO: Use name from API to have correct casing
    let message = format!("Followed {name}#{tag}");
    ctx.reply(message).await?;
    Ok(())
}
