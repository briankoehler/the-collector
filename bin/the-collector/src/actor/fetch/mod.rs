pub mod account;
pub mod match_data;
pub mod match_ids;
pub mod timeline;

#[cfg(test)]
pub mod test_util {
    use std::collections::VecDeque;
    use tokio::sync::Mutex;

    pub struct MockRiotApi<T> {
        pub returns: Mutex<VecDeque<Result<T, std::io::Error>>>,
    }

    impl<T> MockRiotApi<T> {
        pub fn new(returns: impl IntoIterator<Item = Result<T, std::io::Error>>) -> Self {
            Self {
                returns: Mutex::new(returns.into_iter().collect::<VecDeque<_>>()),
            }
        }
    }
}
