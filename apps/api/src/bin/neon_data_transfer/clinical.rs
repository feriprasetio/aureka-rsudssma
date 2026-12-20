//! The clinical path never reads auth.users, copies identities, or changes access.
//! The operator reviews all source tables in the frozen inventory, including
//! tables outside the transfer. A partial or stale inventory fails closed.
use super::{Column, Key, Result, error, table};
use serde::Deserialize;
use sqlx::PgConnection;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum Action {
    Copy,
    Reference,
    Nonclinical,
    Empty,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    schema: String,
    table: String,
    pub(super) action: Action,
    pub(super) rows: i64,
}

pub(super) type Plan = BTreeMap<Key, Entry>;

fn reserved(schema: &str, name: &str) -> bool {
    matches!(
        (schema, name),
        ("public", "User")
            | (
                "aureka_governance",
                "permissions" | "role_permissions" | "system_settings"
            )
            | (
                "aureka_system",
                "app_roles"
                    | "user_profiles"
                    | "user_room_assignments"
                    | "app_settings"
                    | "module_registry"
            )
            | ("aureka_patient_safety", "public_report_links")
            | (
                "aureka_private",
                "edge_rate_limit_windows" | "public_auth_rate_windows"
            )
    )
}

pub(super) fn parse(raw: &str, catalog: &BTreeMap<Key, Vec<Column>>) -> Result<Plan> {
    let entries: Vec<Entry> =
        serde_json::from_str(raw).map_err(|_| "invalid clinical inventory")?;
    let mut plan = Plan::new();
    for entry in entries {
        let key = (entry.schema.clone(), entry.table.clone());
        let cols = catalog
            .get(&key)
            .ok_or("unrecognized clinical inventory table")?;
        let must_copy = matches!(
            entry.schema.as_str(),
            "aureka_quality" | "aureka_patient_safety"
        ) && !reserved(&entry.schema, &entry.table)
            || (entry.schema == "aureka_private"
                && entry.table == "episode_diagnosis_read_projection");
        let carries_secret = cols.iter().any(|col| {
            matches!(
                col.name.to_ascii_lowercase().as_str(),
                "password"
                    | "passwordhash"
                    | "password_hash"
                    | "encrypted_password"
                    | "access_token"
                    | "refresh_token"
                    | "token"
                    | "api_key"
                    | "secret"
            )
        });
        if entry.rows < 0
            || (entry.action == Action::Empty && entry.rows != 0)
            || (entry.action == Action::Nonclinical && must_copy)
            || (matches!(entry.action, Action::Copy | Action::Reference)
                && (reserved(&key.0, &key.1) || carries_secret))
            || (entry.schema == "public"
                && entry.table == "master_rooms"
                && entry.action != Action::Reference)
            || plan.insert(key, entry).is_some()
        {
            return Err("unsafe or duplicate clinical inventory entry".into());
        }
    }
    if plan.len() != catalog.len()
        || !plan
            .values()
            .any(|e| e.action == Action::Copy && e.rows > 0)
    {
        return Err("incomplete or empty clinical inventory".into());
    }
    Ok(plan)
}

pub(super) async fn check_counts(
    source: &mut PgConnection,
    target: &mut PgConnection,
    plan: &Plan,
) -> Result<()> {
    for (k, entry) in plan {
        let name = table(k)?;
        // Never consider a filtered subset to be the whole source or destination.
        for connection in [&mut *source, &mut *target] {
            let filtered: bool =
                sqlx::query_scalar("SELECT row_security_active($1::text::regclass)")
                    .bind(&name)
                    .fetch_one(connection)
                    .await
                    .map_err(|_| error("clinical visibility"))?;
            if filtered {
                return Err(format!("filtered clinical inventory: {name}"));
            }
        }
        let count = format!("SELECT count(*) FROM {name}");
        let actual: i64 = sqlx::query_scalar(&count)
            .fetch_one(&mut *source)
            .await
            .map_err(|_| error("inventory count"))?;
        if actual != entry.rows {
            return Err(format!("source inventory changed: {name}"));
        }
        if entry.action != Action::Nonclinical {
            let current: i64 = sqlx::query_scalar(&count)
                .fetch_one(&mut *target)
                .await
                .map_err(|_| error("destination count"))?;
            if current > actual || (entry.action == Action::Reference && current != actual) {
                return Err(format!("destination inventory conflict: {name}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn clinical_inventory_is_exhaustive_and_excludes_credentials() {
        let tables = BTreeMap::from([
            (("aureka_quality".into(), "patient_index".into()), vec![]),
            (("public".into(), "User".into()), vec![]),
        ]);
        let patient =
            json!({"schema":"aureka_quality","table":"patient_index","action":"copy","rows":1});
        let account = json!({"schema":"public","table":"User","action":"nonclinical","rows":1});
        assert!(parse(&json!([patient, account]).to_string(), &tables).is_ok());
        for bad in [
            json!([patient]),
            json!([patient, account, account]),
            json!([account, account]),
        ] {
            assert!(parse(&bad.to_string(), &tables).is_err());
        }
        for (index, key, value) in [
            (0, "action", json!("nonclinical")),
            (0, "action", json!("empty")),
            (0, "rows", json!(-1)),
            (1, "action", json!("copy")),
            (1, "action", json!("reference")),
            (1, "extra", json!(1)),
        ] {
            let mut bad = json!([patient, account]);
            bad[index][key] = value;
            assert!(parse(&bad.to_string(), &tables).is_err())
        }
    }
}
