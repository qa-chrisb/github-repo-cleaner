use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use tabled::Tabled;
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
	pub id: u64,
	pub name: String,
	pub full_name: String,
	pub private: bool,
	pub archived: bool,
	pub fork: bool,
	pub stargazers_count: u64,
	pub forks_count: u64,
	pub open_issues_count: u64,
	pub size: u64,
	#[serde(default)]
	pub is_template: bool,
	pub owner: RepoOwner,
	pub visibility: Option<String>,
	pub language: Option<String>,
	pub default_branch: Option<String>,
	pub topics: Option<Vec<String>>,
	pub pushed_at: Option<OffsetDateTime>,
	pub updated_at: OffsetDateTime,
	pub created_at: OffsetDateTime,
}

impl Repository {
	pub fn inactivity_days(&self, now: OffsetDateTime) -> i64 {
		let latest = self.pushed_at.unwrap_or(self.updated_at);
		let delta = now - latest;
		delta.whole_days().max(0)
	}

	pub fn visibility_label(&self) -> &str {
		self.visibility
			.as_deref()
			.unwrap_or(if self.private { "private" } else { "public" })
	}

	pub fn is_profile_repository(&self) -> bool {
		self.owner.login.eq_ignore_ascii_case(&self.name)
	}

	pub fn is_pristine_fork(&self, grace_days: u64) -> bool {
		if !self.fork {
			return false;
		}
		let pushed = self.pushed_at.unwrap_or(self.created_at);
		let delta = pushed - self.created_at;
		delta.whole_days() <= grace_days as i64
	}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoOwner {
	pub login: String,
	#[serde(rename = "type", default)]
	pub kind: Option<String>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, ValueEnum, Serialize, Deserialize, Tabled)]
pub enum SuggestedAction {
	#[tabled(rename = "keep")]
	Keep,
	#[tabled(rename = "archive")]
	Archive,
	#[tabled(rename = "delete")]
	Delete,
}

impl SuggestedAction {
	pub fn emoji(self) -> &'static str {
		match self {
			SuggestedAction::Keep => "✅",
			SuggestedAction::Archive => "📦",
			SuggestedAction::Delete => "🗑️",
		}
	}
}

#[derive(Debug, Clone, Tabled)]
pub struct ListRow {
	pub name: String,
	pub visibility: String,
	pub stars: u64,
	pub forks: u64,
	pub issues: u64,
	pub size_kb: u64,
	pub updated: String,
}

impl From<&Repository> for ListRow {
	fn from(repo: &Repository) -> Self {
		Self {
			name: repo.full_name.clone(),
			visibility: repo.visibility_label().to_string(),
			stars: repo.stargazers_count,
			forks: repo.forks_count,
			issues: repo.open_issues_count,
			size_kb: repo.size,
			updated: repo.updated_at.date().to_string(),
		}
	}
}

#[derive(Debug, Clone, Tabled)]
pub struct SuggestionRow {
	pub name: String,
	pub action: String,
	pub inactivity_days: i64,
	pub stars: u64,
	pub forks: u64,
	pub archived: bool,
}

impl SuggestionRow {
	pub fn new(repo: &Repository, action: SuggestedAction, inactivity_days: i64) -> Self {
		Self {
			name: repo.full_name.clone(),
			action: format!("{} {}", action.emoji(), action_label(action)),
			inactivity_days,
			stars: repo.stargazers_count,
			forks: repo.forks_count,
			archived: repo.archived,
		}
	}
}

const fn action_label(action: SuggestedAction) -> &'static str {
	match action {
		SuggestedAction::Keep => "keep",
		SuggestedAction::Archive => "archive",
		SuggestedAction::Delete => "delete",
	}
}
