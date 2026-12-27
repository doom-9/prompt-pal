//! A saved prompt, in the format the Swift app reads and writes.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Fields are in alphabetical order, as the Swift app sorts the keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub content: String,
    #[serde(with = "seconds")]
    pub created_at: DateTime<Utc>,
    #[serde(serialize_with = "uppercase")]
    pub id: Uuid,
    pub is_pinned: bool,
    #[serde(
        default,
        with = "optional_seconds",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_used_at: Option<DateTime<Utc>>,
    pub title: String,
    #[serde(with = "seconds")]
    pub updated_at: DateTime<Utc>,
    pub use_count: i64,
}

impl Prompt {
    pub fn new(title: &str, content: &str, is_pinned: bool, now: DateTime<Utc>) -> Self {
        Self {
            content: content.to_owned(),
            created_at: now,
            id: Uuid::new_v4(),
            is_pinned,
            last_used_at: None,
            title: title.to_owned(),
            updated_at: now,
            use_count: 0,
        }
    }

    /// The title to show, never blank.
    pub fn display_title(&self) -> &str {
        match self.title.trim() {
            "" => "未命名 Prompt",
            title => title,
        }
    }

    /// The start of the content on one line, never blank.
    pub fn preview(&self) -> String {
        const LENGTH: usize = 200;
        let start: String = self.content.trim_start().chars().take(LENGTH).collect();
        let words: Vec<&str> = start.split_whitespace().collect();
        if words.is_empty() {
            "（空内容）".to_owned()
        } else {
            words.join(" ")
        }
    }
}

fn uppercase<S: serde::Serializer>(id: &Uuid, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&format_args!("{:X}", id.hyphenated()))
}

/// ISO 8601 in whole seconds: Swift's decoder rejects fractions of a second.
mod seconds {
    use chrono::{DateTime, SecondsFormat, Utc};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(
        date: &DateTime<Utc>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&date.to_rfc3339_opts(SecondsFormat::Secs, true))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<DateTime<Utc>, D::Error> {
        let text = String::deserialize(deserializer)?;
        let date = DateTime::parse_from_rfc3339(&text).map_err(D::Error::custom)?;
        Ok(date.to_utc())
    }
}

mod optional_seconds {
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Deserializer, Serializer};

    #[derive(Deserialize)]
    struct Seconds(#[serde(with = "super::seconds")] DateTime<Utc>);

    pub fn serialize<S: Serializer>(
        date: &Option<DateTime<Utc>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match date {
            Some(date) => super::seconds::serialize(date, serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        Ok(Option::<Seconds>::deserialize(deserializer)?.map(|date| date.0))
    }
}
