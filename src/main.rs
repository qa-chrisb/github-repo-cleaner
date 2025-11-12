mod cli;
mod config;
mod model;
mod source;
mod suggest;

use std::io::{self, Write};

use anyhow::{Result, bail};
use clap::Parser;
use serde::Serialize;
use tabled::{Table, settings::Style};
use time::OffsetDateTime;

use crate::cli::{
	ArchiveArgs, Cli, Command, DeleteArgs, ListArgs, OutputFormat, SourceArgs, SuggestArgs,
};
use crate::config::{Config, ConfigHandle};
use crate::model::{ListRow, Repository, SuggestedAction, SuggestionRow};
use crate::source::RepositoryGateway;
use crate::suggest::SuggestionEngine;

#[tokio::main]
async fn main() -> Result<()> {
	color_eyre::install().expect("failed to initialise colour-aware error reports");
	let cli = Cli::parse();
	let mut config = ConfigHandle::load(cli.config.clone())?;

	match cli.command {
		Command::List(args) => run_list(args, cli.token).await?,
		Command::Suggest(args) => run_suggest(args, cli.token, config.config()).await?,
		Command::Delete(args) => run_delete(args, cli.token, &mut config).await?,
		Command::Archive(args) => run_archive(args, cli.token, &mut config).await?,
	}

	Ok(())
}

async fn run_list(args: ListArgs, token: Option<String>) -> Result<()> {
	let gateway = build_gateway(&args.source, token)?;
	let mut repos = gateway.fetch().await?;
	apply_limit(&mut repos, args.limit);

	match args.output {
		OutputFormat::Table => print_table(repos.iter().map(ListRow::from)),
		OutputFormat::Json => print_json(&repos)?,
	}

	Ok(())
}

async fn run_suggest(args: SuggestArgs, token: Option<String>, config: &Config) -> Result<()> {
	let gateway = build_gateway(&args.source, token)?;
	let mut analysed = analyse(gateway.fetch().await?, config);
	apply_limit(&mut analysed, args.limit);

	match args.output {
		OutputFormat::Table => {
			let rows = analysed.iter().map(|item| {
				SuggestionRow::new(&item.repository, item.action, item.inactivity_days)
			});
			print_table(rows);
		}
		OutputFormat::Json => print_json(&analysed)?,
	}

	Ok(())
}

async fn run_delete(
	args: DeleteArgs,
	token: Option<String>,
	config: &mut ConfigHandle,
) -> Result<()> {
	let gateway = build_gateway(&args.source, token)?;
	let analysed = analyse(gateway.fetch().await?, config.config());
	let mut matching: Vec<_> = analysed
		.into_iter()
		.filter(|item| item.action == args.filter)
		.collect();

	apply_limit(&mut matching, args.limit);

	if matching.is_empty() {
		println!(
			"No repositories matched the {} filter.",
			action_label(args.filter)
		);
		return Ok(());
	}

	if args.bulk {
		print_bulk_overview(&matching, "delete");
		if args.dry_run {
			println!("Dry run complete — no API calls were made.");
			return Ok(());
		}
		ensure_confirmation(args.confirm, matching.len())?;
		for item in &matching {
			gateway.delete(&item.repository).await?;
			println!("Deleted {}", item.repository.full_name);
		}
		return Ok(());
	}

	println!(
		"Interactive deletion mode — {} candidate(s).",
		matching.len()
	);
	for item in matching {
		println!(
			"- {} ({} days inactive, action: {})",
			item.repository.full_name,
			item.inactivity_days,
			action_label(item.action)
		);
		let decision = prompt_repo_decision("Delete", args.confirm, &item.repository.full_name)?;
		match decision {
			RepoDecision::Apply => {
				if args.dry_run {
					println!("Dry run: would delete {}", item.repository.full_name);
				} else {
					gateway.delete(&item.repository).await?;
					println!("Deleted {}", item.repository.full_name);
				}
			}
			RepoDecision::Skip => {
				println!("Skipped {}", item.repository.full_name);
			}
			RepoDecision::Protect => {
				let added = config.add_protected_repository(&item.repository.full_name);
				if added {
					config.save()?;
					println!(
						"Added {} to protected_repositories ({}).",
						item.repository.full_name,
						config.path().display()
					);
				} else {
					println!(
						"{} is already protected; skipping deletion.",
						item.repository.full_name
					);
				}
			}
		}
	}

	if args.dry_run {
		println!("Dry run complete — no API calls were made.");
	}

	Ok(())
}

