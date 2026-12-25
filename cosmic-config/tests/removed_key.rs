//! WMDE: a program that runs sees a removed key as one that starts after it does.

use cosmic_config::cosmic_config_derive::CosmicConfigEntry;
use cosmic_config::{Config, ConfigSet, CosmicConfigEntry};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, CosmicConfigEntry)]
#[version = 1]
struct Settings {
    size: u32,
    name: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 12,
            name: String::from("default"),
        }
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new(test: &str) -> Self {
        Self(std::env::temp_dir().join(format!("wmde-config-{test}-{}", std::process::id())))
    }

    fn config(&self) -> Config {
        Config::with_custom_path("fun.wmde.Test", Settings::VERSION, self.0.clone()).unwrap()
    }

    fn key(&self, key: &str) -> PathBuf {
        self.0.join("wmde/fun.wmde.Test/v1").join(key)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_removed_key_goes_back_to_the_default() {
    let dir = Dir::new("removed");
    let config = dir.config();
    config.set("size", 20_u32).unwrap();
    config.set("name", "mine").unwrap();
    let mut settings = Settings::get_entry(&config).unwrap();

    fs::remove_file(dir.key("size")).unwrap();
    let (errors, keys) = settings.update_keys(&config, &["size"]);

    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(keys, ["size"]);
    assert_eq!(settings.size, 12);
    assert_eq!(settings.name, "mine");
    assert_eq!(settings, Settings::get_entry(&config).unwrap());

    // The default was there already: nothing has changed.
    let (errors, keys) = settings.update_keys(&config, &["size"]);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(keys.is_empty());
}

#[test]
fn a_broken_key_keeps_the_value() {
    let dir = Dir::new("broken");
    let config = dir.config();
    config.set("size", 20_u32).unwrap();
    let mut settings = Settings::get_entry(&config).unwrap();

    fs::write(dir.key("size"), "not a number").unwrap();
    let (errors, keys) = settings.update_keys(&config, &["size"]);

    assert_eq!(errors.len(), 1);
    assert!(keys.is_empty());
    assert_eq!(settings.size, 20);
}
