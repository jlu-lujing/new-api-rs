use infra_db::{DbExecutor, DbPools, QueryKey};
use serde::{Serialize, de::DeserializeOwned};

pub fn executor(pools: &DbPools) -> DbExecutor<'_> {
    DbExecutor::Pool(pools)
}

pub fn load_rows<T: DeserializeOwned>(pools: &DbPools, key: QueryKey) -> Result<Vec<T>, String> {
    executor(pools).query_rows_as_for(key)
}

pub fn mutate_rows<T, R, F>(pools: &DbPools, key: QueryKey, f: F) -> Result<R, String>
where
    T: DeserializeOwned + Serialize,
    F: FnOnce(&mut Vec<T>) -> Result<R, String>,
{
    executor(pools).mutate_rows_as_for(key, f)
}

pub fn replace_rows<T: Serialize>(
    pools: &DbPools,
    key: QueryKey,
    rows: Vec<T>,
) -> Result<(), String> {
    executor(pools).replace_rows_as_for(key, rows)
}

#[cfg(test)]
mod tests {
    use super::{executor, load_rows, mutate_rows, replace_rows};
    use infra_db::{DbPools, InMemoryQueryStore, QueryKey};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[test]
    fn db_support_loads_and_replaces_rows() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows("admin.test", vec![json!({"id": 1})]),
        );
        let key = QueryKey::new("admin.test");
        let loaded = load_rows::<BTreeMap<String, Value>>(&pools, key).unwrap();
        assert_eq!(loaded[0]["id"], 1);

        mutate_rows::<BTreeMap<String, Value>, _, _>(&pools, key, |rows| {
            rows.clear();
            rows.push(BTreeMap::from([("id".to_string(), Value::from(2))]));
            Ok(())
        })
        .unwrap();
        let replaced = load_rows::<BTreeMap<String, Value>>(&pools, key).unwrap();
        assert_eq!(replaced[0]["id"], 2);
        assert_eq!(executor(&pools).label(), "pool");
    }

    #[test]
    fn db_support_mutates_rows() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows("admin.test", vec![json!({"id": 1})]),
        );
        let key = QueryKey::new("admin.test");
        let new_id = mutate_rows::<BTreeMap<String, Value>, _, _>(&pools, key, |rows| {
            rows.push(BTreeMap::from([("id".to_string(), Value::from(2))]));
            Ok(2)
        })
        .unwrap();
        assert_eq!(new_id, 2);
        let loaded = load_rows::<BTreeMap<String, Value>>(&pools, key).unwrap();
        assert_eq!(loaded.len(), 2);
    }

    #[test]
    fn db_support_replaces_rows() {
        let pools = DbPools::default().with_query_store(
            InMemoryQueryStore::default().with_rows("admin.test", vec![json!({"id": 1})]),
        );
        let key = QueryKey::new("admin.test");
        replace_rows(
            &pools,
            key,
            vec![BTreeMap::from([("id".to_string(), Value::from(3))])],
        )
        .unwrap();
        let loaded = load_rows::<BTreeMap<String, Value>>(&pools, key).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0]["id"], 3);
    }
}
