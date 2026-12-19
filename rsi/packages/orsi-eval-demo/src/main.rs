//! CLI for the RES-0 demo. No model calls. Network I/O happens only in the
//! explicit `--fetch-bfcl`, `--fetch-dataset` and `--fetch-all-datasets`
//! downloads; the only persistence is the optional local `--ledger` JSONL
//! archive, the optional `--out` report, `--fetch-bfcl`/`--fetch-dataset`/
//! `--fetch-all-datasets` target directories and the per-dataset manifests
//! those fetches write. Dataset commands load the embedded catalog unless the
//! test/development `ORSI_EVAL_DATASET_CATALOG_PATH` override is set.

use std::fs;
use std::path::{Path, PathBuf};

use orsi_eval_demo::bfcl_fetch;
use orsi_eval_demo::bfcl_pins::BfclCategory;
use orsi_eval_demo::claim_audit;
use orsi_eval_demo::compare;
use orsi_eval_demo::dataset_catalog;
use orsi_eval_demo::evaluator;
use orsi_eval_demo::fixtures;
use orsi_eval_demo::isolated_suite;
use orsi_eval_demo::ledger::{self, LedgerCandidate};
use orsi_eval_demo::model::{EvalReport, Split, SplitSummary};
use orsi_eval_demo::provenance::Provenance;
use orsi_eval_demo::real_smoke;
use orsi_eval_demo::report_io;
use orsi_eval_demo::res1_anchor_manifest;
use orsi_eval_demo::res1_anchor_sim;
use orsi_eval_demo::res1_check;
use orsi_eval_demo::res1_plan;
use orsi_eval_demo::selection_suite;
use orsi_eval_demo::shared_suite;
use orsi_eval_demo::stats;
use orsi_eval_demo::summary;
use orsi_eval_demo::tool_suite;
use serde::Serialize;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(message) = reject_unknown_args(&args) {
        eprintln!("{message}");
        std::process::exit(2);
    }
    let json = args.iter().any(|arg| arg == "--json");
    let out = match path_flag(&args, "--out") {
        Ok(out) => out,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let ledger = match path_flag(&args, "--ledger") {
        Ok(ledger) => ledger,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let history = match path_flag(&args, "--history") {
        Ok(history) => history,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let compare = match path_flag(&args, "--compare") {
        Ok(compare) => compare,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let suite = match value_flag(&args, "--suite") {
        Ok(suite) => suite,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let from = match value_flag(&args, "--from") {
        Ok(from) => from,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let to = match value_flag(&args, "--to") {
        Ok(to) => to,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let fail_on_regression = args.iter().any(|arg| arg == "--fail-on-regression");
    let audit_report = match path_flag(&args, "--audit-report") {
        Ok(audit_report) => audit_report,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let stats = match path_flag(&args, "--stats") {
        Ok(stats) => stats,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let res1_plan = match path_flag(&args, "--res1-plan") {
        Ok(res1_plan) => res1_plan,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let res1_check = match path_flag(&args, "--res1-check") {
        Ok(res1_check) => res1_check,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let res1_anchor_manifest = match path_flag(&args, "--res1-anchor-manifest") {
        Ok(res1_anchor_manifest) => res1_anchor_manifest,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let res1_anchor_sim = match path_flag(&args, "--res1-anchor-sim") {
        Ok(res1_anchor_sim) => res1_anchor_sim,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let fetch_target = match directory_flag(&args, "--fetch-bfcl") {
        Ok(fetch_target) => fetch_target,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let force = args.iter().any(|arg| arg == "--force");
    let list_datasets = args.iter().any(|arg| arg == "--list-datasets");
    let fetch_dataset = match value_flag(&args, "--fetch-dataset") {
        Ok(fetch_dataset) => fetch_dataset,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let dataset_dir = match directory_flag(&args, "--dataset-dir") {
        Ok(dataset_dir) => dataset_dir,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let fetch_all_datasets = args.iter().any(|arg| arg == "--fetch-all-datasets");
    let verify_datasets = args.iter().any(|arg| arg == "--verify-datasets");
    let fail_fast = args.iter().any(|arg| arg == "--fail-fast");
    let out = out.as_deref();
    let ledger = ledger.as_deref();

    if let Some(check_path) = res1_check.as_deref() {
        if let Some(conflict) = res1_check_conflict(&args) {
            eprintln!(
                "--res1-check cannot be combined with {conflict}; it only reads one local JSON claim envelope"
            );
            std::process::exit(2);
        }
        if let Some(extra) = res1_check_extra_positional(&args) {
            eprintln!(
                "--res1-check reads exactly one JSON claim envelope; unexpected positional argument `{extra}`"
            );
            std::process::exit(2);
        }
        run_res1_check(check_path, json);
        return;
    }

    if let Some(plan_path) = res1_plan.as_deref() {
        if let Some(conflict) = res1_plan_conflict(&args) {
            eprintln!(
                "--res1-plan cannot be combined with {conflict}; it only reads one local JSON plan request"
            );
            std::process::exit(2);
        }
        if let Some(extra) = res1_plan_extra_positional(&args) {
            eprintln!(
                "--res1-plan reads exactly one JSON plan request; unexpected positional argument `{extra}`"
            );
            std::process::exit(2);
        }
        run_res1_plan(plan_path, json);
        return;
    }

    if let Some(frame_path) = res1_anchor_manifest.as_deref() {
        if let Some(conflict) = res1_anchor_manifest_conflict(&args) {
            eprintln!(
                "--res1-anchor-manifest cannot be combined with {conflict}; it only reads one local JSON anchor frame"
            );
            std::process::exit(2);
        }
        if let Some(extra) = res1_anchor_manifest_extra_positional(&args) {
            eprintln!(
                "--res1-anchor-manifest reads exactly one JSON anchor frame; unexpected positional argument `{extra}`"
            );
            std::process::exit(2);
        }
        run_res1_anchor_manifest(frame_path, json);
        return;
    }

    if let Some(sim_path) = res1_anchor_sim.as_deref() {
        if let Some(conflict) = res1_anchor_sim_conflict(&args) {
            eprintln!(
                "--res1-anchor-sim cannot be combined with {conflict}; it only reads one local JSON simulation request"
            );
            std::process::exit(2);
        }
        if let Some(extra) = res1_anchor_sim_extra_positional(&args) {
            eprintln!(
                "--res1-anchor-sim reads exactly one JSON simulation request; unexpected positional argument `{extra}`"
            );
            std::process::exit(2);
        }
        run_res1_anchor_sim(sim_path, json);
        return;
    }

    if let Some(stats_path) = stats.as_deref() {
        if let Some(conflict) = stats_conflict(&args) {
            eprintln!(
                "--stats cannot be combined with {conflict}; it only reads one local JSON report"
            );
            std::process::exit(2);
        }
        run_stats(stats_path, json);
        return;
    }

    if let Some(audit_path) = audit_report.as_deref() {
        if let Some(conflict) = audit_conflict(&args) {
            eprintln!(
                "--audit-report cannot be combined with {conflict}; it only reads one local JSON report"
            );
            std::process::exit(2);
        }
        run_audit_report(audit_path, json);
        return;
    }

    if fetch_all_datasets && verify_datasets {
        eprintln!(
            "--fetch-all-datasets and --verify-datasets are mutually exclusive; fetch writes files while verify only reads them"
        );
        std::process::exit(2);
    }

    if fetch_all_datasets {
        if let Some(conflict) = fetch_all_conflict(&args) {
            eprintln!(
                "--fetch-all-datasets cannot be combined with {conflict}; it only fetches acquisition=direct entries into --dataset-dir"
            );
            std::process::exit(2);
        }
        let Some(dataset_dir) = dataset_dir.as_deref() else {
            eprintln!("--fetch-all-datasets requires --dataset-dir <directory>");
            std::process::exit(2);
        };
        run_fetch_all_datasets(dataset_dir, force, fail_fast, json);
        return;
    }

    if verify_datasets {
        if force {
            eprintln!("--force cannot be used with --verify-datasets; verification is read-only");
            std::process::exit(2);
        }
        if fail_fast {
            eprintln!("--fail-fast requires --fetch-all-datasets");
            std::process::exit(2);
        }
        if let Some(conflict) = verify_conflict(&args) {
            eprintln!(
                "--verify-datasets cannot be combined with {conflict}; it only reads local dataset bytes"
            );
            std::process::exit(2);
        }
        let Some(dataset_dir) = dataset_dir.as_deref() else {
            eprintln!("--verify-datasets requires --dataset-dir <directory>");
            std::process::exit(2);
        };
        run_verify_datasets(dataset_dir, json);
        return;
    }

    if fail_fast {
        eprintln!("--fail-fast requires --fetch-all-datasets");
        std::process::exit(2);
    }

    if list_datasets {
        if let Some(conflict) = list_conflict(&args) {
            eprintln!(
                "--list-datasets cannot be combined with {conflict}; it only reads the dataset catalog"
            );
            std::process::exit(2);
        }
        if force {
            eprintln!("--force requires --fetch-bfcl or --fetch-dataset or --fetch-all-datasets");
            std::process::exit(2);
        }
        run_list_datasets(json);
        return;
    }

    if let Some(id) = fetch_dataset.as_deref() {
        if let Some(conflict) = dataset_fetch_conflict(&args) {
            eprintln!(
                "--fetch-dataset cannot be combined with {conflict}; it only writes one dataset directory"
            );
            std::process::exit(2);
        }
        let Some(dataset_dir) = dataset_dir.as_deref() else {
            eprintln!("--fetch-dataset requires --dataset-dir <directory>");
            std::process::exit(2);
        };
        run_fetch_dataset(id, dataset_dir, force, json);
        return;
    }
    if dataset_dir.is_some() {
        eprintln!(
            "--dataset-dir requires --fetch-dataset, --fetch-all-datasets or --verify-datasets"
        );
        std::process::exit(2);
    }

    if let Some(target) = fetch_target.as_deref() {
        if let Some(conflict) = fetch_conflict(&args) {
            eprintln!(
                "--fetch-bfcl cannot be combined with {conflict}; it only writes a dataset directory"
            );
            std::process::exit(2);
        }
        run_fetch(target, force, json);
        return;
    }
    if force {
        eprintln!("--force requires --fetch-bfcl or --fetch-dataset or --fetch-all-datasets");
        std::process::exit(2);
    }

    if let Some(compare_path) = compare.as_deref() {
        if let Some(conflict) = compare_conflict(&args) {
            eprintln!(
                "--compare cannot be combined with {conflict}; it only reads an existing ledger"
            );
            std::process::exit(2);
        }
        run_compare(
            compare_path,
            suite.as_deref(),
            from.as_deref(),
            to.as_deref(),
            json,
            fail_on_regression,
        );
        return;
    }

    if suite.is_some() || from.is_some() || to.is_some() || fail_on_regression {
        eprintln!("--suite, --from, --to and --fail-on-regression require --compare");
        std::process::exit(2);
    }

    if let Some(history) = history.as_deref() {
        if let Some(conflict) = history_conflict(&args) {
            eprintln!(
                "--history cannot be combined with {conflict}; it only reads an existing ledger"
            );
            std::process::exit(2);
        }
        if ledger.is_some() {
            eprintln!(
                "--history cannot be combined with --ledger; it only reads an existing ledger"
            );
            std::process::exit(2);
        }
        if out.is_some() {
            eprintln!(
                "--history cannot be combined with --out; use --history --json and redirect stdout"
            );
            std::process::exit(2);
        }
        run_history(history, json);
        return;
    }

    if let (Some(out_path), Some(ledger_path)) = (out, ledger)
        && same_file_target(out_path, ledger_path)
    {
        eprintln!(
            "--out and --ledger must point to different files; --out rewrites its target while --ledger appends to it"
        );
        std::process::exit(2);
    }

    if args.iter().any(|arg| arg == "--bfcl-category") {
        if args.iter().any(|arg| arg == "--run-all") {
            eprintln!(
                "--run-all does not accept --bfcl-category; it always runs the simple tool suite"
            );
            std::process::exit(2);
        }
        if !args.iter().any(|arg| arg == "--tool-suite") {
            eprintln!("--bfcl-category requires --tool-suite");
            std::process::exit(2);
        }
    }

    if args.iter().any(|arg| arg == "--tool-suite") {
        if let Some(conflict) = tool_conflict(&args) {
            eprintln!("--tool-suite cannot be combined with {conflict}");
            std::process::exit(2);
        }
        run_tool_suite(&args, json, out, ledger);
        return;
    }
    if !args.iter().any(|arg| arg == "--run-all")
        && let Some(flag) = [
            "--bfcl-data",
            "--predictions",
            "--sample",
            "--seed",
            "--candidate-authoring",
            "--candidate-id",
            "--tool-predictions",
            "--tool-sample",
            "--tool-seed",
        ]
        .into_iter()
        .find(|flag| args.iter().any(|arg| arg == flag))
    {
        eprintln!("{flag} requires --tool-suite or --run-all");
        std::process::exit(2);
    }

    if args.iter().any(|arg| arg == "--run-all") {
        if let Err(message) = reject_run_all_filters(&args) {
            eprintln!("{message}");
            std::process::exit(2);
        }
        run_all(&args, json, out, ledger);
        return;
    }
    if args.iter().any(|arg| arg == "--isolated-suite") {
        run_isolated_suite(json, out, ledger);
        return;
    }
    if args.iter().any(|arg| arg == "--selection-suite") {
        run_selection_suite(&args, json, out, ledger);
        return;
    }
    if args.iter().any(|arg| arg == "--shared-suite") {
        run_shared_suite(json, out, ledger);
        return;
    }
    if args.iter().any(|arg| arg == "--real-suite") {
        run_real_suite(json, out, ledger);
        return;
    }
    if args.iter().any(|arg| arg == "--real") {
        run_real(json, out, ledger);
        return;
    }
    let only = args
        .iter()
        .position(|arg| arg == "--candidate")
        .and_then(|index| args.get(index + 1))
        .cloned();

    let tasks = fixtures::tasks();
    let baseline = fixtures::baseline_skill();
    let candidates = fixtures::candidates();
    let selected: Vec<_> = candidates
        .into_iter()
        .filter(|candidate| only.as_deref().is_none_or(|id| candidate.id == id))
        .collect();

    if selected.is_empty() {
        eprintln!("no candidate matched; known ids: good, gate-only, harmful, placebo");
        std::process::exit(2);
    }

    let reports: Vec<EvalReport> = selected
        .into_iter()
        .map(|candidate| evaluator::evaluate(&baseline, &candidate, &tasks))
        .collect();

    if json {
        print_json(&reports);
    }
    write_out(&reports, out);
    let toy_grade = summary::strongest_grade(reports.iter().map(|report| report.claim_grade));
    let toy_decision = summary::strongest_decision(
        reports
            .iter()
            .map(|report| (report.claim_grade, report.decision)),
    );
    let toy_candidates: Vec<LedgerCandidate> = reports
        .iter()
        .map(|report| LedgerCandidate {
            id: report.candidate_id.clone(),
            grade: report.claim_grade.as_str().to_string(),
            decision: report.decision.as_str().to_string(),
        })
        .collect();
    write_ledger_record(
        ledger,
        suite_record_spec(
            "toy",
            tasks.len(),
            &toy_grade,
            &toy_decision,
            toy_candidates,
        ),
        &reports,
    );
    if json {
        return;
    }

    println!(
        "RES-0 demo: {} tasks, baseline {}",
        tasks.len(),
        baseline_line(&reports[0])
    );
    println!(
        "claim_scope: {}, evidence_level: {}, anchor_direction_only: {} (raw toy grade; --audit-report reports C2/C3 as mechanism_only)",
        reports[0].claim_scope, reports[0].evidence_level, reports[0].anchor_direction_only
    );
    println!(
        "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
        "candidate", "gate", "anchor", "transfer", "grade", "decision"
    );
    println!(
        "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
        "baseline",
        baseline_count(&reports[0], Split::Gate),
        baseline_count(&reports[0], Split::Anchor),
        baseline_count(&reports[0], Split::Transfer),
        "-",
        "-"
    );
    for report in &reports {
        println!(
            "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
            report.candidate_id,
            count(summary(report, Split::Gate)),
            count(summary(report, Split::Anchor)),
            count(summary(report, Split::Transfer)),
            report.claim_grade.as_str(),
            report.decision.as_str()
        );
    }
    println!();
    println!("use --json for per-task results, cost, and claim-grade fields");
}

fn run_list_datasets(json: bool) {
    let catalog = match dataset_catalog::Catalog::cli() {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("dataset catalog failed to load: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&catalog);
        return;
    }
    let report = catalog.list_report();
    println!(
        "RES-0 dataset catalog: {} entries, {} fetchable direct ({} fully pinned), catalog schema {} ({}), core {} entries / {} bytes",
        report.entry_count,
        report.direct_entry_count,
        report.pinned_direct_entry_count,
        report.catalog_schema_version,
        report.catalog_generated_at,
        report.core_ids.len(),
        catalog.core_bytes
    );
    println!();
    println!(
        "{:<24} {:<20} {:<10} {:>12} {:>5} {:<14} {:>5}",
        "id", "category", "acquisition", "size", "files", "license", "gated"
    );
    for entry in &report.entries {
        println!(
            "{:<24} {:<20} {:<10} {:>12} {:>5} {:<14} {:>5}",
            entry.id,
            entry.category,
            entry.acquisition,
            entry.size_bytes,
            entry.file_count,
            entry.license,
            if entry.gated { "yes" } else { "no" }
        );
    }
    println!();
    println!(
        "use --fetch-dataset <id> --dataset-dir <outside-repo-dir> for acquisition=direct entries; builtin BFCL stays on --fetch-bfcl"
    );
}

fn run_fetch_dataset(id: &str, dataset_dir: &Path, force: bool, json: bool) {
    let catalog = match dataset_catalog::Catalog::cli() {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("dataset catalog failed to load: {error}");
            std::process::exit(1);
        }
    };
    let Some(entry) = catalog.entry(id) else {
        eprintln!("unknown dataset id `{id}`; run --list-datasets to see known ids");
        std::process::exit(1);
    };
    match dataset_catalog::fetch_dataset(
        entry,
        dataset_dir,
        dataset_catalog::FetchSource::HuggingFace,
        force,
    ) {
        Ok(report) => {
            if json {
                print_json(&report);
                return;
            }
            println!(
                "RES-0 dataset fetch: {} ({})",
                report.id, report.schema_version
            );
            println!("name: {}", report.name);
            println!("source: {}", report.source);
            println!("license: {}", report.license);
            println!("revision: {}", report.revision);
            println!("target: {}", report.target);
            println!("bytes: {}", report.bytes);
            for file in &report.files {
                println!(
                    "{}: {} bytes, sha256 {}",
                    file.path, file.bytes, file.sha256
                );
            }
            println!("gated: {}, offline: {}", report.gated, report.offline);
            for caveat in &report.caveats {
                println!("caveat: {caveat}");
            }
        }
        Err(error) => {
            eprintln!("dataset fetch failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_fetch_all_datasets(dataset_dir: &Path, force: bool, fail_fast: bool, json: bool) {
    let catalog = match dataset_catalog::Catalog::cli() {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("dataset catalog failed to load: {error}");
            std::process::exit(1);
        }
    };
    match dataset_catalog::fetch_all_datasets(
        &catalog,
        dataset_dir,
        dataset_catalog::FetchSource::HuggingFace,
        force,
        fail_fast,
    ) {
        Ok(report) => {
            if json {
                print_json(&report);
            } else {
                print_fetch_all(&report);
            }
            if report.failed > 0 {
                std::process::exit(1);
            }
        }
        Err(error) => {
            eprintln!("dataset fetch-all failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_verify_datasets(dataset_dir: &Path, json: bool) {
    let catalog = match dataset_catalog::Catalog::cli() {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("dataset catalog failed to load: {error}");
            std::process::exit(1);
        }
    };
    match dataset_catalog::verify_datasets(&catalog, dataset_dir) {
        Ok(report) => {
            if json {
                print_json(&report);
            } else {
                print_verify(&report);
            }
            if report.missing + report.mismatch + report.unpinned > 0 {
                std::process::exit(1);
            }
        }
        Err(error) => {
            eprintln!("dataset verification failed: {error}");
            std::process::exit(1);
        }
    }
}

fn print_fetch_all(report: &dataset_catalog::DatasetFetchAllReport) {
    println!(
        "RES-0 dataset fetch-all: {} ({})",
        report.dataset_dir, report.schema_version
    );
    println!(
        "catalog: {} {} ({}, generated {})",
        report.catalog.source,
        report.catalog.sha256,
        report.catalog.schema_version,
        report.catalog.generated_at
    );
    if let Some(path) = &report.catalog.path {
        println!("catalog path: {path}");
    }
    println!(
        "requested: {}, attempted: {}, fetched: {} (kept: {}, downloaded: {}), failed: {}, stopped: {}",
        report.requested,
        report.attempted,
        report.fetched,
        report.kept_entries,
        report.downloaded_entries,
        report.failed,
        if report.stopped { "yes" } else { "no" }
    );
    println!(
        "total bytes on disk for attempted entries: {}, downloaded this run: {}",
        report.total_bytes, report.downloaded_bytes
    );
    println!();
    println!(
        "{:<24} {:<8} {:>5} {:>12} {:>12} error",
        "id", "status", "files", "bytes", "downloaded"
    );
    for entry in &report.entries {
        println!(
            "{:<24} {:<8} {:>5} {:>12} {:>12} {}",
            entry.id,
            entry.status,
            entry.files,
            entry.bytes,
            entry.downloaded_bytes,
            entry.error.as_deref().unwrap_or("-")
        );
    }
    println!();
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
}

fn print_verify(report: &dataset_catalog::DatasetVerifyReport) {
    println!(
        "RES-0 dataset verify: {} ({})",
        report.dataset_dir, report.schema_version
    );
    println!(
        "catalog: {} {} ({}, generated {})",
        report.catalog.source,
        report.catalog.sha256,
        report.catalog.schema_version,
        report.catalog.generated_at
    );
    if let Some(path) = &report.catalog.path {
        println!("catalog path: {path}");
    }
    println!(
        "verified: {}, missing: {}, mismatch: {}, unpinned: {}, manifest warnings: {}, total bytes: {}",
        report.verified,
        report.missing,
        report.mismatch,
        report.unpinned,
        report.manifest_warnings,
        report.total_bytes
    );
    println!();
    println!(
        "{:<24} {:<8} {:>5} {:>12} first problem",
        "id", "status", "files", "bytes"
    );
    for entry in &report.entries {
        println!(
            "{:<24} {:<8} {:>5} {:>12} {}",
            entry.id,
            entry.status,
            entry.files,
            entry.bytes,
            entry.problems.first().map(String::as_str).unwrap_or("-")
        );
    }
    println!();
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
}

fn run_fetch(target: &Path, force: bool, json: bool) {
    match bfcl_fetch::fetch_bfcl_with_pins(
        target,
        bfcl_fetch::FetchSource::HuggingFace,
        &bfcl_fetch::Pins::pinned(),
        force,
    ) {
        Ok(report) => {
            if json {
                print_json(&report);
                return;
            }
            println!(
                "RES-0 BFCL fetch: {} ({})",
                report.target, report.schema_version
            );
            println!("source: {}", report.source);
            println!("revision: {}", report.revision);
            for file in &report.files {
                println!(
                    "{}: {} bytes, sha256 {}",
                    file.name, file.bytes, file.sha256
                );
            }
            println!(
                "SHA256SUMS written: {}, REVISION written: {}, forced: {}",
                report.sha256sums_written, report.revision_written, report.forced
            );
            println!("license: {}", report.license);
            println!("attestation: {}", report.attestation);
            for caveat in &report.caveats {
                println!("caveat: {caveat}");
            }
        }
        Err(error) => {
            eprintln!("BFCL fetch failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_tool_suite(args: &[String], json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let data_dir = match required_path_flag(args, "--bfcl-data", "tool suite") {
        Ok(path) => path,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let category = match value_flag(args, "--bfcl-category") {
        Ok(Some(value)) => match BfclCategory::parse(&value) {
            Some(category) => category,
            None => {
                eprintln!(
                    "invalid --bfcl-category `{value}`; expected simple, multiple, live-simple or parallel"
                );
                std::process::exit(2);
            }
        },
        Ok(None) => BfclCategory::Simple,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let predictions_path = match required_path_flag(args, "--predictions", "tool suite") {
        Ok(path) => path,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let sample = match usize_flag(args, "--sample", 30) {
        Ok(sample) => sample,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    if sample == 0 {
        eprintln!("--sample must be at least 1");
        std::process::exit(2);
    }
    let seed = match u64_flag(args, "--seed", 7) {
        Ok(seed) => seed,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let candidate_authoring = match value_flag(args, "--candidate-authoring") {
        Ok(Some(value)) => value,
        Ok(None) => tool_suite::DEFAULT_CANDIDATE_AUTHORING.to_string(),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let candidate_id = match value_flag(args, "--candidate-id") {
        Ok(value) => value,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };

    let dataset = match tool_suite::load_dataset_for_category(&data_dir, category) {
        Ok(dataset) => dataset,
        Err(error) => {
            eprintln!("tool suite failed to load {}: {error}", data_dir.display());
            std::process::exit(1);
        }
    };
    let predictions = match tool_suite::load_predictions(&predictions_path) {
        Ok(predictions) => predictions,
        Err(error) => {
            eprintln!(
                "tool suite failed to load predictions {}: {error}",
                predictions_path.display()
            );
            std::process::exit(1);
        }
    };
    let options = tool_suite::ToolSuiteOptions {
        sample,
        seed,
        candidate_authoring: candidate_authoring.clone(),
        candidate_id,
    };
    let report = match tool_suite::run(&dataset, &predictions, &options) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("tool suite failed: {error}");
            std::process::exit(1);
        }
    };

    if json {
        print_json(&report);
    }
    write_out(&report, out);
    write_tool_ledger_record(ledger, &report);
    if json {
        return;
    }

    println!(
        "RES-0 tool-call smoke: {} (category {}, matching_scope {}, {})",
        report.dataset.name,
        report.category,
        report.matching_scope,
        report
            .dataset
            .revision
            .as_deref()
            .unwrap_or("revision not supplied")
    );
    println!(
        "sample: {} requested, {} selected of {}, seed {}, coverage {:.3}",
        report.sample.requested,
        report.sample.selected,
        report.sample.available,
        report.sample.seed,
        report.sample.coverage
    );
    println!(
        "derived-matcher reachable: {}/{} ({} selected case(s) have no constructible schema-valid expected call; dataset expressible: {}/{})",
        report.sample.reachable,
        report.sample.selected,
        report.sample.inexpressible,
        report.dataset.expressible_cases,
        report.sample.available
    );
    println!(
        "derived oracle self-check: round-trip {}/{} expected calls, schema-valid {}/{} expected calls, semantic mismatches {}/{} cases",
        report.oracle.round_trip_passed,
        report.oracle.round_trip_total,
        report.oracle.official_valid_passed,
        report.oracle.official_valid_total,
        report.oracle.semantic_mismatch_cases,
        report.sample.available
    );
    println!(
        "dataset integrity: SHA256SUMS verified: {}; pinned revision verified: {} ({})",
        match report.dataset.sha256sums_verified {
            Some(true) => "yes",
            Some(false) => "no",
            None => "not supplied",
        },
        if report.dataset.pin_verified {
            "yes"
        } else {
            "no"
        },
        report.dataset.pinned_revision
    );
    println!(
        "baseline (no calls): {}/{}",
        report.baseline.passed, report.baseline.total
    );
    println!(
        "candidate: {}/{}",
        report.candidate.passed, report.candidate.total
    );
    println!("gain: {}", report.gain);
    println!("verifier: {}", report.verifier);
    println!(
        "claim_grade: {} (single-turn; anchor/transfer NOT_RUN)",
        report.claim_grade.as_str()
    );
    println!("decision: {}", report.decision.as_str());
    println!(
        "gold_visibility: {}, candidate_authoring: {}, contamination_status: {}",
        report.gold_visibility, report.candidate_authoring, report.contamination_status
    );
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
    if !report.deviations.is_empty() {
        println!("deviations: {}", report.deviations.join("; "));
    }
}

fn run_real(json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let case = fixtures::real_case();
    match real_smoke::run(&case) {
        Ok(report) => {
            if json {
                print_json(&report);
            }
            write_out(&report, out);
            write_ledger_record(
                ledger,
                suite_record_spec(
                    "real",
                    1,
                    report.claim_grade.as_str(),
                    report.decision.as_str(),
                    Vec::new(),
                ),
                &report,
            );
            if json {
                return;
            }
            println!(
                "RES-0 real smoke: {} ({}, {})",
                report.task_id, report.source, report.license
            );
            println!(
                "baseline: {} (exit {:?})",
                pass_label(report.baseline.passed),
                report.baseline.exit_code
            );
            println!(
                "candidate: {} (exit {:?})",
                pass_label(report.candidate.passed),
                report.candidate.exit_code
            );
            println!(
                "claim_grade: {} ({})",
                report.claim_grade.as_str(),
                report.scope
            );
            println!("decision: {}", report.decision.as_str());
        }
        Err(error) => {
            eprintln!("real smoke failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_shared_suite(json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let suite = fixtures::shared_suite();
    match shared_suite::run(&suite) {
        Ok(report) => {
            if json {
                print_json(&report);
            }
            write_out(&report, out);
            write_ledger_record(
                ledger,
                suite_record_spec(
                    "shared",
                    report.cases.len(),
                    report.claim_grade.as_str(),
                    report.decision.as_str(),
                    Vec::new(),
                ),
                &report,
            );
            if json {
                return;
            }
            let gate = suite_summary(&report.splits, Split::Gate);
            let anchor = suite_summary(&report.splits, Split::Anchor);
            let transfer = suite_summary(&report.splits, Split::Transfer);
            println!(
                "RES-0 shared-change suite: {} ({}, {} cases)",
                report.source,
                report.license,
                report.cases.len()
            );
            println!(
                "gate: {}/{} -> {}/{}",
                gate.baseline_passed, gate.total, gate.candidate_passed, gate.total
            );
            println!(
                "anchor: {}/{} -> {}/{} ({})",
                anchor.baseline_passed,
                anchor.total,
                anchor.candidate_passed,
                anchor.total,
                if report.anchor_measured {
                    if report.anchor_direction_only {
                        "distinct baseline, retention measured, direction-only"
                    } else {
                        "distinct baseline, retention measured"
                    }
                } else {
                    "retention NOT measured"
                }
            );
            println!(
                "transfer: {}/{} -> {}/{} (families: {}; {}disjoint from gate)",
                transfer.baseline_passed,
                transfer.total,
                transfer.candidate_passed,
                transfer.total,
                report.transfer_families.join(", "),
                if report.transfer_family_disjoint {
                    ""
                } else {
                    "NOT "
                }
            );
            println!(
                "candidate_digest: {}",
                report.candidate_digest.as_deref().unwrap_or("missing")
            );
            println!(
                "baseline_digest: {}",
                report.baseline_digest.as_deref().unwrap_or("missing")
            );
            println!(
                "verifier_receipt: {} ({})",
                report.verifier_receipt.as_deref().unwrap_or("missing"),
                report.verifier
            );
            println!(
                "anchor_manifest: {} ({}; sha256 {})",
                if report.anchor_manifest_matches_fixture {
                    "matches lock file"
                } else {
                    "MISMATCH"
                },
                report.anchor_manifest_scope,
                report
                    .anchor_manifest_sha256
                    .as_deref()
                    .unwrap_or("missing")
            );
            println!(
                "verifier_readonly_guard: {} ({})",
                report.verifier_readonly_guard, report.verifier_readonly_guard_method
            );
            println!(
                "verifier_execution: {} (candidate in verifier process: {}; scope: {})",
                report.verifier_execution,
                report.candidate_runs_in_verifier_process,
                report.verifier_isolation_scope
            );
            if !report.verifier_readonly_guard_failures.is_empty() {
                println!(
                    "verifier_readonly_guard_failures: {}",
                    report.verifier_readonly_guard_failures.join("; ")
                );
            }
            if !report.pin_failures.is_empty() {
                println!("pin_failures: {}", report.pin_failures.join("; "));
            }
            if !report.security_events.is_empty() {
                println!("security_events: {}", report.security_events.join("; "));
            }
            println!(
                "attestation: {}, evidence_level: {}",
                report.attestation, report.evidence_level
            );
            println!("c3_blockers: {}", report.c3_blockers.join("; "));
            if !report.c3_qualifiers.is_empty() {
                println!("c3_qualifiers: {}", report.c3_qualifiers.join("; "));
            }
            println!(
                "shared_change: {}, same_source: {}, independent_verifier: {}",
                report.shared_change, report.same_source, report.independent_verifier
            );
            println!("provenance: {}", report.provenance);
            if !report.fixture_notes.is_empty() {
                println!("fixture_notes (unverified): {}", report.fixture_notes);
            }
            println!(
                "claim_grade: {} ({})",
                report.claim_grade.as_str(),
                report.scope
            );
            println!("decision: {}", report.decision.as_str());
        }
        Err(error) => {
            eprintln!("shared suite failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_isolated_suite(json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let suite = fixtures::isolated_suite();
    match isolated_suite::run(&suite) {
        Ok(report) => {
            if json {
                print_json(&report);
            }
            write_out(&report, out);
            write_ledger_record(
                ledger,
                suite_record_spec(
                    "isolated",
                    report.cases.len(),
                    report.claim_grade.as_str(),
                    report.decision.as_str(),
                    Vec::new(),
                ),
                &report,
            );
            if json {
                return;
            }
            let gate = suite_summary(&report.splits, Split::Gate);
            let anchor = suite_summary(&report.splits, Split::Anchor);
            let transfer = suite_summary(&report.splits, Split::Transfer);
            println!(
                "RES-0 isolated suite: {} ({}, {} cases)",
                report.source,
                report.license,
                report.cases.len()
            );
            println!(
                "gate: {}/{} -> {}/{}",
                gate.baseline_passed, gate.total, gate.candidate_passed, gate.total
            );
            println!(
                "anchor: {}/{} -> {}/{} ({})",
                anchor.baseline_passed,
                anchor.total,
                anchor.candidate_passed,
                anchor.total,
                if report.anchor_measured {
                    if report.anchor_direction_only {
                        "distinct baseline, retention measured, direction-only"
                    } else {
                        "distinct baseline, retention measured"
                    }
                } else {
                    "retention NOT measured"
                }
            );
            println!(
                "transfer: {}/{} -> {}/{} (families: {}; {}disjoint from gate)",
                transfer.baseline_passed,
                transfer.total,
                transfer.candidate_passed,
                transfer.total,
                report.transfer_families.join(", "),
                if report.transfer_family_disjoint {
                    ""
                } else {
                    "NOT "
                }
            );
            println!(
                "candidate_digest: {}",
                report.candidate_digest.as_deref().unwrap_or("missing")
            );
            println!(
                "baseline_digest: {}",
                report.baseline_digest.as_deref().unwrap_or("missing")
            );
            println!(
                "verifier_receipt: {} ({})",
                report.verifier_receipt.as_deref().unwrap_or("missing"),
                report.verifier
            );
            println!(
                "anchor_manifest: {} ({}; sha256 {})",
                if report.anchor_manifest_matches_fixture {
                    "matches lock file"
                } else {
                    "MISMATCH"
                },
                report.anchor_manifest_scope,
                report
                    .anchor_manifest_sha256
                    .as_deref()
                    .unwrap_or("missing")
            );
            println!(
                "verifier_execution: {} (candidate in verifier process: {}; scope: {})",
                report.verifier_execution,
                report.candidate_runs_in_verifier_process,
                report.verifier_isolation_scope
            );
            println!("worker_protocol: {}", report.worker_protocol);
            if !report.pin_failures.is_empty() {
                println!("pin_failures: {}", report.pin_failures.join("; "));
            }
            println!(
                "attestation: {}, evidence_level: {}",
                report.attestation, report.evidence_level
            );
            println!(
                "c3_blockers: {}",
                if report.c3_blockers.is_empty() {
                    "none".to_string()
                } else {
                    report.c3_blockers.join("; ")
                }
            );
            if !report.c3_qualifiers.is_empty() {
                println!("c3_qualifiers: {}", report.c3_qualifiers.join("; "));
            }
            println!(
                "shared_change: {}, same_source: {}, independent_verifier: {}",
                report.shared_change, report.same_source, report.independent_verifier
            );
            println!("provenance: {}", report.provenance);
            if !report.fixture_notes.is_empty() {
                println!("fixture_notes (unverified): {}", report.fixture_notes);
            }
            println!(
                "claim_grade: {} ({})",
                report.claim_grade.as_str(),
                report.scope
            );
            println!("decision: {}", report.decision.as_str());
        }
        Err(error) => {
            eprintln!("isolated suite failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_selection_suite(args: &[String], json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let all = fixtures::isolated_candidates();
    let known = all
        .iter()
        .map(|candidate| candidate.id.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let only = match selection_filter(args) {
        Ok(only) => only,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let candidates: Vec<_> = all
        .into_iter()
        .filter(|candidate| only.is_none_or(|id| candidate.id == id))
        .collect();
    if candidates.is_empty() {
        eprintln!("no selection candidate matched; known ids: {known}");
        std::process::exit(2);
    }

    let suite = fixtures::isolated_suite();
    let rows = match selection_suite::run_selection_rows(&suite, &candidates) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("selection suite failed: {error}");
            std::process::exit(1);
        }
    };

    if json {
        print_json(&rows);
    }
    write_out(&rows, out);
    let selection_grade = summary::strongest_grade(rows.iter().map(|row| row.report.claim_grade));
    let selection_decision = summary::strongest_decision(
        rows.iter()
            .map(|row| (row.report.claim_grade, row.report.decision)),
    );
    let selection_candidates: Vec<LedgerCandidate> = rows
        .iter()
        .map(|row| LedgerCandidate {
            id: row.candidate_id.clone(),
            grade: row.report.claim_grade.as_str().to_string(),
            decision: row.report.decision.as_str().to_string(),
        })
        .collect();
    write_ledger_record(
        ledger,
        suite_record_spec(
            "selection",
            rows.first().map(|row| row.report.cases.len()).unwrap_or(0),
            &selection_grade,
            &selection_decision,
            selection_candidates,
        ),
        &rows,
    );
    if json {
        return;
    }

    let first = &rows[0].report;
    let baseline_gate = suite_summary(&first.splits, Split::Gate);
    let baseline_anchor = suite_summary(&first.splits, Split::Anchor);
    let baseline_transfer = suite_summary(&first.splits, Split::Transfer);
    println!(
        "RES-0 multi-candidate grade demo: {} candidate(s) through one isolated evaluator (baseline gate {}, anchor {}, transfer {})",
        rows.len(),
        suite_baseline_count(baseline_gate),
        suite_baseline_count(baseline_anchor),
        suite_baseline_count(baseline_transfer)
    );
    println!(
        "attestation: {}, evidence_level: {}; fixture_pins_verified: {}, candidate_pin_scope: {}",
        first.attestation,
        first.evidence_level,
        first.fixture_pins_verified,
        first.candidate_pin_scope
    );
    println!(
        "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
        "candidate", "gate", "anchor", "transfer", "grade", "decision"
    );
    for row in &rows {
        let gate = suite_summary(&row.report.splits, Split::Gate);
        let anchor = suite_summary(&row.report.splits, Split::Anchor);
        let transfer = suite_summary(&row.report.splits, Split::Transfer);
        let anchor_label = if row.report.anchor_measured {
            count(anchor)
        } else if row.report.anchor_same_code_cases > 0 {
            format!("{}*", count(anchor))
        } else {
            format!("{}?", count(anchor))
        };
        println!(
            "{:<12} {:>7} {:>8} {:>9} {:>7} {:>9}",
            row.candidate_id,
            count(gate),
            anchor_label,
            count(transfer),
            row.report.claim_grade.as_str(),
            row.report.decision.as_str()
        );
    }
    println!();
    println!("counts are candidate/total; every row uses the same cases and baseline");
    println!(
        "* anchor baseline equals candidate code (same-code sanity check, not retention); ? anchor not measured"
    );
    println!(
        "fixture pins are checked against the lock file; each candidate is an unpinned proposal (candidate_pin_scope=proposal_not_in_lock)"
    );
    println!(
        "multi-candidate grade discrimination demo only: no ranking, threshold, best-pick, or candidate generation; not model capability or a public benchmark"
    );
    println!(
        "filter with --candidate <id> or --selection-candidate <id>; use --json for full reports (JSON includes observed PIDs and wall time, so it is not byte-stable)"
    );
}

/// Parse the selection filter flags. A flag without a value is an error, and
/// conflicting values across `--candidate` and `--selection-candidate` are
/// rejected instead of silently keeping one of them.
fn selection_filter(args: &[String]) -> Result<Option<&str>, String> {
    let mut selected: Option<&str> = None;
    for flag in ["--candidate", "--selection-candidate"] {
        for (index, arg) in args.iter().enumerate() {
            if arg != flag {
                continue;
            }
            let Some(value) = args.get(index + 1).filter(|value| !value.starts_with("--")) else {
                return Err(format!("{flag} requires a candidate id"));
            };
            if let Some(existing) = selected
                && existing != value.as_str()
            {
                return Err(format!(
                    "conflicting candidate filters: {flag} {value} does not match {existing}"
                ));
            }
            selected = Some(value.as_str());
        }
    }
    Ok(selected)
}

fn run_real_suite(json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let suite = fixtures::combined_suite();
    match real_smoke::run_suite(&suite) {
        Ok(report) => {
            if json {
                print_json(&report);
            }
            write_out(&report, out);
            write_ledger_record(
                ledger,
                suite_record_spec(
                    "real",
                    report.cases.len(),
                    report.claim_grade.as_str(),
                    report.decision.as_str(),
                    Vec::new(),
                ),
                &report,
            );
            if json {
                return;
            }
            let gate = suite_summary(&report.splits, Split::Gate);
            let anchor = suite_summary(&report.splits, Split::Anchor);
            let transfer = suite_summary(&report.splits, Split::Transfer);
            println!(
                "RES-0 real suite: {} ({}, {} cases)",
                report.source,
                report.license,
                report.cases.len()
            );
            println!(
                "gate: {}/{} -> {}/{}",
                gate.baseline_passed, gate.total, gate.candidate_passed, gate.total
            );
            println!(
                "anchor: {}/{} -> {}/{} (same-code sanity check, not retention)",
                anchor.baseline_passed, anchor.total, anchor.candidate_passed, anchor.total
            );
            println!(
                "transfer: {}/{} -> {}/{} (runner smoke, not attributable transfer)",
                transfer.baseline_passed, transfer.total, transfer.candidate_passed, transfer.total
            );
            println!(
                "anchor measured: {} ({} same-code cases; regressions: {:?})",
                report.anchor_measured, report.anchor_same_code_cases, report.anchor_regressions
            );
            println!(
                "verifier: {} (independent: {}, same_source: {})",
                report.verification.verifier,
                report.verification.independent,
                report.verification.same_source
            );
            println!(
                "attribution: single_change={}, confounders={}",
                report.attribution.single_change,
                report.attribution.confounders.len()
            );
            println!(
                "claim_grade: {} ({})",
                report.claim_grade.as_str(),
                report.scope
            );
            println!("decision: {}", report.decision.as_str());
        }
        Err(error) => {
            eprintln!("real suite failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run_all(args: &[String], json: bool, out: Option<&Path>, ledger: Option<&Path>) {
    let tool_inputs = match parse_run_all_tool_inputs(args) {
        Ok(inputs) => inputs,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };

    let summary = match tool_inputs {
        None => summary::run_all(None),
        Some(inputs) => {
            let dataset = match tool_suite::load_dataset(&inputs.data_dir) {
                Ok(dataset) => dataset,
                Err(error) => {
                    eprintln!(
                        "run-all tool suite failed to load {}: {error}",
                        inputs.data_dir.display()
                    );
                    std::process::exit(1);
                }
            };
            let predictions = match tool_suite::load_predictions(&inputs.predictions) {
                Ok(predictions) => predictions,
                Err(error) => {
                    eprintln!(
                        "run-all tool suite failed to load predictions {}: {error}",
                        inputs.predictions.display()
                    );
                    std::process::exit(1);
                }
            };
            let options = tool_suite::ToolSuiteOptions {
                sample: inputs.sample,
                seed: inputs.seed,
                candidate_authoring: tool_suite::DEFAULT_CANDIDATE_AUTHORING.to_string(),
                candidate_id: None,
            };
            summary::run_all(Some(summary::ToolRun {
                dataset: &dataset,
                predictions: &predictions,
                options: &options,
            }))
        }
    };

    match summary {
        Ok(summary) => {
            if json {
                print_json(&summary);
            }
            write_out(&summary, out);
            write_ledger_summary(ledger, &summary);
            if json {
                return;
            }
            print_summary(&summary);
        }
        Err(error) => {
            eprintln!("run-all failed: {error}");
            std::process::exit(1);
        }
    }
}

struct RunAllToolInputs {
    data_dir: PathBuf,
    predictions: PathBuf,
    sample: usize,
    seed: u64,
}

/// Parse the optional tool flags for `--run-all`. Any tool flag requires both
/// `--bfcl-data` and `--tool-predictions`; a missing member is a usage error
/// (exit 2), never a silent `not_run` row.
fn parse_run_all_tool_inputs(args: &[String]) -> Result<Option<RunAllToolInputs>, String> {
    let tool_flags = [
        "--bfcl-data",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
    ];
    let requested = tool_flags
        .iter()
        .any(|flag| args.iter().any(|arg| arg == flag));
    if !requested {
        return Ok(None);
    }

    let data_dir = match path_flag(args, "--bfcl-data")? {
        Some(path) => path,
        None => return Err("--run-all with tool arguments requires --bfcl-data <dir>".to_string()),
    };
    let predictions = match path_flag(args, "--tool-predictions")? {
        Some(path) => path,
        None => {
            return Err(
                "--run-all with tool arguments requires --tool-predictions <path>".to_string(),
            );
        }
    };
    let sample = usize_flag(args, "--tool-sample", 30)?;
    if sample == 0 {
        return Err("--tool-sample must be at least 1".to_string());
    }
    let seed = u64_flag(args, "--tool-seed", 7)?;
    Ok(Some(RunAllToolInputs {
        data_dir,
        predictions,
        sample,
        seed,
    }))
}

fn print_summary(summary: &summary::DemoSummary) {
    println!(
        "RES-0 demo summary: {} suites ({})",
        summary.suites.len(),
        summary.schema_version
    );
    println!(
        "{:<10} {:<8} {:>6} {:>8} {:>9}  key caveat",
        "suite", "status", "cases", "grade", "decision"
    );
    for suite in &summary.suites {
        println!(
            "{:<10} {:<8} {:>6} {:>8} {:>9}  {}",
            suite.name,
            suite.status.as_deref().unwrap_or("-"),
            suite.case_count,
            suite.claim_grade,
            suite.decision,
            suite.caveats.first().map(String::as_str).unwrap_or("")
        );
    }
    for suite in &summary.suites {
        if let Some(candidates) = &suite.candidates {
            println!();
            println!("{} candidates:", suite.name);
            for candidate in candidates {
                println!(
                    "  {:<12} {:>7} {:>9}",
                    candidate.candidate_id, candidate.claim_grade, candidate.decision
                );
            }
        }
        if suite.name == "tool"
            && let Some(claim_scope) = &suite.claim_scope
        {
            println!(
                "{} scope: claim_scope={claim_scope}, evidence_level={}, dataset_revision={}, questions_sha256={}, possible_answer_sha256={}, predictions_sha256={}, dataset_pin_verified={}, gold_visibility={}, contamination_status={}",
                suite.name,
                suite.evidence_level.as_deref().unwrap_or("-"),
                suite.dataset_revision.as_deref().unwrap_or("-"),
                suite.questions_sha256.as_deref().unwrap_or("-"),
                suite.possible_answer_sha256.as_deref().unwrap_or("-"),
                suite.predictions_sha256.as_deref().unwrap_or("-"),
                suite
                    .dataset_pin_verified
                    .map(|verified| verified.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                suite.gold_visibility.as_deref().unwrap_or("-"),
                suite.contamination_status.as_deref().unwrap_or("-")
            );
        }
    }
    println!();
    println!("provenance: {}", summary.provenance.summary_line());
    for note in &summary.notes {
        println!("note: {note}");
    }
}

/// `--run-all` always runs every suite, so a candidate filter would be
/// silently ignored. Reject it instead of pretending it was applied. The
/// tool-suite-only flags are also rejected here: `--run-all` uses
/// `--tool-predictions`, `--tool-sample` and `--tool-seed` instead.
fn reject_run_all_filters(args: &[String]) -> Result<(), String> {
    for flag in ["--candidate", "--selection-candidate"] {
        if args.iter().any(|arg| arg == flag) {
            return Err(format!(
                "--run-all does not accept {flag}; it always runs every suite"
            ));
        }
    }
    for flag in [
        "--bfcl-category",
        "--predictions",
        "--sample",
        "--seed",
        "--candidate-authoring",
        "--candidate-id",
    ] {
        if args.iter().any(|arg| arg == flag) {
            return Err(format!(
                "--run-all does not accept {flag}; use --tool-predictions/--tool-sample/--tool-seed for the optional tool suite"
            ));
        }
    }
    Ok(())
}

/// Every flag accepted by this demo. Unknown flags and the `--flag=value`
/// form are usage errors: silently falling through to the default toy run
/// makes a typo look like a successful command.
const KNOWN_FLAGS: &[&str] = &[
    "--audit-report",
    "--bfcl-category",
    "--bfcl-data",
    "--candidate",
    "--candidate-authoring",
    "--candidate-id",
    "--compare",
    "--dataset-dir",
    "--fail-fast",
    "--fail-on-regression",
    "--fetch-all-datasets",
    "--fetch-bfcl",
    "--fetch-dataset",
    "--force",
    "--from",
    "--history",
    "--isolated-suite",
    "--json",
    "--ledger",
    "--list-datasets",
    "--out",
    "--predictions",
    "--real",
    "--real-suite",
    "--res1-anchor-manifest",
    "--res1-anchor-sim",
    "--res1-check",
    "--res1-plan",
    "--run-all",
    "--sample",
    "--seed",
    "--selection-candidate",
    "--selection-suite",
    "--shared-suite",
    "--stats",
    "--suite",
    "--to",
    "--tool-predictions",
    "--tool-sample",
    "--tool-seed",
    "--tool-suite",
    "--verify-datasets",
];

fn reject_unknown_args(args: &[String]) -> Result<(), String> {
    for arg in args {
        if !arg.starts_with("--") {
            continue;
        }
        if arg.contains('=') {
            return Err(format!(
                "unsupported flag syntax `{arg}`; pass the value as a separate argument"
            ));
        }
        if !KNOWN_FLAGS.contains(&arg.as_str()) {
            return Err(format!("unknown flag `{arg}`"));
        }
    }
    Ok(())
}

/// Parse `<flag> <path>`. A flag without a value, or two different paths for
/// the same flag, exits the caller with code 2. Used for `--out`, `--ledger`
/// and `--history`.
fn path_flag(args: &[String], flag: &str) -> Result<Option<PathBuf>, String> {
    path_flag_named(args, flag, "file path")
}

/// Parse a path-valued flag whose argument is a directory, so a missing value
/// reports the expected kind instead of the generic "file path" wording.
fn directory_flag(args: &[String], flag: &str) -> Result<Option<PathBuf>, String> {
    path_flag_named(args, flag, "directory path")
}

fn path_flag_named(
    args: &[String],
    flag: &str,
    expected_kind: &str,
) -> Result<Option<PathBuf>, String> {
    let mut path: Option<PathBuf> = None;
    for (index, arg) in args.iter().enumerate() {
        if arg != flag {
            continue;
        }
        let Some(value) = args
            .get(index + 1)
            .filter(|value| !value.is_empty() && !value.starts_with("--"))
        else {
            return Err(format!("{flag} requires a {expected_kind}"));
        };
        let value = PathBuf::from(value);
        if let Some(existing) = &path
            && existing != &value
        {
            return Err(format!(
                "conflicting {flag} values: {} and {}",
                existing.display(),
                value.display()
            ));
        }
        path = Some(value);
    }
    Ok(path)
}

/// Parse `<flag> <value>` for a non-path string flag. A flag without a value,
/// an empty value, or two different values for the same flag is an error.
/// Used for `--suite`, `--from` and `--to`.
fn value_flag(args: &[String], flag: &str) -> Result<Option<String>, String> {
    let mut value: Option<String> = None;
    for (index, arg) in args.iter().enumerate() {
        if arg != flag {
            continue;
        }
        let Some(candidate) = args
            .get(index + 1)
            .filter(|candidate| !candidate.is_empty() && !candidate.starts_with("--"))
        else {
            return Err(format!("{flag} requires a value"));
        };
        if let Some(existing) = &value
            && existing != candidate
        {
            return Err(format!(
                "conflicting {flag} values: {existing} and {candidate}"
            ));
        }
        value = Some(candidate.clone());
    }
    Ok(value)
}

fn required_path_flag(args: &[String], flag: &str, context: &str) -> Result<PathBuf, String> {
    match path_flag(args, flag)? {
        Some(path) => Ok(path),
        None => Err(format!("{context} requires {flag} <path>")),
    }
}

fn usize_flag(args: &[String], flag: &str, default: usize) -> Result<usize, String> {
    match value_flag(args, flag)? {
        Some(value) => value
            .parse::<usize>()
            .map_err(|_| format!("{flag} requires a non-negative integer, got {value}")),
        None => Ok(default),
    }
}

fn u64_flag(args: &[String], flag: &str, default: u64) -> Result<u64, String> {
    match value_flag(args, flag)? {
        Some(value) => value
            .parse::<u64>()
            .map_err(|_| format!("{flag} requires a non-negative integer, got {value}")),
        None => Ok(default),
    }
}

/// `--out` rewrites its target while `--ledger` appends to its target, so a
/// shared path produces one file that is neither valid JSON nor valid JSONL.
/// Compare lexical paths first (the file may not exist yet), then resolved
/// parent plus file name so `dir/a` and `dir/./a` still collide.
fn same_file_target(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    match (resolved_target(left), resolved_target(right)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn resolved_target(path: &Path) -> Option<PathBuf> {
    // Both files may already exist; comparing their full canonical paths also
    // catches symlink aliases. Otherwise resolve the parent (which must exist
    // for `--out`/`--ledger` to succeed) and keep the final file name.
    if let Ok(resolved) = fs::canonicalize(path) {
        return Some(resolved);
    }
    let file_name = path.file_name()?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    fs::canonicalize(parent)
        .ok()
        .map(|parent| parent.join(file_name))
}

/// Flags that select or filter a suite run. `--history` and `--compare` are
/// read-only, so any of these together with them is a usage error instead of
/// silently running a suite and ignoring the existing ledger.
const SUITE_FLAGS: [&str; 19] = [
    "--run-all",
    "--isolated-suite",
    "--selection-suite",
    "--shared-suite",
    "--real-suite",
    "--real",
    "--candidate",
    "--selection-candidate",
    "--tool-suite",
    "--bfcl-category",
    "--bfcl-data",
    "--predictions",
    "--sample",
    "--seed",
    "--candidate-authoring",
    "--candidate-id",
    "--tool-predictions",
    "--tool-sample",
    "--tool-seed",
];

/// `--tool-suite` reads external data and predictions only; any other suite
/// selector would be silently ignored, so reject it. `--ledger` is allowed:
/// the tool report is appended as one `tool` record. The `--tool-*` flags are
/// reserved for `--run-all`.
fn tool_conflict(args: &[String]) -> Option<&'static str> {
    [
        "--run-all",
        "--isolated-suite",
        "--selection-suite",
        "--shared-suite",
        "--real-suite",
        "--real",
        "--candidate",
        "--selection-candidate",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
    ]
    .into_iter()
    .find(|flag| args.iter().any(|arg| arg == flag))
}

/// Flags that would run or write something other than the fetch target.
/// `--fetch-bfcl` is a standalone acquisition command: suite selection,
/// ledger/compare/out and compare filters would be silently ignored, so they
/// are usage errors (exit 2) instead.
fn fetch_conflict(args: &[String]) -> Option<&'static str> {
    [
        "--run-all",
        "--isolated-suite",
        "--selection-suite",
        "--shared-suite",
        "--real-suite",
        "--real",
        "--candidate",
        "--selection-candidate",
        "--tool-suite",
        "--bfcl-category",
        "--bfcl-data",
        "--predictions",
        "--sample",
        "--seed",
        "--candidate-authoring",
        "--candidate-id",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
        "--ledger",
        "--compare",
        "--history",
        "--out",
        "--suite",
        "--from",
        "--to",
        "--fail-on-regression",
        "--list-datasets",
        "--fetch-dataset",
        "--dataset-dir",
    ]
    .into_iter()
    .find(|flag| args.iter().any(|arg| arg == flag))
}

/// `--list-datasets` only reads the dataset catalog (embedded by default, or
/// the test/development environment override); every flag that would run a
/// suite, write a file, fetch data or request `--fetch-dataset` is a usage
/// error (exit 2).
fn list_conflict(args: &[String]) -> Option<&'static str> {
    [
        "--run-all",
        "--isolated-suite",
        "--selection-suite",
        "--shared-suite",
        "--real-suite",
        "--real",
        "--candidate",
        "--selection-candidate",
        "--tool-suite",
        "--bfcl-category",
        "--bfcl-data",
        "--predictions",
        "--sample",
        "--seed",
        "--candidate-authoring",
        "--candidate-id",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
        "--ledger",
        "--compare",
        "--history",
        "--out",
        "--suite",
        "--from",
        "--to",
        "--fail-on-regression",
        "--fetch-bfcl",
        "--fetch-dataset",
        "--dataset-dir",
    ]
    .into_iter()
    .find(|flag| args.iter().any(|arg| arg == flag))
}

/// `--fetch-dataset` is a standalone acquisition command; suite runs,
/// ledger/compare/out, the BFCL fetcher and list mode are usage errors.
fn dataset_fetch_conflict(args: &[String]) -> Option<&'static str> {
    [
        "--run-all",
        "--isolated-suite",
        "--selection-suite",
        "--shared-suite",
        "--real-suite",
        "--real",
        "--candidate",
        "--selection-candidate",
        "--tool-suite",
        "--bfcl-category",
        "--bfcl-data",
        "--predictions",
        "--sample",
        "--seed",
        "--candidate-authoring",
        "--candidate-id",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
        "--ledger",
        "--compare",
        "--history",
        "--out",
        "--suite",
        "--from",
        "--to",
        "--fail-on-regression",
        "--fetch-bfcl",
        "--list-datasets",
    ]
    .into_iter()
    .find(|flag| args.iter().any(|arg| arg == flag))
}

/// `--fetch-all-datasets` is a standalone acquisition command; suite runs,
/// ledger/compare/out, the other fetch and list modes, and candidate filters
/// would be silently ignored, so they are usage errors (exit 2). `--force`
/// and `--fail-fast` are accepted and handled separately.
fn fetch_all_conflict(args: &[String]) -> Option<&'static str> {
    [
        "--run-all",
        "--isolated-suite",
        "--selection-suite",
        "--shared-suite",
        "--real-suite",
        "--real",
        "--candidate",
        "--selection-candidate",
        "--tool-suite",
        "--bfcl-category",
        "--bfcl-data",
        "--predictions",
        "--sample",
        "--seed",
        "--candidate-authoring",
        "--candidate-id",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
        "--ledger",
        "--compare",
        "--history",
        "--out",
        "--suite",
        "--from",
        "--to",
        "--fail-on-regression",
        "--list-datasets",
        "--fetch-dataset",
        "--fetch-bfcl",
        "--verify-datasets",
    ]
    .into_iter()
    .find(|flag| args.iter().any(|arg| arg == flag))
}

/// `--verify-datasets` is read-only; every suite, fetch, ledger/compare/out
/// and candidate flag would be silently ignored, so they are usage errors.
fn verify_conflict(args: &[String]) -> Option<&'static str> {
    [
        "--run-all",
        "--isolated-suite",
        "--selection-suite",
        "--shared-suite",
        "--real-suite",
        "--real",
        "--candidate",
        "--selection-candidate",
        "--tool-suite",
        "--bfcl-category",
        "--bfcl-data",
        "--predictions",
        "--sample",
        "--seed",
        "--candidate-authoring",
        "--candidate-id",
        "--tool-predictions",
        "--tool-sample",
        "--tool-seed",
        "--ledger",
        "--compare",
        "--history",
        "--out",
        "--suite",
        "--from",
        "--to",
        "--fail-on-regression",
        "--list-datasets",
        "--fetch-dataset",
        "--fetch-bfcl",
        "--fetch-all-datasets",
    ]
    .into_iter()
    .find(|flag| args.iter().any(|arg| arg == flag))
}

fn history_conflict(args: &[String]) -> Option<&'static str> {
    SUITE_FLAGS
        .into_iter()
        .find(|&flag| args.iter().any(|arg| arg == flag))
}

/// `--audit-report` is a standalone read-only command. Every flag that would
/// run a suite, fetch data, or write a file is a usage error (exit 2) instead
/// of being silently ignored.
const AUDIT_CONFLICT_FLAGS: &[&str] = &[
    "--run-all",
    "--isolated-suite",
    "--selection-suite",
    "--shared-suite",
    "--real-suite",
    "--real",
    "--candidate",
    "--selection-candidate",
    "--tool-suite",
    "--bfcl-category",
    "--bfcl-data",
    "--predictions",
    "--sample",
    "--seed",
    "--candidate-authoring",
    "--candidate-id",
    "--tool-predictions",
    "--tool-sample",
    "--tool-seed",
    "--ledger",
    "--compare",
    "--history",
    "--out",
    "--suite",
    "--from",
    "--to",
    "--fail-on-regression",
    "--fetch-bfcl",
    "--fetch-dataset",
    "--fetch-all-datasets",
    "--dataset-dir",
    "--list-datasets",
    "--verify-datasets",
    "--force",
    "--fail-fast",
];

fn audit_conflict(args: &[String]) -> Option<&'static str> {
    AUDIT_CONFLICT_FLAGS
        .iter()
        .copied()
        .find(|flag| args.iter().any(|arg| arg == flag))
}

/// `--stats` is a standalone read-only command. Only `--json` may accompany
/// it; every other known flag would either run a suite, write a file, fetch
/// data or read a different report, so it is a usage error (exit 2).
fn stats_conflict(args: &[String]) -> Option<&'static str> {
    KNOWN_FLAGS
        .iter()
        .copied()
        .find(|&flag| flag != "--stats" && flag != "--json" && args.iter().any(|arg| arg == flag))
}

/// `--res1-plan` is a standalone read-only command. Only `--json` may
/// accompany it; every other known flag would run a suite, write a file, fetch
/// data or read a different report, so it is a usage error (exit 2).
fn res1_plan_conflict(args: &[String]) -> Option<&'static str> {
    KNOWN_FLAGS.iter().copied().find(|&flag| {
        flag != "--res1-plan" && flag != "--json" && args.iter().any(|arg| arg == flag)
    })
}

/// `--res1-check` is a standalone read-only command. Only `--json` may
/// accompany it; every other known flag would run a suite, write a file, fetch
/// data or read a different report, so it is a usage error (exit 2).
fn res1_check_conflict(args: &[String]) -> Option<&'static str> {
    KNOWN_FLAGS.iter().copied().find(|&flag| {
        flag != "--res1-check" && flag != "--json" && args.iter().any(|arg| arg == flag)
    })
}

/// `--res1-anchor-manifest` is a standalone read-only command. Only `--json`
/// may accompany it; every other known flag would run a suite, write a file,
/// fetch data or read a different report, so it is a usage error (exit 2).
fn res1_anchor_manifest_conflict(args: &[String]) -> Option<&'static str> {
    KNOWN_FLAGS.iter().copied().find(|&flag| {
        flag != "--res1-anchor-manifest" && flag != "--json" && args.iter().any(|arg| arg == flag)
    })
}

/// `--res1-anchor-sim` is a standalone read-only command. Only `--json` may
/// accompany it; every other known flag would run a suite, write a file, fetch
/// data or read a different report, so it is a usage error (exit 2).
fn res1_anchor_sim_conflict(args: &[String]) -> Option<&'static str> {
    KNOWN_FLAGS.iter().copied().find(|&flag| {
        flag != "--res1-anchor-sim" && flag != "--json" && args.iter().any(|arg| arg == flag)
    })
}

/// `--res1-check` takes exactly one path value and no positional arguments.
fn res1_check_extra_positional(args: &[String]) -> Option<&str> {
    extra_positional_after(args, "--res1-check")
}

/// `--res1-plan` takes exactly one path value and no positional arguments.
/// `--res1-plan plan.json extra.json` must be a usage error instead of
/// silently reading only the first path. Every non-flag argument is a value
/// only when it directly follows `--res1-plan`.
fn res1_plan_extra_positional(args: &[String]) -> Option<&str> {
    extra_positional_after(args, "--res1-plan")
}

/// `--res1-anchor-manifest` takes exactly one path value and no positional
/// arguments.
fn res1_anchor_manifest_extra_positional(args: &[String]) -> Option<&str> {
    extra_positional_after(args, "--res1-anchor-manifest")
}

/// `--res1-anchor-sim` takes exactly one path value and no positional
/// arguments.
fn res1_anchor_sim_extra_positional(args: &[String]) -> Option<&str> {
    extra_positional_after(args, "--res1-anchor-sim")
}

fn extra_positional_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == flag {
            index += 2;
            continue;
        }
        if !arg.starts_with("--") {
            return Some(arg);
        }
        index += 1;
    }
    None
}

fn run_audit_report(path: &Path, json: bool) {
    let report = match claim_audit::audit_path(path) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("claim audit failed: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&report);
    } else {
        print_claim_audit(&report);
    }
    if report.has_violation() {
        std::process::exit(1);
    }
}

fn run_res1_plan(path: &Path, json: bool) {
    let report = match res1_plan::plan_path(path) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("RES-1 plan failed: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&report);
    } else {
        print_res1_plan(&report);
    }
}

fn run_res1_check(path: &Path, json: bool) {
    let report = match res1_check::check_path(path) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("RES-1 check failed: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&report);
    } else {
        print_res1_check(&report);
    }
    if !report.valid {
        std::process::exit(1);
    }
}

fn run_res1_anchor_manifest(path: &Path, json: bool) {
    let report = match res1_anchor_manifest::manifest_path(path) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("RES-1 anchor manifest failed: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&report);
    } else {
        print_res1_anchor_manifest(&report);
    }
    if report.manifests.iter().any(|manifest| !manifest.is_ok()) {
        std::process::exit(1);
    }
}

fn print_res1_anchor_manifest(report: &res1_anchor_manifest::ManifestReport) {
    println!(
        "RES-1 anchor manifest: {} ({})",
        report.source, report.schema_version
    );
    println!(
        "frame: {}; frame_digest: {}",
        report.frame_id, report.frame_digest
    );
    for manifest in &report.manifests {
        let families = if manifest.families.is_empty() {
            "-".to_string()
        } else {
            manifest.families.join(",")
        };
        let overlaps = if manifest.disjointness.is_empty() {
            "-".to_string()
        } else {
            manifest
                .disjointness
                .iter()
                .map(|entry| format!("{}:{}", entry.split_id, entry.task_overlap_count))
                .collect::<Vec<_>>()
                .join(",")
        };
        println!(
            "n={} status={} available={} families={} overlap={}",
            manifest.n, manifest.status, manifest.available_n, families, overlaps
        );
    }
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
    println!();
    println!(
        "deterministic selection only: not a measurement, not a statistical proof, and not an owner signature"
    );
}

fn run_res1_anchor_sim(path: &Path, json: bool) {
    let report = match res1_anchor_sim::sim_path(path) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("RES-1 anchor simulation failed: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&report);
    } else {
        print_res1_anchor_sim(&report);
    }
}

fn print_res1_anchor_sim(report: &res1_anchor_sim::SimReport) {
    println!(
        "RES-1 anchor simulation: {} ({})",
        report.source, report.schema_version
    );
    println!("request_digest: {}", report.request_digest);
    for cell in &report.cells {
        println!(
            "n={} delta={}pp rule={} model={} reject={:.4} c1={:.4} c2={:.4} mean_point={:.2}pp mean_upper={:.2}pp status={}",
            cell.n,
            cell.delta_pp,
            cell.rule,
            cell.model_id,
            cell.reject_rate,
            cell.c1_rate,
            cell.c2_rate,
            cell.mean_point_pp,
            cell.mean_upper_pp,
            cell.status
        );
    }
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
    println!();
    println!(
        "simulation of injected models only: not a measurement, not a power proof, and not an owner-signed threshold"
    );
}

fn print_res1_check(report: &res1_check::CheckReport) {
    let errors = report
        .findings
        .iter()
        .filter(|finding| finding.severity == "error")
        .count();
    let warnings = report.findings.len() - errors;
    println!("RES-1 check: {} ({})", report.source, report.schema_version);
    println!("request_digest: {}", report.request_digest);
    println!(
        "valid: {}; claim_family: {}; profile: {}; declared_grade: {}; effective_grade: {}",
        report.valid,
        report.claim_family,
        report.profile,
        report.declared_grade,
        report.effective_grade
    );
    println!("caps: {}", report.caps.len());
    println!(
        "findings: {} (errors {errors}, warnings {warnings})",
        report.findings.len()
    );
    for cap in &report.caps {
        println!("cap: {} -> {} ({})", cap.dimension, cap.cap, cap.reason);
    }
    for finding in &report.findings {
        println!(
            "{}: {} {} {}",
            finding.severity, finding.code, finding.path, finding.message
        );
    }
    println!(
        "defeaters: total {} (active {}, defeated {}, unresolved {})",
        report.defeater_summary.total,
        report.defeater_summary.active,
        report.defeater_summary.defeated,
        report.defeater_summary.unresolved
    );
    if let Some(re_grade) = &report.re_grade {
        println!(
            "re_grade: {} -> {} ({}, rule {})",
            re_grade.from, re_grade.to, re_grade.status, re_grade.rule_version
        );
    }
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
    println!();
    println!(
        "mechanical check only: not evidence verification, not grade certification, not an owner signature"
    );
}

fn run_stats(path: &Path, json: bool) {
    let report = match stats::stats_path(path) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("stats failed: {error}");
            std::process::exit(1);
        }
    };
    if json {
        print_json(&report);
    } else {
        print_stats(&report);
    }
}

fn print_res1_plan(report: &res1_plan::PlanReport) {
    let results = &report.results;
    println!("RES-1 plan: {} ({})", report.source, report.schema_version);
    println!("request_digest: {}", report.request_digest);
    println!(
        "endpoint {}; alpha {:.4}; power {:.2}; margin {:.2}pp; discordance {:.4}; delta {:+.2}pp; gate {}; anchor {}; platform {}; sealed {}",
        results.endpoint,
        results.alpha,
        results.power,
        results.margin_pp,
        results.mcnemar.discordance,
        results.mcnemar.delta_pp,
        results.mcnemar.gate_n,
        results.zero_event.anchor_n,
        results.ceiling.platform,
        results.ceiling.sealed_enforcement
    );
    println!();
    println!(
        "zero-event exact upper bounds (0 events, alpha {:.4}):",
        results.alpha
    );
    println!("{:>5} {:>12} {:>12}", "n", "one-sided", "two-sided");
    for (one, two) in results
        .zero_event
        .one_sided_upper_bounds
        .iter()
        .zip(&results.zero_event.two_sided_upper_bounds)
    {
        println!(
            "{:>5} {:>11.2}% {:>11.2}%",
            one.n,
            one.upper * 100.0,
            two.upper * 100.0
        );
    }
    match (
        results.zero_event.anchor_one_sided_upper,
        results.zero_event.anchor_two_sided_upper,
    ) {
        (Some(one), Some(two)) => println!(
            "anchor_n={}: one-sided {:.2}%, two-sided {:.2}%",
            results.zero_event.anchor_n,
            one * 100.0,
            two * 100.0
        ),
        _ => println!("anchor_n=0: no anchor bound"),
    }
    println!(
        "required n for margin {:.2}pp: one-sided {}, two-sided {}",
        results.zero_event.required_n_for_margin.margin_pp,
        results.zero_event.required_n_for_margin.one_sided,
        results.zero_event.required_n_for_margin.two_sided
    );
    println!();
    println!("exact McNemar (two-sided, binary only):");
    match results.mcnemar.status.as_str() {
        "calculated" => {
            println!(
                "min discordant all-same-direction: {} (p={:.5})",
                results.mcnemar.min_discordant.unwrap_or(0),
                results.mcnemar.min_discordant_p.unwrap_or(f64::NAN)
            );
            println!(
                "gate {} x discordance {} -> expected m={:.2}, assumed m={}, pi={:.4}",
                results.mcnemar.gate_n,
                results.mcnemar.discordance,
                results.mcnemar.expected_discordant,
                results.mcnemar.assumed_discordant,
                results.mcnemar.assumed_direction_probability.unwrap_or(0.5)
            );
            println!(
                "reject threshold: {}; conditional power {:.4} (target {:.2}); underpowered: {}",
                results
                    .mcnemar
                    .reject_threshold
                    .map_or_else(|| "none".to_string(), |value| value.to_string()),
                results.mcnemar.conditional_power.unwrap_or(0.0),
                results.mcnemar.target_power,
                if results.mcnemar.underpowered == Some(true) {
                    "yes"
                } else {
                    "no"
                }
            );
            match results.mcnemar.min_detectable_delta_pp {
                Some(value) => println!("min detectable delta at target power: {value:.2}pp"),
                None => println!("min detectable delta at target power: unreachable at this m"),
            }
        }
        _ => println!("not applicable: exact McNemar planning is for a binary endpoint"),
    }
    println!();
    println!("TOST / one-sided non-inferiority (normal approximation):");
    println!("status: {}", results.tost.status);
    match (
        results.tost.tost_sample_size,
        results.tost.non_inferiority_sample_size,
    ) {
        (Some(tost), Some(non_inferiority)) => println!(
            "sigma_d={:.4} (proportion), margin={:.2}pp -> TOST {} pairs, one-sided non-inferiority {} pairs",
            results.tost.sigma_d.unwrap_or(0.0),
            results.tost.margin_pp,
            tost,
            non_inferiority
        ),
        _ => println!(
            "sample sizes not computed; missing fields: {}",
            if results.tost.missing_fields.is_empty() {
                "-".to_string()
            } else {
                results.tost.missing_fields.join(", ")
            }
        ),
    }
    println!();
    println!(
        "Holm family (transfer_edges={}):",
        results.holm.transfer_edges
    );
    match (
        results.holm.alpha_per_test,
        results.holm.min_discordant,
        results.holm.min_discordant_p,
    ) {
        (Some(alpha), Some(min_discordant), Some(min_p)) => println!(
            "alpha per test {:.6}; exact McNemar min discordant {} (p={:.5})",
            alpha, min_discordant, min_p
        ),
        (Some(alpha), _, _) => println!(
            "alpha per test {:.6}; {} (p-value source: {})",
            alpha,
            if results.holm.status == "alpha_only" {
                "continuous endpoint: no exact McNemar minimum; preregister a randomization/bootstrap p-value"
            } else {
                "no exact McNemar minimum reported"
            },
            results.holm.p_value_method.as_deref().unwrap_or("-")
        ),
        _ => println!("n/a: no transfer edges in the family"),
    }
    println!();
    println!("ceiling:");
    println!(
        "platform {}; max claim grade (upper bound): {}; claim_scope: {}; calculator_certifies: {}",
        results.ceiling.platform,
        results
            .ceiling
            .max_claim_grade
            .as_deref()
            .unwrap_or("not determined"),
        results.ceiling.claim_scope.as_deref().unwrap_or("-"),
        results.ceiling.calculator_certifies
    );
    println!(
        "sealed_enforcement {} -> C3 blocked: {}",
        results.ceiling.sealed_enforcement, results.ceiling.sealed_blocks_c3
    );
    println!(
        "required before C2: {}",
        results.ceiling.required_before_c2.join("; ")
    );
    println!(
        "required before C3: {}",
        results.ceiling.required_before_c3.join("; ")
    );
    println!();
    for warning in &results.warnings {
        println!("warning: {warning}");
    }
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
    println!();
    println!("planning only: not a measurement, not a claim, and not an owner signature");
}

fn print_stats(report: &stats::StatsReport) {
    println!("RES-0 stats: {} ({})", report.source, report.report_schema);
    println!(
        "bootstrap: {} paired resamples, seed {} (deterministic)",
        report.bootstrap_iterations, report.bootstrap_seed
    );
    println!();
    println!(
        "{:<10} {:<10} {:<8} {:>4} {:>7} {:>9} {:>9} {:>8} {:<18} {:<18} {:<18} {:>10} {:>4} {:>4}",
        "suite",
        "candidate",
        "split",
        "n",
        "missing",
        "base pass",
        "cand pass",
        "delta",
        "baseline 95% CI",
        "candidate 95% CI",
        "delta 95% CI",
        "McNemar p",
        "b",
        "c"
    );
    for entry in &report.entries {
        println!(
            "{:<10} {:<10} {:<8} {:>4} {:>7} {:>9} {:>9} {:>8} {:<18} {:<18} {:<18} {:>10} {:>4} {:>4}",
            entry.suite,
            entry.candidate_id.as_deref().unwrap_or("-"),
            entry.split,
            entry.n,
            entry.missing,
            format!("{}/{}", entry.baseline_passed, entry.n),
            format!("{}/{}", entry.candidate_passed, entry.n),
            format_signed_delta(entry.delta),
            format_ci(entry.baseline_ci),
            format_ci(entry.candidate_ci),
            format_ci(entry.delta_ci),
            format_p_value(entry.mcnemar_p),
            entry.discordant.b,
            entry.discordant.c,
        );
    }
    println!();
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
}

fn format_signed_delta(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_string(), |value| format!("{value:+.3}"))
}

fn format_ci(ci: Option<[f64; 2]>) -> String {
    ci.map_or_else(
        || "-".to_string(),
        |[lower, upper]| format!("[{lower:.3}, {upper:.3}]"),
    )
}

/// McNemar p values below `1e-4` print as `<0.0001` rather than `0.0000`, so a
/// genuinely tiny p is not mistaken for exactly zero.
fn format_p_value(value: f64) -> String {
    if value < 1e-4 {
        "<0.0001".to_string()
    } else {
        format!("{value:.4}")
    }
}

fn print_claim_audit(report: &claim_audit::AuditReport) {
    println!(
        "RES-0 claim audit: {} ({})",
        report.source, report.report_schema
    );
    println!(
        "entries: {}, clean {}, mechanism_only {}, insufficient {}, violation {}",
        report.counts.total,
        report.counts.clean,
        report.counts.mechanism_only,
        report.counts.insufficient,
        report.counts.violation
    );
    println!();
    println!("{:<12} {:<6} {:<16} reasons", "suite", "grade", "status");
    for entry in &report.entries {
        let first = entry.reasons.first().map(String::as_str).unwrap_or("-");
        println!(
            "{:<12} {:<6} {:<16} {}",
            entry.suite, entry.claim_grade, entry.status, first
        );
        for reason in entry.reasons.iter().skip(1) {
            println!("{:<36}{}", "", reason);
        }
    }
    println!();
    for caveat in &report.caveats {
        println!("caveat: {caveat}");
    }
}

/// `--compare` reads an existing ledger only; suite runs, `--ledger`,
/// `--history` and `--out` would either write or run something else.
fn compare_conflict(args: &[String]) -> Option<&'static str> {
    for flag in ["--ledger", "--history", "--out"] {
        if args.iter().any(|arg| arg == flag) {
            return Some(flag);
        }
    }
    history_conflict(args)
}

fn run_compare(
    path: &Path,
    suite: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
    json: bool,
    fail_on_regression: bool,
) {
    let comparisons = match compare::load_and_compare(path, suite, from, to) {
        Ok(comparisons) => comparisons,
        Err(error) => {
            eprintln!("failed to compare --compare {}: {error}", path.display());
            std::process::exit(error.exit_code());
        }
    };
    let report = compare::CompareReport::new(comparisons);
    if json {
        print_json(&report);
    } else {
        print_compare(&report);
    }
    if fail_on_regression && report.fail_closed() {
        if report.has_not_comparable() {
            eprintln!(
                "--fail-on-regression: at least one comparison is not comparable; refusing to treat it as regression-free"
            );
        }
        std::process::exit(1);
    }
}

fn is_mechanism_evidence(level: &str) -> bool {
    matches!(level, "mechanism_demo" | "synthetic_mechanism_demo")
}

/// Human table: suite / from / to / cases / grade change / decision change /
/// regressions, followed by per-candidate rows when the records carry any.
/// A not-comparable pair is shown with its reasons and is never labelled
/// improved or regressed.
fn print_compare(report: &compare::CompareReport) {
    println!(
        "{:<10} {:<12} {:<12} {:>14} {:<28} {:<34} regressions",
        "suite", "from", "to", "cases", "grade change", "decision change"
    );
    for comparison in &report.comparisons {
        println!(
            "{:<10} {:<12} {:<12} {:>14} {:<28} {:<34} {}",
            comparison.suite,
            short_run_id(&comparison.from_run_id),
            short_run_id(&comparison.to_run_id),
            format!(
                "{} -> {}",
                comparison.case_count.from, comparison.case_count.to
            ),
            comparison.claim_grade.label(),
            comparison.decision.label(),
            if comparison.regressions.is_empty() {
                "-".to_string()
            } else {
                comparison.regressions.join("; ")
            }
        );
        if comparison.from_measurement_id != comparison.to_measurement_id {
            println!(
                "  measurement: {} -> {} (different)",
                short_run_id(&comparison.from_measurement_id),
                short_run_id(&comparison.to_measurement_id)
            );
        }
        if comparison.from_evidence_level != comparison.to_evidence_level
            || is_mechanism_evidence(&comparison.from_evidence_level)
            || is_mechanism_evidence(&comparison.to_evidence_level)
        {
            println!(
                "  evidence: {} -> {}{}",
                comparison.from_evidence_level,
                comparison.to_evidence_level,
                if is_mechanism_evidence(&comparison.from_evidence_level)
                    || is_mechanism_evidence(&comparison.to_evidence_level)
                {
                    " (mechanism demo; audit reports C2/C3 as mechanism_only, not production retention/transfer evidence)"
                } else {
                    ""
                }
            );
        }
        if !comparison.comparable {
            println!("  not comparable: {}", comparison.not_comparable.join("; "));
        }
        if comparison.provenance.changed() {
            println!("  provenance: {}", comparison.provenance.label());
        }
        if !comparison.provenance.warnings.is_empty() {
            println!(
                "  provenance warnings: {}",
                comparison.provenance.warnings.join("; ")
            );
        }
        for candidate in &comparison.candidates {
            match candidate.status {
                compare::CandidateStatus::Added => println!(
                    "  candidate {}: added {}/{}",
                    candidate.id,
                    candidate.to_grade.as_deref().unwrap_or("-"),
                    candidate.to_decision.as_deref().unwrap_or("-")
                ),
                compare::CandidateStatus::Removed => println!(
                    "  candidate {}: removed {}/{}",
                    candidate.id,
                    candidate.from_grade.as_deref().unwrap_or("-"),
                    candidate.from_decision.as_deref().unwrap_or("-")
                ),
                compare::CandidateStatus::Retained => println!(
                    "  candidate {}: {}/{} -> {}/{} (grade: {}, decision: {})",
                    candidate.id,
                    candidate.from_grade.as_deref().unwrap_or("-"),
                    candidate.from_decision.as_deref().unwrap_or("-"),
                    candidate.to_grade.as_deref().unwrap_or("-"),
                    candidate.to_decision.as_deref().unwrap_or("-"),
                    candidate
                        .grade
                        .as_ref()
                        .map(|grade| grade.direction.as_str())
                        .unwrap_or("n/a"),
                    candidate
                        .decision
                        .as_ref()
                        .map(|decision| decision.direction.as_str())
                        .unwrap_or("n/a")
                ),
            }
        }
    }
    println!();
    println!(
        "item-by-item diff only: no total score, ranking, weighting, or automatic candidate selection; records with different measurement_id (different suite, case set, candidate set, fixture digest, tool executor/version, dataset file bytes, dataset revision, predictions bytes or selected ids) are not comparable, and UNSCORED means not measured"
    );
}

/// Print a ledger as a table. `--json` prints the parsed record array.
fn run_history(path: &Path, json: bool) {
    let records = match ledger::read_records(path) {
        Ok(records) => records,
        Err(error) => {
            eprintln!("failed to read --history {}: {error}", path.display());
            std::process::exit(1);
        }
    };
    if json {
        print_json(&records);
        return;
    }
    if records.is_empty() {
        println!("no ledger records in {}", path.display());
        return;
    }
    println!(
        "{:<14} {:>12} {:<18} {:>5} {:>6} {:>8} {:<30} {:>12} {:>4}  candidates",
        "run_id", "time", "suite", "cases", "grade", "decision", "evidence", "measurement", "prov"
    );
    let mut provenances: Vec<&Provenance> = Vec::new();
    let mut provenance_indices = Vec::with_capacity(records.len());
    for record in &records {
        let index = match provenances
            .iter()
            .position(|seen| *seen == &record.provenance)
        {
            Some(index) => index,
            None => {
                provenances.push(&record.provenance);
                provenances.len() - 1
            }
        };
        provenance_indices.push(index);
    }
    for (record, provenance_index) in records.iter().zip(&provenance_indices) {
        println!(
            "{:<14} {:>12} {:<18} {:>5} {:>6} {:>8} {:<30} {:>12} {:>4}  {}",
            short_run_id(&record.run_id),
            record.created_at_unix,
            suite_label(record),
            record.case_count,
            record.claim_grade,
            record.decision,
            record.evidence_level,
            short_run_id(&record.measurement_id),
            provenance_index,
            candidates_label(&record.candidates)
        );
    }
    for (index, provenance) in provenances.iter().enumerate() {
        println!("provenance[{index}]: {}", provenance.summary_line());
    }
}

/// Display form only: `tool:simple`/`tool:multiple`/`tool:live-simple`/
/// `tool:parallel` keeps tool ledger rows distinguishable by BFCL category;
/// other suites print their plain name.
fn suite_label(record: &ledger::LedgerRecord) -> String {
    if record.suite == "tool" {
        format!("tool:{}", record.tool_category())
    } else {
        record.suite.clone()
    }
}

/// Display form only: `run-` plus the first 8 hex characters fit the table.
fn short_run_id(run_id: &str) -> &str {
    run_id.get(..12).unwrap_or(run_id)
}

fn candidates_label(candidates: &[LedgerCandidate]) -> String {
    if candidates.is_empty() {
        return "-".to_string();
    }
    candidates
        .iter()
        .map(|candidate| {
            format!(
                "{}:{}/{}",
                candidate.id, candidate.grade, candidate.decision
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Build the ledger inputs for one in-repo demo suite. The measurement id is
/// derived by `ledger::build_record` from the suite, case count, candidate ids
/// and provenance.
fn suite_record_spec<'a>(
    suite: &'a str,
    case_count: usize,
    claim_grade: &'a str,
    decision: &'a str,
    candidates: Vec<LedgerCandidate>,
) -> ledger::RecordSpec<'a> {
    ledger::RecordSpec {
        suite,
        case_count,
        claim_grade,
        decision,
        claim_scope: ledger::claim_scope_for_suite(suite),
        evidence_level: ledger::evidence_level_for_suite(suite),
        candidates,
        measurement_id: None,
        category: None,
        dataset_revision: None,
        questions_sha256: None,
        possible_answer_sha256: None,
        predictions_sha256: None,
        dataset_pin_verified: None,
        dataset_sha256sums_verified: None,
        selected_ids: Vec::new(),
    }
}

/// Build the ledger inputs for a `--tool-suite` report. The measurement id
/// covers BFCL category, dataset revision, both dataset file digests,
/// predictions bytes, sorted selected ids, and the tool executor labels plus
/// crate version; it does not cover grade or decision.
fn tool_record_spec<'a>(
    report: &'a tool_suite::ToolCallReport,
    provenance: &Provenance,
) -> ledger::RecordSpec<'a> {
    let mut selected_ids = report.sample.ids.clone();
    selected_ids.sort();
    let measurement_id = ledger::tool_measurement_id(
        report.category,
        report.dataset.revision.as_deref(),
        &report.dataset.questions_sha256,
        &report.dataset.possible_answer_sha256,
        &report.predictions_sha256,
        &selected_ids,
        provenance,
    );
    ledger::RecordSpec {
        suite: "tool",
        case_count: report.sample.selected,
        claim_grade: report.claim_grade.as_str(),
        decision: report.decision.as_str(),
        claim_scope: tool_suite::CLAIM_SCOPE,
        evidence_level: tool_suite::EVIDENCE_LEVEL,
        candidates: Vec::new(),
        measurement_id: Some(measurement_id),
        category: Some(report.category),
        dataset_revision: report.dataset.revision.clone(),
        questions_sha256: Some(report.dataset.questions_sha256.clone()),
        possible_answer_sha256: Some(report.dataset.possible_answer_sha256.clone()),
        predictions_sha256: Some(report.predictions_sha256.clone()),
        dataset_pin_verified: Some(report.dataset.pin_verified),
        dataset_sha256sums_verified: report.dataset.sha256sums_verified,
        selected_ids,
    }
}

fn write_tool_ledger_record(path: Option<&Path>, report: &tool_suite::ToolCallReport) {
    let Some(path) = path else {
        return;
    };
    let created_at_unix = ledger::current_unix_seconds();
    let provenance = Provenance::collect();
    let spec = tool_record_spec(report, &provenance);
    append_ledger_record(
        path,
        spec,
        report,
        created_at_unix,
        &ledger::unique_run_nonce(),
        &provenance,
    );
}

/// Append one suite record to `--ledger`. `--out` is unaffected: it still
/// writes the whole report atomically, while the ledger appends one line.
fn write_ledger_record<T>(path: Option<&Path>, spec: ledger::RecordSpec<'_>, report: &T)
where
    T: Serialize + ?Sized,
{
    let Some(path) = path else {
        return;
    };
    let created_at_unix = ledger::current_unix_seconds();
    let provenance = Provenance::collect();
    append_ledger_record(
        path,
        spec,
        report,
        created_at_unix,
        &ledger::unique_run_nonce(),
        &provenance,
    );
}

fn append_ledger_record<T>(
    path: &Path,
    spec: ledger::RecordSpec<'_>,
    report: &T,
    created_at_unix: u64,
    run_nonce: &str,
    provenance: &Provenance,
) where
    T: Serialize + ?Sized,
{
    let suite = spec.suite.to_string();
    let record = match ledger::build_record(spec, report, created_at_unix, run_nonce, provenance) {
        Ok(record) => record,
        Err(error) => {
            eprintln!("failed to build ledger record for {suite}: {error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = ledger::append_records(path, &[record]) {
        eprintln!("failed to append --ledger {}: {error}", path.display());
        std::process::exit(1);
    }
}

/// `--run-all --ledger` appends one record per summary suite in summary order
/// (toy / real / shared / isolated / selection, then tool when it ran), all
/// stamped with the same summary timestamp. A `not_run` tool row is not
/// written: the ledger contains actual runs only.
fn write_ledger_summary(path: Option<&Path>, summary: &summary::DemoSummary) {
    let Some(path) = path else {
        return;
    };
    let created_at_unix = summary
        .generated_at_unix
        .unwrap_or_else(ledger::current_unix_seconds);
    let mut records = Vec::with_capacity(summary.suites.len());
    for suite in &summary.suites {
        if suite.status.as_deref() == Some(summary::STATUS_NOT_RUN)
            || suite.claim_grade == summary::NOT_RUN
        {
            continue;
        }
        let candidates: Vec<LedgerCandidate> = suite
            .candidates
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|candidate| LedgerCandidate {
                id: candidate.candidate_id.clone(),
                grade: candidate.claim_grade.clone(),
                decision: candidate.decision.clone(),
            })
            .collect();
        let selected_ids = suite.selected_ids.clone().unwrap_or_default();
        let measurement_id = if suite.name == "tool" {
            // `--run-all` always uses the default simple category (no
            // category selector is accepted there).
            Some(ledger::tool_measurement_id(
                BfclCategory::Simple,
                suite.dataset_revision.as_deref(),
                suite.questions_sha256.as_deref().unwrap_or_default(),
                suite.possible_answer_sha256.as_deref().unwrap_or_default(),
                suite.predictions_sha256.as_deref().unwrap_or_default(),
                &selected_ids,
                &summary.provenance,
            ))
        } else {
            None
        };
        let spec = ledger::RecordSpec {
            suite: &suite.name,
            case_count: suite.case_count,
            claim_grade: &suite.claim_grade,
            decision: &suite.decision,
            claim_scope: suite
                .claim_scope
                .as_deref()
                .unwrap_or_else(|| ledger::claim_scope_for_suite(&suite.name)),
            evidence_level: suite
                .evidence_level
                .as_deref()
                .unwrap_or_else(|| ledger::evidence_level_for_suite(&suite.name)),
            candidates,
            measurement_id,
            category: if suite.name == "tool" {
                Some(BfclCategory::Simple)
            } else {
                None
            },
            dataset_revision: suite.dataset_revision.clone(),
            questions_sha256: suite.questions_sha256.clone(),
            possible_answer_sha256: suite.possible_answer_sha256.clone(),
            predictions_sha256: suite.predictions_sha256.clone(),
            dataset_pin_verified: suite.dataset_pin_verified,
            dataset_sha256sums_verified: suite.dataset_sha256sums_verified,
            selected_ids,
        };
        match ledger::build_record(
            spec,
            suite,
            created_at_unix,
            &ledger::unique_run_nonce(),
            &summary.provenance,
        ) {
            Ok(record) => records.push(record),
            Err(error) => {
                eprintln!("failed to build ledger record for {}: {error}", suite.name);
                std::process::exit(1);
            }
        }
    }
    if let Err(error) = ledger::append_records(path, &records) {
        eprintln!("failed to append --ledger {}: {error}", path.display());
        std::process::exit(1);
    }
}

fn print_json<T>(value: &T)
where
    T: Serialize + ?Sized,
{
    println!(
        "{}",
        serde_json::to_string_pretty(value).expect("value is serializable")
    );
}

/// `--out` is additive: the mode's human output (or `--json`) is unchanged.
fn write_out<T>(value: &T, out: Option<&Path>)
where
    T: Serialize + ?Sized,
{
    let Some(path) = out else {
        return;
    };
    if let Err(error) = report_io::write_json_atomic(path, value) {
        eprintln!("failed to write --out {}: {error}", path.display());
        std::process::exit(1);
    }
}

fn suite_summary(splits: &[SplitSummary], split: Split) -> &SplitSummary {
    splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are summarized")
}

fn pass_label(passed: bool) -> &'static str {
    if passed { "PASS" } else { "FAIL" }
}

fn summary(report: &EvalReport, split: Split) -> &SplitSummary {
    report
        .splits
        .iter()
        .find(|summary| summary.split == split)
        .expect("all four splits are summarized")
}

fn count(summary: &SplitSummary) -> String {
    format!("{}/{}", summary.candidate_passed, summary.total)
}

fn suite_baseline_count(summary: &SplitSummary) -> String {
    format!("{}/{}", summary.baseline_passed, summary.total)
}

fn baseline_line(report: &EvalReport) -> String {
    format!(
        "gate={} anchor={} transfer={}",
        baseline_count(report, Split::Gate),
        baseline_count(report, Split::Anchor),
        baseline_count(report, Split::Transfer)
    )
}

fn baseline_count(report: &EvalReport, split: Split) -> String {
    let summary = summary(report, split);
    format!("{}/{}", summary.baseline_passed, summary.total)
}