async fn run_archive(
	args: ArchiveArgs,
	token: Option<String>,
	config: &mut ConfigHandle,
) -> Result<()> {
	let gateway = build_gateway(&args.source, token)?;
	let analysed = analyse(gateway.fetch().await?, config.config());
	let mut matching: Vec<_> = analysed
		.into_iter()
		.filter(|item| item.action == args.filter)
		.collect();

	apply_limit(&mut matching, args.limit);

	if matching.is_empty() {
		println!(
			"No repositories matched the {} filter.",
			action_label(args.filter)
		);
		return Ok(());
	}

	if args.bulk {
		print_bulk_overview(&matching, "archive");
		if args.dry_run {
			println!("Dry run complete — no API calls were made.");
			return Ok(());
		}
		ensure_archive_confirmation(args.confirm, matching.len())?;
		for item in &matching {
			gateway.archive(&item.repository).await?;
			println!("Archived {}", item.repository.full_name);
		}
		return Ok(());
	}

	println!(
		"Interactive archive mode — {} candidate(s).",
		matching.len()
	);
	for item in matching {
		println!(
			"- {} ({} days inactive, action: {})",
			item.repository.full_name,
			item.inactivity_days,
			action_label(item.action)
		);
		let decision = prompt_repo_decision("Archive", args.confirm, &item.repository.full_name)?;
		match decision {
			RepoDecision::Apply => {
				if args.dry_run {
					println!("Dry run: would archive {}", item.repository.full_name);
				} else {
					gateway.archive(&item.repository).await?;
					println!("Archived {}", item.repository.full_name);
				}
			}
			RepoDecision::Skip => println!("Skipped {}", item.repository.full_name),
			RepoDecision::Protect => {
				let added = config.add_protected_repository(&item.repository.full_name);
				if added {
					config.save()?;
					println!(
						"Added {} to protected_repositories ({}).",
						item.repository.full_name,
						config.path().display()
					);
				} else {
					println!(
						"{} is already protected; skipping archive.",
						item.repository.full_name
					);
				}
			}
		}
	}

	if args.dry_run {
		println!("Dry run complete — no API calls were made.");
	}

	Ok(())
}

fn build_gateway(args: &SourceArgs, token: Option<String>) -> Result<RepositoryGateway> {
	let config = args.to_config();
	RepositoryGateway::new(config, token)
}

fn apply_limit<T>(items: &mut Vec<T>, limit: usize) {
	if limit > 0 && items.len() > limit {
		items.truncate(limit);
	}
}

fn print_bulk_overview(items: &[AnalysedRepo], verb: &str) {
	println!("About to {} {} repositories:", verb, items.len());
	for item in items {
		println!(
			"- {} ({} days inactive, action: {})",
			item.repository.full_name,
			item.inactivity_days,
			action_label(item.action)
		);
	}
}

fn print_table<R, I>(rows: I)
where
	R: tabled::Tabled,
	I: IntoIterator<Item = R>,
{
	let mut table = Table::new(rows);
	table.with(Style::rounded());
	println!("{table}");
}

fn print_json<T: ?Sized + Serialize>(value: &T) -> Result<()> {
	let json = serde_json::to_string_pretty(value)?;
	println!("{json}");
	Ok(())
}

fn analyse(repos: Vec<Repository>, config: &Config) -> Vec<AnalysedRepo> {
	let engine = SuggestionEngine::new(&config.rules);
	let now = OffsetDateTime::now_utc();
	repos
		.into_iter()
		.map(|repo| {
			let inactivity_days = repo.inactivity_days(now);
			let action = engine.classify(&repo, now);
			AnalysedRepo {
				repository: repo,
				action,
				inactivity_days,
			}
		})
		.collect()
}

fn ensure_confirmation(skip: bool, count: usize) -> Result<()> {
	if skip || count == 0 {
		return Ok(());
	}

	double_prompt(count)?;
	Ok(())
}

fn ensure_archive_confirmation(skip: bool, count: usize) -> Result<()> {
	if skip || count == 0 {
		return Ok(());
	}

	if !prompt_yes_no(&format!("Archive {count} repositories?"))? {
		bail!("Archive aborted");
	}
	Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepoDecision {
	Apply,
	Skip,
	Protect,
}

fn prompt_repo_decision(action: &str, auto_confirm: bool, name: &str) -> Result<RepoDecision> {
	if auto_confirm {
		return Ok(RepoDecision::Apply);
	}

	loop {
		print!("{action} {name}? [y/N/p]: ");
		io::stdout().flush()?;
		let mut input = String::new();
		io::stdin().read_line(&mut input)?;
		let normalised = input.trim().to_lowercase();
		match normalised.as_str() {
			"y" | "yes" => return Ok(RepoDecision::Apply),
			"p" | "protect" => return Ok(RepoDecision::Protect),
			"" | "n" | "no" => return Ok(RepoDecision::Skip),
			_ => println!(
				"Please respond with y ({}), n (skip), or p (protect).",
				action.to_lowercase()
			),
		}
	}
}

fn double_prompt(count: usize) -> Result<()> {
	if !prompt_yes_no(&format!("Delete {count} repositories?"))? {
		bail!("Deletion aborted");
	}

	print!("Type DELETE to continue: ");
	io::stdout().flush()?;
	let mut second = String::new();
	io::stdin().read_line(&mut second)?;
	if second.trim() != "DELETE" {
		bail!("Deletion cancelled");
	}
	Ok(())
}

fn prompt_yes_no(message: &str) -> Result<bool> {
	print!("{message} [y/N]: ");
	io::stdout().flush()?;
	let mut input = String::new();
	io::stdin().read_line(&mut input)?;
	let normalised = input.trim().to_lowercase();
	Ok(matches!(normalised.as_str(), "y" | "yes"))
}

fn action_label(action: SuggestedAction) -> &'static str {
	match action {
		SuggestedAction::Keep => "keep",
		SuggestedAction::Archive => "archive",
		SuggestedAction::Delete => "delete",
	}
}

#[derive(Debug, Clone, Serialize)]
struct AnalysedRepo {
	repository: Repository,
	action: SuggestedAction,
	inactivity_days: i64,
}
