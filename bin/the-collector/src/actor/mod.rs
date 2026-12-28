use std::future::Future;
use tokio::sync::mpsc::error::SendError;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tracing::error;

pub mod fetch;
pub mod filter;
pub mod transform;
pub mod write;

type Sink<T> = Box<dyn FnMut(&T) -> bool + Send>;

enum Message<I, O> {
    Input(I),
    Subscribe(Sink<O>),
}

pub trait Actor: Send + Sized + 'static {
    type Input: Send + 'static;
    type Output: Clone + Send + 'static;

    fn handle(
        &mut self,
        input: Self::Input,
    ) -> impl Future<Output = anyhow::Result<Self::Output>> + Send;

    fn spawn(mut self) -> Handle<Self::Input, Self::Output> {
        let (tx, mut rx) = unbounded_channel();

        tokio::task::spawn(async move {
            let mut subscribers: Vec<Sink<Self::Output>> = Vec::new();

            while let Some(msg) = rx.recv().await {
                match msg {
                    Message::Subscribe(sink) => subscribers.push(sink),
                    Message::Input(input) => match self.handle(input).await {
                        Ok(out) => subscribers.retain_mut(|sink| sink(&out)),
                        Err(e) => error!("{}: {e:?}", std::any::type_name::<Self>()),
                    },
                }
            }
        });

        Handle { tx }
    }
}

pub struct Handle<I, O> {
    tx: UnboundedSender<Message<I, O>>,
}

impl<I, O> Clone for Handle<I, O> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
        }
    }
}

impl<I: Send + 'static, O: Clone + Send + 'static> Handle<I, O> {
    pub fn send(&self, input: I) -> Result<(), SendError<I>> {
        self.tx
            .send(Message::Input(input))
            .map_err(|SendError(msg)| match msg {
                Message::Input(input) => SendError(input),
                _ => unreachable!("Sent Input"),
            })
    }

    pub fn subscribe(
        &self,
        sink: impl FnMut(&O) -> bool + Send + 'static,
    ) -> Result<(), ActorStopped> {
        self.tx
            .send(Message::Subscribe(Box::new(sink)))
            .map_err(|_| ActorStopped)
    }

    pub fn pipe_to<I2, O2>(&self, next: &Handle<I2, O2>) -> Result<(), ActorStopped>
    where
        O: Into<I2>,
        I2: Send + 'static,
        O2: Send + 'static,
    {
        let tx = next.tx.clone();
        self.subscribe(move |out| tx.send(Message::Input(out.clone().into())).is_ok())
    }

    /// Like `pipe_to`, but sends each item of a list separately.
    pub fn pipe_each_to<T, I2, O2>(&self, next: &Handle<I2, O2>) -> Result<(), ActorStopped>
    where
        O: AsRef<[T]>,
        T: Clone + Into<I2> + 'static,
        I2: Send + 'static,
        O2: Send + 'static,
    {
        let tx = next.tx.clone();
        self.subscribe(move |items: &O| {
            items
                .as_ref()
                .iter()
                .all(|item| tx.send(Message::Input(item.clone().into())).is_ok())
        })
    }
}

#[derive(Debug)]
pub struct ActorStopped;

impl std::fmt::Display for ActorStopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("actor has stopped")
    }
}

impl std::error::Error for ActorStopped {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::marker::PhantomData;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::mpsc::UnboundedReceiver;

    /// Doubles its input. Fails on 0 and panic on 99.
    struct Doubler;

    impl Actor for Doubler {
        type Input = u32;
        type Output = u32;

        async fn handle(&mut self, input: Self::Input) -> anyhow::Result<Self::Output> {
            match input {
                0 => anyhow::bail!("Zero"),
                99 => panic!("Expected panic in test"),
                n => Ok(n * 2),
            }
        }
    }

    /// Outputs its input.
    struct Echo<T>(PhantomData<T>);

    impl<T: Clone + Send + 'static> Actor for Echo<T> {
        type Input = T;
        type Output = T;

