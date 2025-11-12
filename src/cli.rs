use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::{
	model::SuggestedAction,
	source::{RepoScope, SourceConfig},
};

#[derive(Debug, Parser)]
#[command(
	name = "repo-clean",
	version,
	about = "Clean up disposable GitHub repositories with confidence."
)]
pub struct Cli {
	/// Personal access token; defaults to the GITHUB_TOKEN environment variable.
	#[arg(long, global = true, env = "GITHUB_TOKEN")]
	pub token: Option<String>,

	/// Optional configuration file path.
	#[arg(long, global = true)]
	pub config: Option<PathBuf>,

	#[command(subcommand)]
	pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
	/// List repositories for a user, organisation, or the authenticated account.
	List(ListArgs),
	/// Suggest actions (keep/archive/delete) for the fetched repositories.
	Suggest(SuggestArgs),
	/// Delete repositories that match the selected filter with strong safeguards.
	Delete(DeleteArgs),
	/// Archive repositories that match the selected filter.
	Archive(ArchiveArgs),
}

#[derive(Debug, Args, Clone)]
pub struct ListArgs {
	#[command(flatten)]
	pub source: SourceArgs,

	/// Display format for the output.
	#[arg(long, value_enum, default_value_t = OutputFormat::Table)]
	pub output: OutputFormat,

	/// Limit the number of rows shown; 0 means no limit.
	#[arg(long, default_value_t = 50)]
	pub limit: usize,
}

#[derive(Debug, Args, Clone)]
pub struct SuggestArgs {
	#[command(flatten)]
	pub source: SourceArgs,

	/// Display format for the output.
	#[arg(long, value_enum, default_value_t = OutputFormat::Table)]
	pub output: OutputFormat,

	/// Limit the number of rows shown; 0 means no limit.
	#[arg(long, default_value_t = 50)]
	pub limit: usize,
}

#[derive(Debug, Args, Clone)]
pub struct DeleteArgs {
	#[command(flatten)]
	pub source: SourceArgs,

	/// Only delete repositories matching this suggested action.
	#[arg(long, value_enum, default_value_t = SuggestedAction::Delete)]
	pub filter: SuggestedAction,

	/// When set, only print what would happen without making any API calls.
	#[arg(long)]
	pub dry_run: bool,

	/// Skip the interactive double confirmation prompts.
	#[arg(long)]
	pub confirm: bool,

	/// Allow deleting multiple repositories in a single run.
	#[arg(long)]
	pub bulk: bool,

	/// Optional limit to guard against deleting too many repositories at once.
	#[arg(long, default_value_t = 0)]
	pub limit: usize,
}

#[derive(Debug, Args, Clone)]
pub struct ArchiveArgs {
	#[command(flatten)]
	pub source: SourceArgs,

	/// Only archive repositories matching this suggested action.
	#[arg(long, value_enum, default_value_t = SuggestedAction::Archive)]
	pub filter: SuggestedAction,

	/// When set, only print what would happen without making any API calls.
	#[arg(long)]
	pub dry_run: bool,

	/// Skip the interactive confirmation prompts.
	#[arg(long)]
	pub confirm: bool,

	/// Allow archiving multiple repositories in a single run.
	#[arg(long)]
	pub bulk: bool,

	/// Optional limit to guard against processing too many repositories at once.
	#[arg(long, default_value_t = 0)]
	pub limit: usize,
}

#[derive(Debug, Args, Clone)]
pub struct SourceArgs {
	/// Login for user-scoped repositories.
	#[arg(long, conflicts_with = "org")]
	pub user: Option<String>,

	/// Organisation whose repositories will be fetched.
	#[arg(long, conflicts_with = "user")]
	pub org: Option<String>,

	/// Optional JSON fixture that mimics the GitHub API response for offline use.
	#[arg(long)]
	pub input: Option<PathBuf>,
}

impl SourceArgs {
	pub fn to_config(&self) -> SourceConfig {
		SourceConfig {
			scope: self.scope(),
			input: self.input.clone(),
		}
	}

	fn scope(&self) -> RepoScope {
		match (&self.user, &self.org) {
			(Some(user), None) => RepoScope::User(user.clone()),
			(None, Some(org)) => RepoScope::Org(org.clone()),
			_ => RepoScope::Authenticated,
		}
	}
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
	Table,
	Json,
}
