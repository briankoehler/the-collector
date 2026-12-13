mod about;
mod follow;
mod here;
mod leaderboard;
mod list;
mod stats;
mod unfollow;
mod unhere;

pub use about::about;
pub use follow::follow;
pub use here::here;
pub use leaderboard::leaderboard;
pub use list::list;
pub use stats::stats;

pub use unfollow::unfollow;
pub use unhere::unhere;

use the_collector_db::repo::guild::GuildRepository;
use the_collector_db::repo::guild_following::GuildFollowingRepository;
use the_collector_db::repo::r#match::MatchRepository;
use the_collector_db::repo::summoner::SummonerRepository;
use the_collector_db::repo::summoner_match::SummonerMatchRepository;

use chrono::TimeDelta;
use governor::clock::{Clock, DefaultClock};
use governor::DefaultKeyedRateLimiter;
use poise::serenity_prelude::UserId;
use poise::Context;
use riven::RiotApi;
use tokio::sync::Mutex;

use crate::ddragon::DataDragon;

use std::fmt;
use std::num::NonZeroU64;

pub(crate) type CommandError = Box<dyn std::error::Error + Send + Sync>;

pub(crate) struct DataRepository {
    pub summoner_repo: SummonerRepository,
    pub summoner_match_repo: SummonerMatchRepository,
    pub match_repo: MatchRepository,
    pub guild_repo: GuildRepository,
    pub guild_following_repo: GuildFollowingRepository,
}

pub(crate) struct Data {
    pub data_repo: DataRepository,
    pub riot_api: RiotApi,
    pub data_dragon: Mutex<DataDragon>,
    pub rate_limiter: Option<DefaultKeyedRateLimiter<UserId>>,
    pub follow_limit: Option<NonZeroU64>,
}

pub(crate) async fn check_rate_limit(
    ctx: Context<'_, Data, CommandError>,
) -> Result<bool, CommandError> {
    let Some(rate_limiter) = &ctx.data().rate_limiter else {
        return Ok(true);
    };

    if let Err(not_until) = rate_limiter.check_key(&ctx.author().id) {
        let wait = not_until.wait_time_from(DefaultClock::default().now());
        let reply = poise::CreateReply::default()
            .content(format!(
                "Rate limited. Try again in {:.1}s",
                wait.as_secs_f32()
            ))
            .ephemeral(true);
        ctx.send(reply).await?;
        return Ok(false);
    }
    Ok(true)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PrettyDuration(pub TimeDelta);

impl fmt::Display for PrettyDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SECONDS_PER_DAY: u64 = 86_400;
        const SECONDS_PER_HOUR: u64 = 3_600;
        const SECONDS_PER_MIN: u64 = 60;

        if self.0 < TimeDelta::zero() {
            write!(f, "-")?;
        }

        let mut rem_secs = self.0.num_seconds().unsigned_abs();

        let days = rem_secs / SECONDS_PER_DAY;
        rem_secs %= SECONDS_PER_DAY;

        let hours = rem_secs / SECONDS_PER_HOUR;
        rem_secs %= SECONDS_PER_HOUR;

        let minutes = rem_secs / SECONDS_PER_MIN;
        let seconds = rem_secs % 60;

        let mut written = false;

        for (value, unit) in [(days, "d"), (hours, "h"), (minutes, "m"), (seconds, "s")] {
            if value > 0 {
                if written {
                    write!(f, " ")?;
                }
                write!(f, "{value}{unit}")?;
                written = true;
            }
        }

        if !written {
            write!(f, "0s")?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(0, "0s")]
    #[case(1, "1s")]
    #[case(60, "1m")]
    #[case(61, "1m 1s")]
    #[case(3600, "1h")]
    #[case(3601, "1h 1s")]
    #[case(3660, "1h 1m")]
    #[case(3661, "1h 1m 1s")]
    #[case(86400, "1d")]
    #[case(86401, "1d 1s")]
    #[case(86460, "1d 1m")]
    #[case(86461, "1d 1m 1s")]
    #[case(90000, "1d 1h")]
    #[case(90001, "1d 1h 1s")]
    #[case(90060, "1d 1h 1m")]
    #[case(90061, "1d 1h 1m 1s")]
    #[case(-1, "-1s")]
    fn test_pretty_duration_display(
        #[case] total_seconds: i64,
        #[case] expected_display: &'static str,
    ) {
        let duration = PrettyDuration(TimeDelta::new(total_seconds, 0).expect("Valid time delta"));
        assert_eq!(format!("{duration}"), expected_display);
    }
}
