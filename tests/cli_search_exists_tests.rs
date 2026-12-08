#!/usr/bin/env rust
//! Tests for `crypta search` and `crypta exists` commands.

mod common;

use common::TestEnv;

const SECRETS: &str = "DB_HOST: localhost\nDB_PASSWORD: secret123\nAPI_KEY: abcdef\nAWS_SECRET: aws-key\nREDIS_URL: redis://localhost\n";

#[test]
fn search_substring_match_lists_matching_keys() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", "DB"])
        .output()
        .expect("failed to run crypta search");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "search should exit 0. stderr: {stderr}"
    );
    assert!(
        stdout.contains("DB_HOST"),
        "stdout should contain DB_HOST: {stdout}"
    );
    assert!(
        stdout.contains("DB_PASSWORD"),
        "stdout should contain DB_PASSWORD: {stdout}"
    );
    assert!(
        !stdout.contains("API_KEY"),
        "stdout should not contain API_KEY: {stdout}"
    );
    assert!(
        !stdout.contains("AWS_SECRET"),
        "stdout should not contain AWS_SECRET: {stdout}"
    );
    assert!(
        !stdout.contains("REDIS_URL"),
        "stdout should not contain REDIS_URL: {stdout}"
    );
    assert!(stderr.is_empty(), "stderr should be empty: {stderr}");
}

#[test]
fn search_glob_pattern_matches_glob() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", "--glob", "*_PASSWORD"])
        .output()
        .expect("failed to run crypta search --glob");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "search --glob should exit 0. stderr: {stderr}"
    );
    assert_eq!(
        stdout.trim(),
        "DB_PASSWORD",
        "should match only DB_PASSWORD: {stdout}"
    );
    assert!(stderr.is_empty());
}

#[test]
fn search_glob_pattern_matches_multiple() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", "--glob", "*_SECRET"])
        .output()
        .expect("failed to run crypta search --glob");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "search --glob should exit 0. stderr: {stderr}"
    );
    assert!(
        stdout.contains("AWS_SECRET"),
        "should contain AWS_SECRET: {stdout}"
    );
    assert!(!stdout.contains("DB_HOST"));
    assert!(!stdout.contains("API_KEY"));
    assert!(!stdout.contains("DB_PASSWORD"));
    assert!(!stdout.contains("REDIS_URL"));
    assert!(stderr.is_empty());
}

#[test]
fn search_no_matches_returns_empty_stdout() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", "NONEXISTENT"])
        .output()
        .expect("failed to run crypta search");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "search with no matches should exit 0. stderr: {stderr}"
    );
    assert!(stdout.is_empty(), "stdout should be empty: {stdout}");
    assert!(stderr.is_empty());
}

#[test]
fn search_empty_pattern_lists_all_keys() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", ""])
        .output()
        .expect("failed to run crypta search with empty pattern");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "search with empty pattern should exit 0. stderr: {stderr}"
    );
    assert!(stdout.contains("DB_HOST"));
    assert!(stdout.contains("DB_PASSWORD"));
    assert!(stdout.contains("API_KEY"));
    assert!(stdout.contains("AWS_SECRET"));
    assert!(stdout.contains("REDIS_URL"));
    assert!(stderr.is_empty());
}

#[test]
fn search_case_insensitive() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", "db"])
        .output()
        .expect("failed to run crypta search");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success());
    assert!(stdout.contains("DB_HOST"));
    assert!(stdout.contains("DB_PASSWORD"));
    assert!(stderr.is_empty());
}

#[test]
fn search_sorts_keys_alphabetically() {
    let env = TestEnv::new("Z_KEY: 1\nA_KEY: 2\nM_KEY: 3\n");

    let output = env
        .command()
        .args(["search", "KEY"])
        .output()
        .expect("failed to run crypta search");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "stderr: {stderr}");
    let lines: Vec<&str> = stdout.trim().split('\n').collect();
    assert_eq!(
        lines,
        vec!["A_KEY", "M_KEY", "Z_KEY"],
        "keys should be sorted: {stdout}"
    );
    assert!(stderr.is_empty());
}

