use model_derive::New;

#[derive(New)]
#[new(derive(Hash))]
pub struct User {
    pub id: i64,
    pub name: String,
    #[new(skip)]
    pub create_time: u64,
}

fn has_defaults<T>()
where
    T: std::fmt::Debug
        + Clone
        + Eq
        + std::hash::Hash
        + serde::Serialize
        + serde::de::DeserializeOwned
        + for<'r> sqlx::FromRow<'r, sqlx::any::AnyRow>,
{
}

#[test]
fn generates_subset() {
    has_defaults::<NewUser>();
    let new = NewUser {
        id: 1,
        name: "a".into(),
    };
    let user = User {
        id: new.id,
        name: new.name.clone(),
        create_time: 0,
    };
    assert_eq!((user.id, user.name, user.create_time), (1, new.name, 0));
}

#[test]
fn compares_kept_fields_only() {
    let user = User {
        id: 1,
        name: "a".into(),
        create_time: 123,
    };
    let mut new = NewUser {
        id: 1,
        name: "a".into(),
    };
    assert!(user == new);
    assert!(new == user);

    new.name = "b".into();
    assert!(user != new);
    assert!(new != user);
}
