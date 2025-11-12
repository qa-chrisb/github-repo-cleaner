use std::{
	fs,
	path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
	#[serde(default)]
	pub rules: Rules,
}

fn from_path(path: &Path) -> Result<Config> {
	let data = fs::read_to_string(path)
		.with_context(|| format!("Failed to read config file at {}", path.display()))?;
	let mut config: Config = toml::from_str(&data)
		.with_context(|| format!("Failed to parse {} as TOML", path.display()))?;
	config.rules.validate()?;
	Ok(config)
}

#[derive(Debug, Clone)]
pub struct ConfigHandle {
	pub data: Config,
	path: PathBuf,
}

impl ConfigHandle {
	pub fn load(explicit: Option<PathBuf>) -> Result<Self> {
		let path = explicit.unwrap_or_else(default_config_path);
		if path.exists() {
			let config = from_path(&path)?;
			Ok(Self { data: config, path })
		} else {
			Ok(Self {
				data: Config::default(),
				path,
			})
		}
	}

	pub fn save(&self) -> Result<()> {
		if let Some(parent) = self.path.parent() {
			if !parent.exists() {
				fs::create_dir_all(parent).with_context(|| {
					format!("Failed to create config directory {}", parent.display())
				})?;
			}
		}
		let payload = toml::to_string_pretty(&self.data)?;
		fs::write(&self.path, payload)
			.with_context(|| format!("Failed to write config file at {}", self.path.display()))
	}

	pub fn config(&self) -> &Config {
		&self.data
	}

	pub fn add_protected_repository(&mut self, full_name: &str) -> bool {
		let normalised = full_name.to_ascii_lowercase();
		let set = &mut self.data.rules.protected_repositories;
		if set.iter().any(|entry| entry == &normalised) {
			false
		} else {
			set.push(normalised);
			true
		}
	}

	pub fn path(&self) -> &Path {
		&self.path
	}
}

fn default_config_path() -> PathBuf {
	if Path::new("config.toml").exists() {
		return PathBuf::from("config.toml");
	}
	ProjectDirs::from("dev", "github-repo-cleaner", "github-repo-cleaner")
		.map(|dirs| dirs.config_dir().join("config.toml"))
		.unwrap_or_else(|| PathBuf::from("config.toml"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rules {
	#[serde(default = "default_archive_after_days")]
	pub archive_after_days: u64,
	#[serde(default = "default_delete_after_days")]
	pub delete_after_days: u64,
	#[serde(default = "default_min_stars_to_keep")]
	pub min_stars_to_keep: u64,
	#[serde(default = "default_min_forks_to_keep")]
	pub min_forks_to_keep: u64,
	#[serde(default)]
	pub protected_repositories: Vec<String>,
	#[serde(default = "default_protect_profile_repository")]
	pub protect_profile_repository: bool,
	#[serde(default = "default_protect_templates")]
	pub protect_templates: bool,
	#[serde(default = "default_delete_pristine_forks")]
	pub delete_pristine_forks: bool,
	#[serde(default = "default_pristine_fork_grace_days")]
	pub pristine_fork_grace_days: u64,
}

impl Rules {
	pub fn validate(&mut self) -> Result<()> {
		if self.delete_after_days < self.archive_after_days {
			self.delete_after_days = self.archive_after_days.max(self.delete_after_days);
		}
		self.protected_repositories
			.iter_mut()
			.for_each(|entry| *entry = entry.to_ascii_lowercase());
		Ok(())
	}
}

impl Default for Rules {
	fn default() -> Self {
		Self {
			archive_after_days: default_archive_after_days(),
			delete_after_days: default_delete_after_days(),
			min_stars_to_keep: default_min_stars_to_keep(),
			min_forks_to_keep: default_min_forks_to_keep(),
			protected_repositories: Vec::new(),
			protect_profile_repository: default_protect_profile_repository(),
			protect_templates: default_protect_templates(),
			delete_pristine_forks: default_delete_pristine_forks(),
			pristine_fork_grace_days: default_pristine_fork_grace_days(),
		}
	}
}

const fn default_archive_after_days() -> u64 {
	180
}
const fn default_delete_after_days() -> u64 {
	365
}
const fn default_min_stars_to_keep() -> u64 {
	5
}
const fn default_min_forks_to_keep() -> u64 {
	1
}

const fn default_protect_profile_repository() -> bool {
	true
}

const fn default_protect_templates() -> bool {
	true
}

const fn default_delete_pristine_forks() -> bool {
	true
}

const fn default_pristine_fork_grace_days() -> u64 {
	2
}
