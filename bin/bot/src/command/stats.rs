use crate::command::{check_rate_limit, CommandError, Data, PrettyDuration};
use anyhow::Context;
use chrono::TimeDelta;
use indoc::formatdoc;
use poise::CreateReply;
use the_collector_db::model::SummonerAggregateStats;

/// Display statistics of the provided summoner
#[poise::command(slash_command, guild_only, check = "check_rate_limit")]
pub async fn stats(
    ctx: poise::Context<'_, Data, CommandError>,
    #[description = "Summoner Name"] name: String,
    #[description = "Summoner Tag"] tag: String,
    #[description = "Share to channel; defaults false"] share: Option<bool>,
) -> Result<(), CommandError> {
    let share = share.unwrap_or(false);
    let ephemeral = !share;

    if ephemeral {
        ctx.defer_ephemeral().await?;
    } else {
        ctx.defer().await?;
    }

    let stats_data = &ctx
        .data()
        .data_repo
        .summoner_repo
        .get_stats(&name, &tag)
        .await?
        .with_context(|| format!("No data for **{name}#{tag}** found."))?;

    let message = create_message(stats_data)?;
    let reply = CreateReply::default().content(message).ephemeral(ephemeral);
    ctx.send(reply).await?;
    Ok(())
}

fn create_message(data: &SummonerAggregateStats) -> anyhow::Result<String> {
    let total_playtime = PrettyDuration(
        TimeDelta::try_milliseconds(data.total_duration)
            .context("Failed to parse total playtime")?,
    );
    let total_time_dead = PrettyDuration(
        TimeDelta::try_seconds(data.total_time_dead).context("Failed to parse total time dead")?,
    );

    Ok(formatdoc! {"
        **{game_name}#{tag_line} Stats**
 
        **Total Matches:** {matches}
        **Total Playtime:** {playtime}
        **Total Time Spent Dead:** {total_dead}

        **Total Kills:** {kills}
        **Total Deaths:** {deaths}
        **Total Assists:** {assists}

        **Minutes per Death:** {death_rate:.2}
        **Percentage Time Spend Dead:** {dead_percent:.2}%

        *Data starting at {initial_date}*
        ",
        game_name = data.game_name,
        tag_line = data.tag,
        matches = data.num_matches,
        playtime = total_playtime,
        total_dead = total_time_dead,
        kills = data.kills,
        deaths = data.deaths,
        assists = data.assists,
        death_rate = total_playtime.0.num_minutes() as f64 / data.deaths as f64,
        dead_percent = (total_time_dead.0.as_seconds_f64() / total_playtime.0.as_seconds_f64()) * 100.0,
        initial_date = data.summoner_create_time.format("%Y-%m-%d %H:%M UTC"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;
    use the_collector_db::model::SummonerAggregateStats;

    #[test]
    fn test_create_message() {
        let input_data = SummonerAggregateStats {
            game_name: String::from("riot"),
            tag: String::from("games"),
            num_matches: 200,
            kills: 900,
            deaths: 560,
            assists: 1300,
            total_duration: 15000000,
            total_time_dead: 5000,
            summoner_create_time: DateTime::UNIX_EPOCH,
        };

        let message = create_message(&input_data).expect("Successful message creation");
        let mut lines = message.lines();
        assert_eq!(lines.next().unwrap(), "**riot#games Stats**");
        assert!(lines.next().unwrap().is_empty());
        assert_eq!(lines.next().unwrap(), "**Total Matches:** 200");
        assert_eq!(lines.next().unwrap(), "**Total Playtime:** 4h 10m");
        assert_eq!(
            lines.next().unwrap(),
            "**Total Time Spent Dead:** 1h 23m 20s"
        );
        assert!(lines.next().unwrap().is_empty());
        assert_eq!(lines.next().unwrap(), "**Total Kills:** 900");
        assert_eq!(lines.next().unwrap(), "**Total Deaths:** 560");
        assert_eq!(lines.next().unwrap(), "**Total Assists:** 1300");
        assert_eq!(lines.next().unwrap(), "");
        assert_eq!(lines.next().unwrap(), "**Minutes per Death:** 0.45");
        assert_eq!(
            lines.next().unwrap(),
            "**Percentage Time Spend Dead:** 33.33%"
        );
        assert!(lines.next().unwrap().is_empty());
        assert_eq!(
            lines.next().unwrap(),
            "*Data starting at 1970-01-01 00:00 UTC*"
        );
        assert!(lines.next().is_none());
    }
}
