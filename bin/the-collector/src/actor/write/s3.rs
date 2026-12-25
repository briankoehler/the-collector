use crate::actor::Actor;
use opendal::Operator;
use riven::models::match_v5::{Match, Timeline};
use serde::Serialize;
use std::{marker::PhantomData, sync::Arc};

pub trait S3Pathable {
    fn prefix(&self) -> &'static str;
    fn id(&self) -> &str;
}

impl S3Pathable for Match {
    fn prefix(&self) -> &'static str {
        "match"
    }

    fn id(&self) -> &str {
        &self.metadata.match_id
    }
}

impl S3Pathable for Timeline {
    fn prefix(&self) -> &'static str {
        "timeline"
    }

    fn id(&self) -> &str {
        &self.metadata.match_id
    }
}

pub struct S3JsonWriter<T: S3Pathable> {
    operator: Operator,
    _marker: PhantomData<T>,
}

impl<T: S3Pathable> S3JsonWriter<T> {
    pub fn new(operator: Operator) -> Self {
        Self {
            operator,
            _marker: PhantomData,
        }
    }
}

impl<T> Actor for S3JsonWriter<T>
where
    T: S3Pathable + Serialize + Send + Sync + 'static,
{
    type Input = Arc<T>;
    type Output = String;

    async fn handle(&mut self, input: Self::Input) -> anyhow::Result<Self::Output> {
        let json = serde_json::to_string(&input)?;
        let path = format!("{}/{}.json", input.prefix(), input.id());
        self.operator
            .write_with(&path, json)
            .content_type("application/json")
            .await?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendal::services::Memory;
    use rstest::{fixture, rstest};
    use serde::ser::{Error, SerializeStruct};
    use serde::Serializer;

    #[derive(Clone)]
    struct TestData {
        id: String,
        extra: String,
        fail_serialization: bool,
    }

    impl S3Pathable for TestData {
        fn prefix(&self) -> &'static str {
            "foobar"
        }

        fn id(&self) -> &str {
            &self.id
        }
    }

    impl Serialize for TestData {
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            if self.fail_serialization {
                return Err(S::Error::custom("Expected failure"));
            }

            let mut state = serializer.serialize_struct("TestData", 3)?;
            state.serialize_field("id", &self.id)?;
            state.serialize_field("extra", &self.extra)?;
            state.serialize_field("fail_serializatioz", &self.fail_serialization)?;
            state.end()
        }
    }

    #[fixture]
    fn operator_and_writer<T: S3Pathable>() -> (Operator, S3JsonWriter<T>) {
        let operator = Operator::new(Memory::default()).expect("Memory operator builds");
        let writer = S3JsonWriter::new(operator.clone());
        (operator, writer)
    }

    #[rstest]
    #[tokio::test]
    async fn test_handle_read_back(
        #[from(operator_and_writer)] (operator, mut writer): (Operator, S3JsonWriter<TestData>),
    ) {
        let test_data = TestData {
            id: "abcedf123".into(),
            extra: "Some extra data".into(),
            fail_serialization: false,
        };
        writer
            .handle(test_data.clone().into())
            .await
            .expect("Writes to memory");

        let path = format!("{}/{}.json", test_data.prefix(), test_data.id());
        let stored = operator.read(&path).await.expect("Is found");
        assert_eq!(
            serde_json::to_string(&test_data).unwrap().into_bytes(),
            stored.to_bytes()
        );
    }

    #[rstest]
    #[tokio::test]
    async fn test_handle_content_type(
        #[from(operator_and_writer)] (operator, mut writer): (Operator, S3JsonWriter<TestData>),
    ) {
        let test_data = TestData {
            id: "abcedf123".into(),
            extra: "Some extra data".into(),
            fail_serialization: false,
        };
        writer
            .handle(test_data.clone().into())
            .await
            .expect("Writes to memory");

        let path = format!("{}/{}.json", test_data.prefix(), test_data.id());
        let stat = operator.stat(&path).await.expect("Is found");
        assert_eq!(stat.content_type(), Some("application/json"));
    }

    #[rstest]
    #[tokio::test]
    async fn test_handle_serialization_error(
        #[from(operator_and_writer)] (_operator, mut writer): (Operator, S3JsonWriter<TestData>),
    ) {
        let test_data = TestData {
            id: "abcdef123".into(),
            extra: "Some extra data".into(),
            fail_serialization: true,
        };
        let result = writer.handle(test_data.clone().into()).await;
        assert!(result.is_err());
    }
}
