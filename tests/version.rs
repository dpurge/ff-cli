//! CalVer check: the package version is `YYYY.M.PATCH` and `ff --version` prints it.

use std::process::Command;

const PACKAGE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// True when `version` is `YYYY.M.PATCH`: year of four digits (2026 or later), month 1..=12
/// without a leading zero, numeric patch without a leading zero (except `0`).
fn is_calver(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    let [year, month, patch] = parts.as_slice() else {
        return false;
    };
    let is_plain_number = |text: &str| {
        !text.is_empty()
            && text.bytes().all(|byte| byte.is_ascii_digit())
            && (text == "0" || !text.starts_with('0'))
    };
    year.len() == 4
        && is_plain_number(year)
        && year.parse::<u32>().is_ok_and(|value| value >= 2026)
        && is_plain_number(month)
        && month
            .parse::<u32>()
            .is_ok_and(|value| (1..=12).contains(&value))
        && is_plain_number(patch)
}

#[test]
fn calver_accepts_valid_versions() {
    for version in ["2026.12.0", "2027.1.3", "2026.1.10", "2100.9.0"] {
        assert!(is_calver(version), "{version} should be valid");
    }
}

#[test]
fn calver_rejects_invalid_versions() {
    for version in [
        "2026.01.0",
        "2026.13.0",
        "2026.0.0",
        "26.12.0",
        "2025.12.0",
        "2026.12",
        "2026.12.0.1",
        "2026.12.00",
        "2026.12.01",
        "2026.12.0-rc1",
        "2026.12.",
        "",
        "2026.+1.0",
    ] {
        assert!(!is_calver(version), "{version:?} should be invalid");
    }
}

#[test]
fn package_version_is_calver() {
    assert!(
        is_calver(PACKAGE_VERSION),
        "Cargo version {PACKAGE_VERSION:?} is not YYYY.M.PATCH"
    );
}

#[test]
fn version_flag_prints_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_ff"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success(), "ff --version failed: {output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("ff {PACKAGE_VERSION}\n")
    );
}
