use crate::DbPools;

pub enum DbExecutor<'a> {
    Pool(&'a DbPools),
    Transaction(&'a str),
}

impl<'a> DbExecutor<'a> {
    pub fn as_pool(&self) -> Option<&'a DbPools> {
        match self {
            Self::Pool(pool) => Some(pool),
            Self::Transaction(_) => None,
        }
    }

    pub fn as_transaction(&self) -> Option<&'a str> {
        match self {
            Self::Transaction(id) => Some(id),
            Self::Pool(_) => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Pool(_) => "pool",
            Self::Transaction(_) => "transaction",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DatabaseDialect, DbPools};

    #[test]
    fn executor_reports_variant() {
        let pools = DbPools::new("sqlite://db".into(), None, DatabaseDialect::Sqlite);
        let exec = DbExecutor::Pool(&pools);
        assert_eq!(exec.label(), "pool");
        assert!(exec.as_pool().is_some());

        let tx = DbExecutor::Transaction("tx-1");
        assert_eq!(tx.label(), "transaction");
        assert_eq!(tx.as_transaction(), Some("tx-1"));
    }
}
