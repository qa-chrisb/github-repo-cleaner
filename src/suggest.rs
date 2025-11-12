use time::OffsetDateTime;

use crate::{
	config::Rules,
	model::{Repository, SuggestedAction},
};

pub struct SuggestionEngine<'a> {
	rules: &'a Rules,
}

impl<'a> SuggestionEngine<'a> {
	pub fn new(rules: &'a Rules) -> Self {
		Self { rules }
	}

	pub fn classify(&self, repo: &Repository, now: OffsetDateTime) -> SuggestedAction {
		if self.is_protected(repo) {
			return SuggestedAction::Keep;
		}

		if self.rules.protect_profile_repository && repo.is_profile_repository() {
			return SuggestedAction::Keep;
		}

		if self.rules.protect_templates && repo.is_template {
			return SuggestedAction::Keep;
		}

		if self.rules.delete_pristine_forks
			&& repo.is_pristine_fork(self.rules.pristine_fork_grace_days)
		{
			return SuggestedAction::Delete;
		}

		if repo.archived {
			return SuggestedAction::Archive;
		}

		let inactivity = repo.inactivity_days(now) as u64;
		let low_interest = repo.stargazers_count <= self.rules.min_stars_to_keep
			&& repo.forks_count <= self.rules.min_forks_to_keep;

		if inactivity >= self.rules.delete_after_days && low_interest {
			SuggestedAction::Delete
		} else if inactivity >= self.rules.archive_after_days {
			SuggestedAction::Archive
		} else {
			SuggestedAction::Keep
		}
	}
}

impl<'a> SuggestionEngine<'a> {
	fn is_protected(&self, repo: &Repository) -> bool {
		let needle = repo.full_name.to_ascii_lowercase();
		self.rules
			.protected_repositories
			.iter()
			.any(|entry| entry == &needle)
	}
}
