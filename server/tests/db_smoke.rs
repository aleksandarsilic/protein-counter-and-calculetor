use protein_server::config::load_settings;
use protein_server::db;

#[tokio::test]
async fn sqlite_migrate_decode_and_foreign_keys() {
    let dir = std::env::temp_dir().join(format!("protein-db-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("test.db");

    std::env::remove_var("DATABASE_URL");
    std::env::set_var("DATABASE_PATH", path.to_string_lossy().to_string());
    let settings = load_settings();

    let database = db::open_database(&settings, "2026-01-01T00:00:00Z")
        .await
        .expect("open database");
    assert!(database.is_sqlite());

    let applied = database
        .query("SELECT name FROM schema_migrations ORDER BY name", &[])
        .await
        .expect("read migrations");
    let names: Vec<String> = applied.iter().filter_map(|r| r.as_string("name")).collect();
    assert_eq!(
        names,
        vec!["0001_base", "0002_users_device_name", "0003_plans"]
    );

    database
        .execute(
            "INSERT INTO users (id, full_name, email, password_hash, is_verified, created_at, device_name) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                "u1".into(),
                "Ada".into(),
                "ada@example.com".into(),
                "hash".into(),
                1i64.into(),
                "2026-01-01T00:00:00Z".into(),
                "phone".into(),
            ],
        )
        .await
        .expect("insert user");

    let rows = database
        .query(
            "SELECT id, full_name, is_verified, password_hash FROM users WHERE email = ?",
            &["ada@example.com".into()],
        )
        .await
        .expect("select user");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].as_string("full_name").as_deref(), Some("Ada"));
    assert_eq!(rows[0].as_bool("is_verified"), Some(true));
    assert_eq!(rows[0].as_i64("is_verified"), Some(1));

    let missing = database
        .query(
            "SELECT id FROM users WHERE email = ?",
            &["nobody@example.com".into()],
        )
        .await
        .expect("select missing");
    assert!(missing.is_empty());

    let bad = database
        .execute(
            "INSERT INTO sessions (id, user_id, token_hash, created_at, expires_at) \
             VALUES (?, ?, ?, ?, ?)",
            &[
                "s1".into(),
                "ghost".into(),
                "th".into(),
                "2026-01-01T00:00:00Z".into(),
                "2026-01-08T00:00:00Z".into(),
            ],
        )
        .await;
    assert!(bad.is_err(), "foreign key should be enforced");

    let mut writer = database.write().await.expect("begin");
    writer
        .execute(
            "UPDATE users SET full_name = ? WHERE id = ?",
            &["Ada L.".into(), "u1".into()],
        )
        .await
        .expect("update in tx");
    let locked = writer
        .select_for_update("SELECT full_name FROM users WHERE id = ?", &["u1".into()])
        .await
        .expect("select for update");
    assert_eq!(locked[0].as_string("full_name").as_deref(), Some("Ada L."));
    writer.commit().await.expect("commit");

    database.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
