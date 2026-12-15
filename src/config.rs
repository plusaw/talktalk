use std::{env, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieSecure {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_path: PathBuf,
    pub public_url: String,
    pub seed_demo: bool,
    pub trust_proxy: bool,
    pub cookie_secure: CookieSecure,
    pub rate_limit_disabled: bool,
}

impl Config {
    pub fn from_env() -> Self {
        let port = env::var("PORT")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(3000);

        let database_path = env::var("DATABASE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data/talktalk.db"));

        let public_url = env::var("PUBLIC_URL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "https://talk.gigsourcehub.app".to_string());
        let public_url = public_url.trim_end_matches('/').to_string();

        let cookie_secure = match env::var("COOKIE_SECURE")
            .unwrap_or_else(|_| "auto".into())
            .to_ascii_lowercase()
            .as_str()
        {
            "true" | "1" | "always" => CookieSecure::Always,
            "false" | "0" | "never" => CookieSecure::Never,
            _ => CookieSecure::Auto,
        };

        Self {
            port,
            database_path,
            public_url,
            seed_demo: env_bool("SEED_DEMO", true),
            trust_proxy: env_bool("TRUST_PROXY", true),
            cookie_secure,
            rate_limit_disabled: env_bool("RATE_LIMIT_DISABLED", false),
        }
    }

    pub fn for_tests(path: PathBuf) -> Self {
        Self {
            port: 0,
            database_path: path,
            public_url: "http://127.0.0.1:3000".to_string(),
            seed_demo: true,
            trust_proxy: true,
            cookie_secure: CookieSecure::Never,
            rate_limit_disabled: false,
        }
    }
}

fn env_bool(key: &str, default: bool) -> bool {
    match env::var(key) {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
}
