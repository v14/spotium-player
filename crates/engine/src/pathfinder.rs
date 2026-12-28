//! The queries Spotify's own apps read their pages with, on the playback
//! session's tokens. Each is known by a name and the hash of its text, and
//! Spotify can change or drop one without notice: callers do without.

use librespot_core::Session;
use serde_json::{Value, json};

use crate::api::{ApiClient, ApiError};

/// Asks one query. The answer still has to be checked for what was asked:
/// Spotify may answer a part of it and give errors for the rest.
pub async fn query(
    session: &Session,
    web: &ApiClient,
    operation: &str,
    hash: &str,
    variables: Value,
) -> Result<Value, ApiError> {
    let token = session
        .login5()
        .auth_token()
        .await
        .map_err(|_| unauthorized())?;
    let client_token = session
        .spclient()
        .client_token()
        .await
        .map_err(|_| unauthorized())?;
    let answer = web
        .partner_request(
            &token.access_token,
            &client_token,
            &body(operation, hash, variables),
        )
        .await
        .and_then(answered);
    match &answer {
        Ok(_) => log::debug!("Spotify query operation={operation} status=200"),
        Err(ApiError::Status { status, .. }) => {
            log::debug!("Spotify query operation={operation} status={status}");
        }
        Err(ApiError::RateLimited) => log::debug!("Spotify query operation={operation} status=429"),
        Err(_) => log::debug!("Spotify query operation={operation} without an answer"),
    }
    answer
}

pub fn body(operation: &str, hash: &str, variables: Value) -> Value {
    json!({
        "operationName": operation,
        "variables": variables,
        "extensions": {"persistedQuery": {"version": 1, "sha256Hash": hash}},
    })
}

/// Whether an answer holds errors.
pub fn has_errors(answer: &Value) -> bool {
    answer.get("errors").is_some_and(|errors| {
        !errors.is_null() && errors.as_array().is_none_or(|errors| !errors.is_empty())
    })
}

/// Errors without any data come with status 200 too.
fn answered(answer: Value) -> Result<Value, ApiError> {
    let empty = answer
        .get("data")
        .and_then(Value::as_object)
        .is_none_or(|data| data.values().all(Value::is_null));
    if empty && has_errors(&answer) {
        return Err(ApiError::Decode("Spotify could not answer this.".into()));
    }
    Ok(answer)
}

fn unauthorized() -> ApiError {
    ApiError::Network("Couldn't authorize the playback session. Try again.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_sent_by_name_and_hash() {
        assert_eq!(
            body("browseAll", "abc", json!({"uri": "x"})),
            json!({
                "operationName": "browseAll",
                "variables": {"uri": "x"},
                "extensions": {"persistedQuery": {"version": 1, "sha256Hash": "abc"}},
            })
        );
    }

    #[test]
    fn errors_alone_are_no_answer_but_a_part_of_one_is() {
        let errors = json!([{"message": "no"}]);
        assert!(answered(json!({"errors": errors})).is_err());
        assert!(answered(json!({"errors": errors, "data": null})).is_err());
        assert!(answered(json!({"errors": errors, "data": {"browse": null}})).is_err());
        assert!(answered(json!({"errors": errors, "data": {"browse": {}}})).is_ok());
        assert!(answered(json!({"errors": [], "data": {"browse": null}})).is_ok());
    }
}
