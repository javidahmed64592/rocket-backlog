//! Reading requests, with errors that say what is wrong with them.

use rocket::data::{Data, FromData, Outcome, ToByteUnit};
use rocket::http::Status;
use rocket::request::Request;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use crate::error::{ApiError, remember};

/// The largest request. Imports are the only ones that come near it.
pub const MAX_MEBIBYTES: u32 = 16;

/// The JSON body of a request.
///
/// It must be sent as `application/json`. Browsers don't let other websites do that, so they
/// can't change anything here even when someone is logged in.
pub struct Body<T>(pub T);

#[rocket::async_trait]
impl<'r, T: DeserializeOwned> FromData<'r> for Body<T> {
    type Error = ApiError;

    async fn from_data(req: &'r Request<'_>, data: Data<'r>) -> Outcome<'r, Self> {
        match read(req, data).await {
            Ok(value) => Outcome::Success(Self(value)),
            Err(e) => Outcome::Error((e.status, remember(req, e))),
        }
    }
}

/// Reads and parses the body.
async fn read<T: DeserializeOwned>(req: &Request<'_>, data: Data<'_>) -> Result<T, ApiError> {
    if !req.content_type().is_some_and(|content| content.is_json()) {
        return Err(ApiError::new(
            Status::UnsupportedMediaType,
            "Send the request as application/json",
        ));
    }
    let text = data.open(MAX_MEBIBYTES.mebibytes()).into_string().await?;
    if !text.is_complete() {
        return Err(ApiError::new(
            Status::PayloadTooLarge,
            format!("The request is larger than {MAX_MEBIBYTES} MiB"),
        ));
    }
    serde_json::from_str(&text).map_err(|e| ApiError::invalid(format!("Invalid request: {e}")))
}

/// A list of names, or a text with commas between them.
///
/// The tools of pi-mcp-server can't send lists.
#[derive(Debug, Clone)]
pub struct Names(pub Vec<String>);

impl<'de> Deserialize<'de> for Names {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged, expecting = "expected a list, or a text with commas")]
        enum Input {
            List(Vec<String>),
            Text(String),
        }

        let names = match Input::deserialize(deserializer)? {
            Input::List(names) => names,
            Input::Text(text) => text.split(',').map(String::from).collect(),
        };
        let mut unique: Vec<String> = Vec::new();
        for name in names {
            let name = name.trim();
            if !name.is_empty() && !unique.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                unique.push(name.to_string());
            }
        }
        Ok(Self(unique))
    }
}

/// A list of issue IDs, or a text with commas between them.
#[derive(Debug, Clone)]
pub struct Ids(pub Vec<i64>);

impl<'de> Deserialize<'de> for Ids {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(
            untagged,
            expecting = "expected a list of issue IDs, or a text with commas"
        )]
        enum Input {
            List(Vec<i64>),
            One(i64),
            Text(String),
        }

        let mut ids = match Input::deserialize(deserializer)? {
            Input::List(ids) => ids,
            Input::One(id) => vec![id],
            Input::Text(text) => text
                .split(',')
                .map(|id| id.trim().trim_start_matches('#'))
                .filter(|id| !id.is_empty())
                .map(|id| {
                    id.parse().map_err(|_| {
                        serde::de::Error::custom(format!("'{id}' isn't the ID of an issue"))
                    })
                })
                .collect::<Result<_, _>>()?,
        };
        ids.sort_unstable();
        ids.dedup();
        Ok(Self(ids))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lists can be sent as JSON or with commas, and lose duplicates.
    #[test]
    fn lists_can_be_texts() {
        for json in [r#"["a", "B", "b", ""]"#, r#""a, B,b,""#] {
            assert_eq!(serde_json::from_str::<Names>(json).unwrap().0, ["a", "B"]);
        }
        for json in ["[2, 1, 2]", r##""#2, 1""##] {
            assert_eq!(serde_json::from_str::<Ids>(json).unwrap().0, [1, 2]);
        }
        assert_eq!(serde_json::from_str::<Ids>("7").unwrap().0, [7]);
        assert!(serde_json::from_str::<Ids>(r#""one""#).is_err());
    }
}
