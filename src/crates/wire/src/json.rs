//! The value: what JSON can say, and nothing it cannot.

/// A JSON value. Every one, up to [`MAX_DEPTH`](crate::MAX_DEPTH) levels, prints as a text that
/// [`Json::parse`] reads back to the same value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    /// An integer, exact.
    Int(i128),
    /// Any other number, as written.
    Num(Number),
    Str(String),
    Arr(Vec<Json>),
    Obj(Object),
}

/// A number that is no [`Json::Int`], kept as text because binary floating
/// point would change it: one with a fraction or an exponent, one beyond 128
/// bits, or `-0`. [`Json::number`] makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number(String);

/// The members of an object, in the order they were set, each key once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Object(Vec<(String, Json)>);

impl Json {
    /// The number `text` writes; `None` when it is not a JSON number.
    pub fn number(text: &str) -> Option<Json> {
        (crate::read::number_len(text.as_bytes()) == Ok(text.len())).then(|| Json::of_number(text))
    }

    /// `text` is known to be a JSON number.
    pub(crate) fn of_number(text: &str) -> Json {
        match text.parse() {
            Ok(n) if text != "-0" => Json::Int(n),
            _ => Json::Num(Number(text.to_string())),
        }
    }

    /// The member `key` of an object.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.as_obj()?.get(key)
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let Json::Bool(b) = self { Some(*b) } else { None }
    }

    pub fn as_int(&self) -> Option<i128> {
        if let Json::Int(n) = self { Some(*n) } else { None }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }

    pub fn as_arr(&self) -> Option<&[Json]> {
        if let Json::Arr(items) = self { Some(items) } else { None }
    }

    pub fn as_obj(&self) -> Option<&Object> {
        if let Json::Obj(members) = self { Some(members) } else { None }
    }

    /// Neither an array nor an object.
    pub(crate) fn is_scalar(&self) -> bool {
        !matches!(self, Json::Arr(_) | Json::Obj(_))
    }
}

impl Number {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Object {
    pub fn new() -> Self {
        Object::default()
    }

    /// Set a member: a new key goes last, a known one keeps its place.
    pub fn set(mut self, key: impl Into<String>, value: impl Into<Json>) -> Self {
        let (key, value) = (key.into(), value.into());
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, old)) => *old = value,
            None => self.0.push((key, value)),
        }
        self
    }

    /// [`Object::set`] when there is a value; without one the member is absent, not `null`.
    pub fn set_opt(self, key: impl Into<String>, value: Option<impl Into<Json>>) -> Self {
        match value {
            Some(v) => self.set(key, v),
            None => self,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The members, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Json)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The reader has refused a key that comes twice.
    pub(crate) fn of_distinct(members: Vec<(String, Json)>) -> Self {
        Object(members)
    }
}

/// Members in the order they come, as [`Object::set`] takes them.
impl<K: Into<String>, V: Into<Json>> FromIterator<(K, V)> for Object {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(members: I) -> Self {
        members.into_iter().fold(Object::new(), |o, (key, value)| o.set(key, value))
    }
}

/// An array.
impl<T: Into<Json>> FromIterator<T> for Json {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Json::Arr(items.into_iter().map(Into::into).collect())
    }
}

impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(items: Vec<T>) -> Self {
        items.into_iter().collect()
    }
}

/// The one list a caller often keeps. Any other: `items.iter().collect()`.
impl From<&Vec<String>> for Json {
    fn from(items: &Vec<String>) -> Self {
        items.iter().collect()
    }
}

/// `null` for no value. [`Object::set_opt`] leaves the member out instead.
impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Json::Null, Into::into)
    }
}

impl From<Object> for Json {
    fn from(members: Object) -> Self {
        Json::Obj(members)
    }
}

impl From<bool> for Json {
    fn from(b: bool) -> Self {
        Json::Bool(b)
    }
}

impl From<&str> for Json {
    fn from(s: &str) -> Self {
        Json::Str(s.to_string())
    }
}

impl From<String> for Json {
    fn from(s: String) -> Self {
        Json::Str(s)
    }
}

impl From<&String> for Json {
    fn from(s: &String) -> Self {
        Json::Str(s.clone())
    }
}

macro_rules! from_integer {
    ($($int:ty),*) => {$(
        impl From<$int> for Json {
            fn from(n: $int) -> Self {
                Json::Int(n.into())
            }
        }
    )*};
}

from_integer!(i32, u32, i64, u64, i128);

impl From<usize> for Json {
    fn from(n: usize) -> Self {
        // No platform has a `usize` near 127 bits.
        Json::Int(n as i128)
    }
}
