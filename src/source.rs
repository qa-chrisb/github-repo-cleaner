use std::{fs, path::PathBuf};

use anyhow::{Context, Result, anyhow};
use reqwest::{Client, Url, header};
use serde::Deserialize;
use serde_json::json;
use time::OffsetDateTime;

use crate::model::{RepoOwner, Repository};

#[derive(Debug, Clone)]
pub struct SourceConfig {
	pub scope: RepoScope,
	pub input: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum RepoScope {
	Authenticated,
	User(String),
	Org(String),
}

pub struct RepositoryGateway {
	scope: RepoScope,
	data: DataSource,
}

enum DataSource {
	File(PathBuf),
	GitHub(GitHubClient),
}

impl RepositoryGateway {
	pub fn new(config: SourceConfig, token: Option<String>) -> Result<Self> {
		if config.input.is_none()
			&& matches!(config.scope, RepoScope::Authenticated)
			&& token.is_none()
		{
			return Err(anyhow!(
				"Authenticated scope requires a GitHub token. Provide --token or switch to --user/--org/--input"
			));
		}
		let data = if let Some(path) = config.input.clone() {
			DataSource::File(path)
		} else {
			DataSource::GitHub(GitHubClient::new(token)?)
		};
		Ok(Self {
			scope: config.scope,
			data,
		})
	}

	pub async fn fetch(&self) -> Result<Vec<Repository>> {
		match &self.data {
			DataSource::File(path) => load_from_file(path, &self.scope),
			DataSource::GitHub(client) => client.fetch(&self.scope).await,
		}
	}

	pub async fn delete(&self, repo: &Repository) -> Result<()> {
		match &self.data {
			DataSource::File(_) => Err(anyhow!(
				"Cannot delete repositories when using an input fixture. Re-run with --dry-run or remove --input."
			)),
			DataSource::GitHub(client) => client.delete(&repo.owner.login, &repo.name).await,
		}
	}

	pub async fn archive(&self, repo: &Repository) -> Result<()> {
		match &self.data {
			DataSource::File(_) => Err(anyhow!(
				"Cannot archive repositories when using an input fixture. Re-run with --dry-run or remove --input."
			)),
			DataSource::GitHub(client) => client.archive(&repo.owner.login, &repo.name).await,
		}
	}
}

fn load_from_file(path: &PathBuf, scope: &RepoScope) -> Result<Vec<Repository>> {
	let data = fs::read_to_string(path)
		.with_context(|| format!("Failed to read fixture {}", path.display()))?;
	let repos: Vec<GitHubRepo> = serde_json::from_str(&data)
		.with_context(|| format!("Fixture {} is not valid GitHub JSON", path.display()))?;
	Ok(repos
		.into_iter()
		.map(Repository::from)
		.filter(|repo| matches_scope(repo, scope))
		.collect())
}

fn matches_scope(repo: &Repository, scope: &RepoScope) -> bool {
	match scope {
		RepoScope::Authenticated => true,
		RepoScope::User(user) | RepoScope::Org(user) => repo.owner.login.eq_ignore_ascii_case(user),
	}
}

struct GitHubClient {
	http: Client,
	base: Url,
	token: Option<String>,
}

impl GitHubClient {
	fn new(token: Option<String>) -> Result<Self> {
		let http = Client::builder()
			.user_agent("github-repo-cleaner/0.1.0")
			.build()?;
		let base = Url::parse("https://api.github.com").expect("valid base URL");
		Ok(Self { http, base, token })
	}

	async fn fetch(&self, scope: &RepoScope) -> Result<Vec<Repository>> {
		let mut page = 1u32;
		let mut items = Vec::new();
		loop {
			let mut url = self.base.clone();
			match scope {
				RepoScope::Authenticated => url.set_path("/user/repos"),
				RepoScope::User(user) => url.set_path(&format!("/users/{user}/repos")),
				RepoScope::Org(org) => url.set_path(&format!("/orgs/{org}/repos")),
			}
			url.query_pairs_mut()
				.append_pair("per_page", "100")
				.append_pair("page", &page.to_string())
				.append_pair("sort", "updated")
				.append_pair("direction", "desc");

			let response = self
				.http
				.get(url)
				.headers(self.headers()?)
				.send()
				.await?
				.error_for_status()?;

			let page_items: Vec<GitHubRepo> = response.json().await?;
			let count = page_items.len();
			items.extend(page_items.into_iter().map(Repository::from));

			if count < 100 {
				break;
			}
			page += 1;
		}
		Ok(items)
	}

	async fn delete(&self, owner: &str, name: &str) -> Result<()> {
		let mut url = self.base.clone();
		url.set_path(&format!("/repos/{owner}/{name}"));
		self.http
			.delete(url)
			.headers(self.headers()?)
			.send()
			.await?
			.error_for_status()?;
		Ok(())
	}

	async fn archive(&self, owner: &str, name: &str) -> Result<()> {
		let mut url = self.base.clone();
		url.set_path(&format!("/repos/{owner}/{name}"));
		self.http
			.patch(url)
			.headers(self.headers()?)
			.json(&json!({ "archived": true }))
			.send()
			.await?
			.error_for_status()?;
		Ok(())
	}

	fn headers(&self) -> Result<header::HeaderMap> {
		let mut headers = header::HeaderMap::new();
		if let Some(token) = &self.token {
			headers.insert(
				header::AUTHORIZATION,
				header::HeaderValue::from_str(&format!("token {token}"))?,
			);
		}
		Ok(headers)
	}
}

#[derive(Debug, Deserialize)]
struct GitHubRepo {
	id: u64,
	name: String,
	full_name: String,
	private: bool,
	archived: bool,
	fork: bool,
	stargazers_count: u64,
	forks_count: u64,
	open_issues_count: u64,
	size: u64,
	#[serde(default)]
	is_template: bool,
	owner: GitHubOwner,
	visibility: Option<String>,
	language: Option<String>,
	default_branch: Option<String>,
	topics: Option<Vec<String>>,
	#[serde(default, deserialize_with = "option_rfc3339::deserialize")]
	pushed_at: Option<OffsetDateTime>,
	#[serde(with = "time::serde::rfc3339")]
	updated_at: OffsetDateTime,
	#[serde(with = "time::serde::rfc3339")]
	created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize)]
struct GitHubOwner {
	login: String,
	#[serde(rename = "type", default)]
	kind: Option<String>,
}

impl From<GitHubRepo> for Repository {
	fn from(repo: GitHubRepo) -> Self {
		Self {
			id: repo.id,
			name: repo.name,
			full_name: repo.full_name,
			private: repo.private,
			archived: repo.archived,
			fork: repo.fork,
			stargazers_count: repo.stargazers_count,
			forks_count: repo.forks_count,
			open_issues_count: repo.open_issues_count,
			size: repo.size,
			is_template: repo.is_template,
			owner: RepoOwner {
				login: repo.owner.login,
				kind: repo.owner.kind,
			},
			visibility: repo.visibility,
			language: repo.language,
			default_branch: repo.default_branch,
			topics: repo.topics,
			pushed_at: repo.pushed_at,
			updated_at: repo.updated_at,
			created_at: repo.created_at,
		}
	}
}

mod option_rfc3339 {
	use serde::{self, Deserialize, Deserializer};
	use time::{OffsetDateTime, format_description::well_known::Rfc3339};

	pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<OffsetDateTime>, D::Error>
	where
		D: Deserializer<'de>,
	{
		let raw = Option::<String>::deserialize(deserializer)?;
		raw.map(|value| OffsetDateTime::parse(&value, &Rfc3339).map_err(serde::de::Error::custom))
			.transpose()
	}
}
