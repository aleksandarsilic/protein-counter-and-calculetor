//! Create the account that the store reviewers sign in with.
//!
//! Port of `server/scripts/seed_demo_user.py`.
//!
//! Both stores ask for a working account, because the app needs one to show
//! anything beyond the sign-up screen. This creates (or repairs) that account,
//! with the profile filled in so the reviewer lands straight on the dashboard
//! instead of the profile setup.
//!
//! Run it against the same environment the server uses, so it writes to the same
//! database:
//!
//!     cargo run --bin seed_demo_user
//!
//! Override the details with environment variables:
//!
//!     DEMO_EMAIL=review@example.com DEMO_PASSWORD=... DEMO_NAME="Demo User" \
//!         cargo run --bin seed_demo_user
//!
//! Delete the account from inside the app (Account -> Delete account) when the
//! review is over.

use protein_server::config::load_settings;
use protein_server::db::open_database;
use protein_server::security::{hash_password, iso, utc_now};
use protein_server::users::UserRepository;

const DEFAULT_EMAIL: &str = "demo@protein.app";
const DEFAULT_PASSWORD: &str = "ProteinDemo2026!";
const DEFAULT_NAME: &str = "Demo User";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let settings = load_settings();
    let email = std::env::var("DEMO_EMAIL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_EMAIL.to_string())
        .trim()
        .to_lowercase();
    let password = std::env::var("DEMO_PASSWORD")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_PASSWORD.to_string());
    let name = std::env::var("DEMO_NAME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_NAME.to_string());

    if !settings.is_production {
        println!(
            "Warning: this writes to the development database ({}).",
            settings.database_path
        );
    }

    let db = open_database(&settings, &iso(utc_now())).await?;
    let users = UserRepository::new(&db, &settings);
    let password_hash =
        hash_password(&password, &settings).map_err(|e| format!("could not hash password: {e}"))?;

    let user = match users.find_by_email(&email).await? {
        None => {
            let user = users
                .create(&name, &email, &password_hash, Some("demo"))
                .await?;
            users.mark_verified(&user.id).await?;
            println!("Created demo account {email}.");
            user
        }
        Some(existing) => {
            users
                .set_password_hash(&existing.id, &password_hash)
                .await?;
            users.mark_verified(&existing.id).await?;
            println!("Reset the demo account {email}.");
            existing
        }
    };

    // A filled profile keeps the reviewer out of the setup screens.
    users
        .update_profile(&user.id, Some(30), Some(75.0), Some(178.0))
        .await?;

    db.close().await;

    println!();
    println!("Review credentials");
    println!("------------------");
    println!("email:    {email}");
    println!("password: {password}");
    println!();
    println!("Delete this account from inside the app once the review is done.");
    Ok(())
}
