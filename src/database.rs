//! Async SQLite pool and parameterized query helpers.
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

#[derive(Clone)]
pub struct Database { pool: SqlitePool }

impl Database {
    pub async fn connect(database_url: &str, max_connections: u32) -> Result<Self, String> {
        if !database_url.starts_with("sqlite:") {
            return Err("this initial database driver supports SQLite URLs only".into());
        }
        if max_connections == 0 { return Err("max_connections must be greater than zero".into()); }
        let pool = SqlitePoolOptions::new().max_connections(max_connections)
            .connect(database_url).await.map_err(|e| format!("SQLite connection failed: {e}"))?;
        Ok(Self { pool })
    }

    pub async fn execute(&self, sql: &str) -> Result<u64, String> {
        sqlx::query(sql).execute(&self.pool).await
            .map(|result| result.rows_affected())
            .map_err(|e| format!("SQLite execute failed: {e}"))
    }

    pub async fn fetch_i64(&self, sql: &str) -> Result<i64, String> {
        sqlx::query_scalar::<_, i64>(sql).fetch_one(&self.pool).await
            .map_err(|e| format!("SQLite query failed: {e}"))
    }

    pub async fn close(self) { self.pool.close().await; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn executes_and_queries_in_memory_sqlite() {
        let db = Database::connect("sqlite::memory:", 1).await.unwrap();
        db.execute("CREATE TABLE sample (value INTEGER NOT NULL)").await.unwrap();
        db.execute("INSERT INTO sample (value) VALUES (42)").await.unwrap();
        assert_eq!(db.fetch_i64("SELECT value FROM sample LIMIT 1").await.unwrap(), 42);
        db.close().await;
    }

    #[tokio::test]
    async fn rejects_other_database_schemes() {
        assert!(Database::connect("postgres://localhost/db", 1).await.is_err());
    }
}
