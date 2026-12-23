use crate::actor::Actor;
use anyhow::Context;
use circular_queue::CircularQueue;
use std::sync::Arc;
use the_collector_db::repo::r#match::MatchRepository;
use tracing::debug;

const CACHE_SIZE: usize = 100;

/// Filter out match IDs that are already cached or in the database.
#[derive(Debug)]
pub struct NewMatchIdsFilter {
    match_repo: MatchRepository,
    // TODO: Consider removing the cache
    cache: CircularQueue<String>,
}

impl NewMatchIdsFilter {
    pub fn new(match_repo: MatchRepository) -> Self {
        Self {
            match_repo,
            cache: CircularQueue::with_capacity(CACHE_SIZE),
        }
    }
}

impl Actor for NewMatchIdsFilter {
    type Input = Arc<[String]>;
    type Output = Arc<[String]>;

    #[tracing::instrument(skip(self))]
    async fn handle(&mut self, data: Arc<[String]>) -> anyhow::Result<Arc<[String]>> {
        let matches = self
            .match_repo
            .get_by_ids(&data)
            .await
            .context("Error getting existing match entries")?;
        debug!(
            "Found {} of {} matches already in database",
            matches.len(),
            data.len()
        );
        let db_matches: Vec<String> = matches.into_iter().map(|m| m.id).collect();

        let new_ids: Arc<[String]> = data
            .iter()
            .filter(|id| !self.cache.iter().any(|cached| cached == *id))
            .filter(|id| !db_matches.contains(id))
            .cloned()
            .collect();

        for id in new_ids.iter() {
            self.cache.push(id.clone());
        }

        Ok(new_ids)
    }
}
