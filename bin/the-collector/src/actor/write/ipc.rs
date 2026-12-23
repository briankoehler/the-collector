use crate::actor::Actor;
use serde::Serialize;
use std::fmt::Debug;
use std::sync::Arc;
use the_collector_ipc::r#pub::IpcPublisher;
use tracing::{debug, error, info};

pub struct IpcWriter<T: Serialize> {
    publisher: IpcPublisher<T>,
}

impl<T: Serialize> IpcWriter<T> {
    pub fn new(publisher: IpcPublisher<T>) -> Self {
        Self { publisher }
    }
}

impl<T: Debug + Clone + Serialize + Send + Sync + 'static> Actor for IpcWriter<T> {
    type Input = Arc<[T]>;
    type Output = ();

    #[tracing::instrument(skip(self))]
    async fn handle(&mut self, messages: Self::Input) -> anyhow::Result<()> {
        info!("Sending {} IPC messages", messages.len());
        for message in messages.iter() {
            debug!("Sending message: {message:?}");
            // One failure shouldn't stop the rest
            if let Err(e) = self.publisher.publish(message.clone()).await {
                error!("Failed to publish match query: {e:?}");
            }
        }
        Ok(())
    }
}
