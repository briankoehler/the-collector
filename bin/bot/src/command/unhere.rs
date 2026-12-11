use anyhow::Context as _;

use crate::command::{CommandError, Data};

/// Unset the channel that notifications are sent to
#[poise::command(slash_command, guild_only)]
pub async fn unhere(ctx: poise::Context<'_, Data, CommandError>) -> Result<(), CommandError> {
    let guild_id = ctx.guild_id().context("Trying to get guild ID")?;

    ctx.data()
        .data_repo
        .guild_repo
        .update_channel(guild_id, None::<i64>)
        .await?;

    ctx.say("Unset the notification channel").await?;
    Ok(())
}
