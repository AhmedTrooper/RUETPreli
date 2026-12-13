use super::LOGS_PATH;
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, QueryBuilder};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum RequestType {
    Decide,
    Postgres,
    Redis,
    Nats,
    Storage,
    Webrtc,
    Auth,
    Ai,
    Health,
    Audit,
    Other,
}

const PREFIXES: &[(RequestType, &str)] = &[
    (RequestType::Decide, "/decide"),
    (RequestType::Postgres, "/api/v1/items"),
    (RequestType::Redis, "/api/v1/cache"),
    (RequestType::Redis, "/api/v1/streams"),
    (RequestType::Nats, "/api/v1/nats"),
    (RequestType::Storage, "/api/v1/storage"),
    (RequestType::Webrtc, "/api/v1/rtc"),
    (RequestType::Webrtc, "/ws/rtc"),
    (RequestType::Auth, "/api/v1/auth"),
    (RequestType::Ai, "/api/v1/ai"),
    (RequestType::Health, "/health"),
    (RequestType::Audit, LOGS_PATH),
];

impl RequestType {
    pub(super) fn apply(self, query: &mut QueryBuilder<Postgres>) {
        let other = self == Self::Other;
        let prefixes: Vec<_> = PREFIXES
            .iter()
            .filter(|(request_type, _)| other || *request_type == self)
            .map(|(_, prefix)| *prefix)
            .collect();

        query.push(if other {
            " AND NOT EXISTS "
        } else {
            " AND EXISTS "
        });
        query.push("(SELECT 1 FROM unnest(")
            .push_bind(prefixes)
            .push("::text[]) AS route(prefix) WHERE path = prefix OR starts_with(path, prefix || '/'))");
    }
}
