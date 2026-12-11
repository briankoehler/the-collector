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

use riven::RiotApi;
use tokio::sync::Mutex;

use crate::ddragon::DataDragon;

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
}
