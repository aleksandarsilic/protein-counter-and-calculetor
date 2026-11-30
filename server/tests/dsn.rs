use protein_server::db::parse_mysql_url;

#[test]
fn a_full_url_is_read() {
    let target = parse_mysql_url("mysql://protein:s3cret@db:3307/protein").unwrap();
    assert_eq!(target.host, "db");
    assert_eq!(target.port, 3307);
    assert_eq!(target.user, "protein");
    assert_eq!(target.password, "s3cret");
    assert_eq!(target.database, "protein");
}

#[test]
fn the_port_defaults() {
    assert_eq!(
        parse_mysql_url("mysql://u:p@db/protein").unwrap().port,
        3306
    );
}

#[test]
fn a_non_mysql_scheme_is_rejected() {
    assert!(parse_mysql_url("postgres://u:p@db/protein").is_err());
}

#[test]
fn credentials_are_percent_decoded() {
    let target = parse_mysql_url("mysql://us%40er:p%3Ass%2Fword@db/protein").unwrap();
    assert_eq!(target.user, "us@er");
    assert_eq!(target.password, "p:ss/word");
}

#[test]
fn utf8mb4_is_the_default() {
    assert_eq!(
        parse_mysql_url("mysql://u:p@db/protein").unwrap().charset,
        "utf8mb4"
    );
}

#[test]
fn a_narrower_charset_is_refused() {
    let error = parse_mysql_url("mysql://u:p@db/protein?charset=latin1").unwrap_err();
    assert!(error.0.contains("utf8mb4"), "got: {}", error.0);
}

#[test]
fn a_url_that_cannot_work_is_rejected() {
    for url in [
        "",
        "   ",
        "postgres://u:p@db/protein",
        "mysql://u:p@db",
        "mysql://u:p@db/",
    ] {
        assert!(parse_mysql_url(url).is_err(), "should reject {url:?}");
    }
}

#[test]
fn an_unescaped_password_is_blamed_on_the_password() {
    let error = parse_mysql_url("mysql://protein:abc/def+ghi=@db:3306/protein").unwrap_err();
    let message = error.0.to_lowercase();
    assert!(message.contains("password"), "got: {}", error.0);
    assert!(message.contains("percent-encode"), "got: {}", error.0);
    assert!(message.contains("openssl rand -hex 32"), "got: {}", error.0);
}

#[test]
fn a_hex_password_survives_untouched() {
    let password = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    let target = parse_mysql_url(&format!("mysql://protein:{password}@db:3306/protein")).unwrap();
    assert_eq!(target.password, password);
    assert_eq!(target.host, "db");
    assert_eq!(target.database, "protein");
}

#[test]
fn a_unix_socket_can_be_named() {
    let target =
        parse_mysql_url("mysql://u:p@localhost/protein?unix_socket=/var/run/mysqld/mysqld.sock")
            .unwrap();
    assert_eq!(
        target.unix_socket.as_deref(),
        Some("/var/run/mysqld/mysqld.sock")
    );
}

#[test]
fn the_summary_never_contains_the_password() {
    let target = parse_mysql_url("mysql://protein:hunter2@db:3306/protein").unwrap();
    let summary = target.safe_summary();
    assert!(!summary.contains("hunter2"));
    assert!(summary.contains("db:3306"));
    assert!(summary.contains("protein"));
}
