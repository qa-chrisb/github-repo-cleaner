# GitHub Repo Cleaner — Design Document

## Overview

A Rust-based tool to manage GitHub repositories efficiently. Focused on identifying and handling disposable or inactive repos through a CLI interface, with later expansion into a TUI dashboard and AI-based analysis.

---

## Phase 1 — CLI

**Goal:** Build a fast, ergonomic CLI tool to list, analyse, and act on GitHub repositories.

### Core Features

* **List Repositories:** Fetch user or org repos using GitHub API.
* **Suggest Actions:** Apply heuristic rules to classify repos as *keep*, *archive*, or *delete*.
* **Bulk Operations:** Archive or delete multiple repos interactively or by filter.
* **Safeguards:** All destructive operations (e.g., delete) require explicit confirmation. The CLI includes:

  * Double confirmation prompts before deletion.
  * A `--confirm` flag for scripted use.
  * A `--dry-run` mode to preview deletions.
  * Clear, coloured warnings before any irreversible action.
* **Configuration:** Custom thresholds via `config.toml`.
* **Auth:** `GITHUB_TOKEN` environment variable.

### Example Commands

```bash
repo-clean list
repo-clean suggest --output table
repo-clean delete --filter delete --confirm
repo-clean delete --dry-run  # Preview before deletion
```

### Stack

* `clap` — command-line parsing
* `reqwest` + `serde` — GitHub API
* `tracing` — logging
* `tokio` — async runtime

---

## Phase 2 — TUI

**Goal:** Provide a lightweight terminal user interface for visual repo management.

### Features

* View repositories, actions, and statuses in an interactive table.
* Confirm deletions and bulk operations through UI prompts.
* Keyboard shortcuts for filtering, selecting, and confirming actions.
* Clear visual indicators for destructive operations.

### Stack

* **ratatui** — TUI rendering
* Shared Rust types and logic from CLI for consistency

---

## Phase 3 — LLM Integration

**Goal:** Introduce AI-based classification to recommend which repos to delete, archive, or improve.

### Capabilities

* Use commit history, README, and metadata for analysis.
* Classify repos as *delete / archive / improve / keep*.
* Suggest improvements (e.g., missing README, tests, license).

### Implementation

* Use local inference via the `llm` crate (optional offline mode).
* Or, connect to OpenAI API for more nuanced suggestions.

### Example

```bash
repo-clean suggest --ai
```

---

## Roadmap Summary

1. **CLI** — MVP for repo listing and cleanup (with strong safeguards for destructive actions).
2. **TUI** — Optional interactive terminal dashboard.
3. **LLM** — AI-powered smart classification.