        async fn handle(&mut self, input: T) -> anyhow::Result<T> {
            Ok(input)
        }
    }

    fn subscribe_channel<I, O>(handle: &Handle<I, O>) -> UnboundedReceiver<O>
    where
        I: Send + 'static,
        O: Clone + Send + 'static,
    {
        let (tx, rx) = unbounded_channel();
        handle
            .subscribe(move |out: &O| tx.send(out.clone()).is_ok())
            .unwrap();
        rx
    }

    /// Receive with a timeout so broken actors fail instead of hanging
    async fn next<T>(rx: &mut UnboundedReceiver<T>) -> Option<T> {
        tokio::time::timeout(std::time::Duration::from_secs(1), rx.recv())
            .await
            .expect("Timed out")
    }

    #[tokio::test]
    async fn test_every_subscriber_gets_outputs_in_order() {
        let actor = Doubler.spawn();
        let mut a = subscribe_channel(&actor);
        let mut b = subscribe_channel(&actor);

        actor.send(1).unwrap();
        actor.send(2).unwrap();

        for rx in [&mut a, &mut b] {
            assert_eq!(next(rx).await, Some(2));
            assert_eq!(next(rx).await, Some(4));
        }
    }

    #[tokio::test]
    async fn test_late_subscriber_misses_earlier_outputs() {
        let actor = Doubler.spawn();
        actor.send(1).unwrap();
        let mut rx = subscribe_channel(&actor);
        actor.send(2).unwrap();

        assert_eq!(next(&mut rx).await, Some(4));
    }

    #[tokio::test]
    async fn test_handle_error_does_not_stop_actor() {
        let actor = Doubler.spawn();
        let mut rx = subscribe_channel(&actor);

        actor.send(0).unwrap();
        actor.send(1).unwrap();

        assert_eq!(next(&mut rx).await, Some(2));
    }

    #[tokio::test]
    async fn test_dead_subscriber_is_removed() {
        let actor = Doubler.spawn();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        actor
            .subscribe(move |_| {
                counter.fetch_add(1, Ordering::SeqCst);
                false
            })
            .unwrap();
        let mut rx = subscribe_channel(&actor);

        actor.send(1).unwrap();
        actor.send(2).unwrap();
        next(&mut rx).await;
        next(&mut rx).await;

        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn pipe_to_converts_and_forwards() {
        let first = Doubler.spawn();
        let second = Echo::<u64>(PhantomData).spawn();
        let mut rx = subscribe_channel(&second);

        first.pipe_to(&second).unwrap();
        first.send(3).unwrap();

        assert_eq!(next(&mut rx).await, Some(6u64));
    }

    #[tokio::test]
    async fn drains_queue_then_stops_when_handles_drop() {
        let actor = Doubler.spawn();
        let mut rx = subscribe_channel(&actor);

        actor.send(1).unwrap();
        drop(actor);

        assert_eq!(next(&mut rx).await, Some(2));
        // None means the task exited and dropped its subscribers
        assert_eq!(next(&mut rx).await, None);
    }

    #[tokio::test]
    async fn stopped_actor_returns_errors() {
        let actor = Doubler.spawn();
        actor.send(99).unwrap();

        // Completes once the task has dropped its receiver
        tokio::time::timeout(std::time::Duration::from_secs(1), actor.tx.closed())
            .await
            .expect("Actor did not stop");

        assert_eq!(actor.send(1).unwrap_err().0, 1);
        assert!(actor.subscribe(|_| true).is_err());
    }

    #[test]
    fn clone_shares_the_inbox() {
        struct NotClone;

        let (tx, _rx) = unbounded_channel::<Message<NotClone, ()>>();
        let handle = Handle { tx };
        let clone = handle.clone();

        assert!(handle.tx.same_channel(&clone.tx));
    }

    #[tokio::test]
    async fn pipe_each_to_splits_and_converts_in_order() {
        let source = Echo::<Arc<[u32]>>(PhantomData).spawn();
        let target = Echo::<u64>(PhantomData).spawn();
        let mut rx = subscribe_channel(&target);

        source.pipe_each_to(&target).unwrap();
        source.send(vec![1, 2, 3].into()).unwrap();

        for expected in [1, 2, 3] {
            assert_eq!(next(&mut rx).await, Some(expected));
        }
    }

    #[tokio::test]
    async fn pipe_each_to_survives_empty_list() {
        let source = Echo::<Vec<u32>>(PhantomData).spawn();
        let target = Echo::<u32>(PhantomData).spawn();
        let mut rx = subscribe_channel(&target);

        source.pipe_each_to(&target).unwrap();
        source.send(vec![]).unwrap();
        source.send(vec![1]).unwrap();

        assert_eq!(next(&mut rx).await, Some(1));
    }

    #[tokio::test]
    async fn pipe_each_to_dead_target_does_not_stop_source() {
        let source = Echo::<Vec<u32>>(PhantomData).spawn();
        let (tx, target_rx) = unbounded_channel::<Message<u32, ()>>();
        drop(target_rx);

        source.pipe_each_to(&Handle { tx }).unwrap();
        let mut rx = subscribe_channel(&source);

        source.send(vec![1, 2]).unwrap();
        source.send(vec![3]).unwrap();

        assert_eq!(next(&mut rx).await, Some(vec![1, 2]));
        assert_eq!(next(&mut rx).await, Some(vec![3]));
    }
}