#[test]
fn search_log_access_writes_audit_entry() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["search", "--log-access", "DB"])
        .output()
        .expect("failed to run crypta search --log-access");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let log = std::fs::read_to_string(env.secrets_dir.join("access.log")).expect("no access.log");
    assert!(log.contains("search"), "log should contain action: {log}");
    assert!(log.contains("DB"), "log should contain pattern: {log}");
    assert!(
        !log.contains("secret123"),
        "log must not contain secret value: {log}"
    );
}

#[test]
fn exists_with_existing_key_exits_zero() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["exists", "API_KEY"])
        .output()
        .expect("failed to run crypta exists");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(0),
        "exists with existing key should exit 0. stderr: {stderr}"
    );
    assert!(stdout.is_empty(), "stdout should be empty: {stdout}");
    assert!(stderr.is_empty(), "stderr should be empty: {stderr}");
}

#[test]
fn exists_with_missing_key_exits_one() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["exists", "MISSING_KEY"])
        .output()
        .expect("failed to run crypta exists");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(1),
        "exists with missing key should exit 1. stderr: {stderr}"
    );
    assert!(stdout.is_empty(), "stdout should be empty: {stdout}");
    assert!(stderr.is_empty(), "stderr should be empty: {stderr}");
}

#[test]
fn exists_with_secret_id_env_var() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .env("SECRET_ID", "API_KEY")
        .args(["exists"])
        .output()
        .expect("failed to run crypta exists with SECRET_ID");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(0),
        "exists with SECRET_ID should exit 0. stderr: {stderr}"
    );
    assert!(stdout.is_empty());
    assert!(stderr.is_empty());
}

#[test]
fn exists_with_non_string_value_still_exits_zero() {
    let env = TestEnv::new("API_KEY: 12345\n"); // YAML integer

    let output = env
        .command()
        .args(["exists", "API_KEY"])
        .output()
        .expect("failed to run crypta exists");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(0),
        "exists should exit 0 for non-string value. stderr: {stderr}"
    );
    assert!(stdout.is_empty());
    assert!(stderr.is_empty());
}

#[test]
fn exists_log_access_writes_audit_entry() {
    let env = TestEnv::new(SECRETS);

    let output = env
        .command()
        .args(["exists", "--log-access", "API_KEY"])
        .output()
        .expect("failed to run crypta exists --log-access");

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let log = std::fs::read_to_string(env.secrets_dir.join("access.log")).expect("no access.log");
    assert!(log.contains("exists"), "log should contain action: {log}");
    assert!(log.contains("API_KEY"), "log should contain key: {log}");
    assert!(
        !log.contains("abcdef"),
        "log must not contain secret value: {log}"
    );
}

#[test]
fn exists_with_no_secrets_file_exits_error() {
    let env = TestEnv::new("");
    // Remove the secrets file to simulate missing store
    std::fs::remove_file(&env.secrets_file).expect("no se pudo remover el archivo de secretos");

    let output = env
        .command()
        .args(["exists", "ANY_KEY"])
        .output()
        .expect("failed to run crypta exists");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(2),
        "exists with no store should exit 2. stderr: {stderr}"
    );
    assert!(stdout.is_empty(), "stdout should be empty: {stdout}");
    assert!(
        stderr.is_empty(),
        "stderr should be empty for exists: {stderr}"
    );
}

#[test]
fn search_with_no_secrets_file_exits_error() {
    let env = TestEnv::new("");
    // Remove the secrets file to simulate missing store
    std::fs::remove_file(&env.secrets_file).expect("no se pudo remover el archivo de secretos");

    let output = env
        .command()
        .args(["search", "pattern"])
        .output()
        .expect("failed to run crypta search");

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "search with no store should fail. stderr: {stderr}"
    );
    assert!(!stderr.is_empty(), "error should be printed: {stderr}");
}
