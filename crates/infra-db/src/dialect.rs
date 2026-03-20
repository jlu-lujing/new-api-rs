#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseDialect {
    Sqlite,
    MySql,
    Postgres,
    Unknown,
}

impl DatabaseDialect {
    pub fn detect(dsn: &str) -> Self {
        let normalized = dsn.trim().to_ascii_lowercase();
        if normalized.starts_with("postgres://") || normalized.starts_with("postgresql://") {
            return DatabaseDialect::Postgres;
        }
        if normalized.contains("@tcp(") || normalized.starts_with("mysql://") {
            return DatabaseDialect::MySql;
        }
        if normalized.starts_with("sqlite://")
            || normalized.ends_with(".db")
            || normalized.contains("sqlite")
        {
            return DatabaseDialect::Sqlite;
        }
        DatabaseDialect::Unknown
    }

    pub fn is_sqlite(self) -> bool {
        matches!(self, DatabaseDialect::Sqlite)
    }

    pub fn is_networked(self) -> bool {
        matches!(self, DatabaseDialect::MySql | DatabaseDialect::Postgres)
    }
}

#[cfg(test)]
mod tests {
    use super::DatabaseDialect;

    #[test]
    fn detects_common_dsns() {
        assert_eq!(
            DatabaseDialect::detect("postgresql://user:pass@localhost:5432/db"),
            DatabaseDialect::Postgres
        );
        assert_eq!(
            DatabaseDialect::detect("root:123456@tcp(localhost:3306)/new-api"),
            DatabaseDialect::MySql
        );
        assert_eq!(
            DatabaseDialect::detect("sqlite://data/new-api.db"),
            DatabaseDialect::Sqlite
        );
    }
}
