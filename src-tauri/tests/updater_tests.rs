//! Integration tests for the In-App Signed Updater System (online `latest.json` + offline `.zip`).
//! Covers:
//! - Update endpoint URL validation (`https://` & local loopback only; rejects public `http://`, `file://`, credentials)
//! - `latest.json` manifest parsing & strict SemVer comparison (`UpgradeAvailable` / `UpToDate` / `DowngradeBlocked`)
//! - Ed25519 / Minisign signature verification (self-contained ephemeral test vector; zero real private keys)
//! - Offline `.zip` safe extraction (Zip Slip protection, missing manifest, downgrade rejection, 1-byte tamper rejection)
//! - Loopback one-time-token HTTP server (`GET /{token}/latest.json`, `GET /{token}/{filename}`, 403/404, RAII drop cleanup)
//! - Local `wiremock` online `GET /latest.json` + SQLite `last_update_check_at` & `skipped_update_version` persistence

use std::fs::File;
use std::io::Write;
use std::path::Path;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::state::AppState;
use origicue_desktop_lib::updater::{
    cancel_update_download_internal, compare_versions, extract_and_validate_offline_zip,
    parse_latest_manifest, parse_semver_lenient, skip_update_version_internal,
    start_offline_loopback_server, validate_offline_zip_path, validate_update_endpoint_url,
    verify_minisign_signature, VersionComparison, EMBEDDED_UPDATER_PUBKEY,
};

// Self-contained ephemeral Ed25519/Minisign prehashed (`ED`) test vector.
// The throwaway signing key used to generate this fixture was discarded immediately;
// these tests NEVER read or reference any real release signing key.
const TEST_INSTALLER_FILENAME: &str = "OrigiCue_0.1.1_x64-setup.exe";
const TEST_INSTALLER_PAYLOAD: &[u8] =
    b"MZ-ORIGICUE-TEST-INSTALLER-PAYLOAD-V0.1.1-FAKE-BINARY-BYTES-0123456789ABCDEF";
const TEST_PUBKEY_LINE: &str = "RWQRIjNEVWZ3iMu3yjaKVNyimLhGiw7AkD8b9wjsXt4HEeizoswLDLNk";
const TEST_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDg4Nzc2NjU1NDQzMzIyMTEKUldRUklqTkVWV1ozaU11M3lqYUtWTnlpbUxoR2l3N0FrRDhiOXdqc1h0NEhFZWl6b3N3TERMTmsK";
const TEST_SIGNATURE_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIG9yaWdpY3VlIHRlc3QgdmVjdG9yClJVUVJJak5FVldaM2lOa3JRdVc2dlRPdDdwbTVpQWk2cjFhNTRkRTZjTFcrSnVOVnlMQjNndDAvT0I4eWR1eE5vNEE2dFpLeHZMU1VmR3VnOGl5bUtIa01rN2RKdFlJcFlBZz0KdHJ1c3RlZCBjb21tZW50OiB0aW1lc3RhbXA6MTc2NjgwMDAwMAlmaWxlOk9yaWdpQ3VlXzAuMS4xX3g2NC1zZXR1cC5leGUKK2VGQjY0anNxTEZUaGRLK0dQdVNGN1B2S0UyZklELzBPMnZKVytQS0RmNldFVGFueEJ2ZUVVQzZtZnJSblBwcFB3Zkhid2lWOWVudHB5Uk5JZkRZQXc9PQo=";

fn build_manifest_json(version: &str, url: &str, signature: &str) -> String {
    json!({
        "version": version,
        "notes": "## OrigiCue 0.1.1\n- 新增应用内安全签名更新",
        "pub_date": "2026-12-27T12:00:00Z",
        "platforms": {
            "windows-x86_64": {
                "signature": signature,
                "url": url
            }
        }
    })
    .to_string()
}

fn write_zip_entries(zip_path: &Path, entries: &[(&str, &[u8])]) {
    let file = File::create(zip_path).expect("create test zip");
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        writer.start_file(*name, options).expect("start zip entry");
        writer.write_all(bytes).expect("write zip entry");
    }
    writer.finish().expect("finish zip");
}

#[test]
fn endpoint_url_validation_allows_https_and_loopback_and_rejects_unsafe_urls() {
    let valid_urls = [
        "https://releases.origicue.example.com/desktop/latest.json",
        "https://github.com/origicue/origicue-desktop/releases/latest/download/latest.json",
        "http://127.0.0.1:18080/latest.json",
        "http://localhost:8080/updates/latest.json",
        "http://[::1]:9000/latest.json",
    ];

    for url in valid_urls {
        let normalized_updater = validate_update_endpoint_url(url)
            .unwrap_or_else(|e| panic!("updater validator should allow {url}: {e}"));
        assert!(normalized_updater.starts_with("http"));

        let normalized_db = db::validate_settings_update_endpoint_url(url)
            .unwrap_or_else(|e| panic!("db validator should allow {url}: {e}"));
        assert!(normalized_db.starts_with("http"));
    }

    let invalid_urls = [
        "",
        "   ",
        "http://example.com/latest.json",
        "http://192.168.1.10/latest.json",
        "file:///C:/Windows/win.ini",
        "ftp://example.com/latest.json",
        "javascript:alert(1)",
        "https://user:secret@example.com/latest.json",
        "https://onlyuser@example.com/latest.json",
        "https://example.com/latest.json\r\nX-Injected: 1",
    ];

    for url in invalid_urls {
        let err_updater = validate_update_endpoint_url(url)
            .unwrap_err();
        assert_eq!(
            err_updater.code,
            ErrorCode::ValidationError,
            "updater validator must reject {url:?}"
        );

        let err_db = db::validate_settings_update_endpoint_url(url)
            .unwrap_err();
        assert_eq!(
            err_db.code,
            ErrorCode::ValidationError,
            "db validator must reject {url:?}"
        );
    }

    // Oversized URL (> 2048 chars)
    let long_url = format!("https://example.com/{}", "a".repeat(2100));
    assert_eq!(
        validate_update_endpoint_url(&long_url)
            .expect_err("oversized url")
            .code,
        ErrorCode::ValidationError
    );
    assert_eq!(
        db::validate_settings_update_endpoint_url(&long_url)
            .expect_err("oversized db url")
            .code,
        ErrorCode::ValidationError
    );
}

#[test]
fn latest_manifest_parsing_and_semver_comparison() {
    // SemVer lenient parsing & comparison
    assert_eq!(
        parse_semver_lenient("v0.1.1").expect("parse v0.1.1").to_string(),
        "0.1.1"
    );
    assert_eq!(
        parse_semver_lenient("V1.2.3-beta.1")
            .expect("parse prerelease")
            .to_string(),
        "1.2.3-beta.1"
    );
    assert_eq!(
        parse_semver_lenient("not-a-semver")
            .expect_err("invalid semver")
            .code,
        ErrorCode::UpdatePackageInvalid
    );

    assert_eq!(
        compare_versions("0.1.0", "0.1.1").expect("upgrade"),
        VersionComparison::UpgradeAvailable
    );
    assert_eq!(
        compare_versions("0.1.0", "v0.2.0").expect("upgrade with v prefix"),
        VersionComparison::UpgradeAvailable
    );
    assert_eq!(
        compare_versions("0.1.0", "v0.1.0").expect("up to date"),
        VersionComparison::UpToDate
    );
    assert_eq!(
        compare_versions("0.2.0", "0.1.9").expect("downgrade"),
        VersionComparison::DowngradeBlocked
    );

    // Valid manifest (including UTF-8 BOM and `v` prefix normalization)
    let raw = format!(
        "\u{feff}{}",
        build_manifest_json(
            "v0.1.1",
            "https://releases.example.com/OrigiCue_0.1.1_x64-setup.exe",
            TEST_SIGNATURE_B64,
        )
    );
    let parsed = parse_latest_manifest(&raw).expect("valid latest.json");
    assert_eq!(parsed.version, "0.1.1");
    assert!(parsed.notes.as_deref().unwrap_or("").contains("0.1.1"));
    assert_eq!(
        parsed
            .windows_x86_64()
            .expect("windows-x86_64")
            .signature,
        TEST_SIGNATURE_B64
    );

    // Also accepts `windows-x86_64-nsis` platform key
    let nsis_raw = json!({
        "version": "0.1.2",
        "platforms": {
            "windows-x86_64-nsis": {
                "signature": TEST_SIGNATURE_B64,
                "url": "https://releases.example.com/OrigiCue_0.1.2_x64-setup.exe"
            }
        }
    })
    .to_string();
    let nsis_parsed = parse_latest_manifest(&nsis_raw).expect("nsis platform manifest");
    assert!(nsis_parsed.windows_x86_64().is_some());

    // Invalid JSON -> UpdatePackageInvalid
    assert_eq!(
        parse_latest_manifest("{not json")
            .expect_err("invalid json")
            .code,
        ErrorCode::UpdatePackageInvalid
    );

    // Missing Windows platform -> UpdatePackageInvalid
    let mac_only = json!({
        "version": "0.1.1",
        "platforms": {
            "darwin-aarch64": {
                "signature": TEST_SIGNATURE_B64,
                "url": "https://releases.example.com/OrigiCue.app.tar.gz"
            }
        }
    })
    .to_string();
    assert_eq!(
        parse_latest_manifest(&mac_only)
            .expect_err("missing windows platform")
            .code,
        ErrorCode::UpdatePackageInvalid
    );

    // Missing signature -> UpdateSignatureInvalid
    let no_sig = build_manifest_json(
        "0.1.1",
        "https://releases.example.com/OrigiCue_0.1.1_x64-setup.exe",
        "   ",
    );
    assert_eq!(
        parse_latest_manifest(&no_sig)
            .expect_err("empty signature")
            .code,
        ErrorCode::UpdateSignatureInvalid
    );

    // Missing URL -> UpdatePackageInvalid
    let no_url = build_manifest_json("0.1.1", "", TEST_SIGNATURE_B64);
    assert_eq!(
        parse_latest_manifest(&no_url)
            .expect_err("empty url")
            .code,
        ErrorCode::UpdatePackageInvalid
    );
}

#[test]
fn minisign_ed25519_verification_passes_valid_and_rejects_tamper_or_wrong_pubkey() {
    // 1. Valid Tauri v2 base64 pubkey + base64 signature passes
    verify_minisign_signature(TEST_PUBKEY_B64, TEST_INSTALLER_PAYLOAD, TEST_SIGNATURE_B64)
        .expect("valid Ed25519 prehashed signature must pass");

    // 2. Single-line RW... pubkey and raw 4-line signature text also pass
    let raw_sig_text = String::from_utf8(
        BASE64_STANDARD
            .decode(TEST_SIGNATURE_B64)
            .expect("decode test sig"),
    )
    .expect("utf8 test sig");
    verify_minisign_signature(TEST_PUBKEY_LINE, TEST_INSTALLER_PAYLOAD, &raw_sig_text)
        .expect("single-line pubkey + raw minisign sig must pass");

    // 3. 1-byte tampered payload MUST fail with UpdateSignatureInvalid
    let mut tampered = TEST_INSTALLER_PAYLOAD.to_vec();
    tampered[0] ^= 0x01;
    let tamper_err = verify_minisign_signature(TEST_PUBKEY_B64, &tampered, TEST_SIGNATURE_B64)
        .expect_err("1-byte tampered payload must be rejected");
    assert_eq!(tamper_err.code, ErrorCode::UpdateSignatureInvalid);

    // 4. Wrong public key (production EMBEDDED_UPDATER_PUBKEY != test vector key) MUST fail
    let wrong_key_err = verify_minisign_signature(
        EMBEDDED_UPDATER_PUBKEY,
        TEST_INSTALLER_PAYLOAD,
        TEST_SIGNATURE_B64,
    )
    .expect_err("signature signed by non-matching key must be rejected");
    assert_eq!(wrong_key_err.code, ErrorCode::UpdateSignatureInvalid);

    // 5. Empty or malformed signature MUST fail with UpdateSignatureInvalid
    assert_eq!(
        verify_minisign_signature(TEST_PUBKEY_B64, TEST_INSTALLER_PAYLOAD, "")
            .expect_err("empty sig")
            .code,
        ErrorCode::UpdateSignatureInvalid
    );
    assert_eq!(
        verify_minisign_signature(TEST_PUBKEY_B64, TEST_INSTALLER_PAYLOAD, "not-valid-base64!!!")
            .expect_err("malformed sig")
            .code,
        ErrorCode::UpdateSignatureInvalid
    );
}

#[test]
fn offline_zip_path_validation_blocks_unsafe_paths() {
    assert_eq!(
        validate_offline_zip_path("").expect_err("empty path").code,
        ErrorCode::ValidationError
    );
    assert_eq!(
        validate_offline_zip_path(r"\\.\PhysicalDrive0\update.zip")
            .expect_err("device prefix")
            .code,
        ErrorCode::ValidationError
    );
    assert_eq!(
        validate_offline_zip_path(r"C:\tmp\..\secret\update.zip")
            .expect_err("parent dir traversal")
            .code,
        ErrorCode::ValidationError
    );
    assert_eq!(
        validate_offline_zip_path(r"C:\tmp\update.exe")
            .expect_err("non-zip extension")
            .code,
        ErrorCode::UpdatePackageInvalid
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let valid_zip = dir.path().join("origicue-offline-0.1.1.zip");
    write_zip_entries(&valid_zip, &[("dummy.txt", b"hello")]);
    let validated = validate_offline_zip_path(valid_zip.to_str().expect("utf8 path"))
        .expect("valid existing zip path");
    assert_eq!(validated, valid_zip);
}

#[tokio::test]
async fn offline_zip_extraction_and_loopback_server_lifecycle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let zip_path = dir.path().join("OrigiCue_0.1.1_offline.zip");

    let manifest_raw = build_manifest_json(
        "0.1.1",
        &format!("https://releases.example.com/{TEST_INSTALLER_FILENAME}"),
        TEST_SIGNATURE_B64,
    );
    let sig_filename = format!("{TEST_INSTALLER_FILENAME}.sig");

    write_zip_entries(
        &zip_path,
        &[
            ("latest.json", manifest_raw.as_bytes()),
            (TEST_INSTALLER_FILENAME, TEST_INSTALLER_PAYLOAD),
            (&sig_filename, TEST_SIGNATURE_B64.as_bytes()),
        ],
    );

    // 1. Safe extract + Ed25519 pre-verify passes
    let extracted = extract_and_validate_offline_zip(&zip_path, "0.1.0", TEST_PUBKEY_B64)
        .expect("valid signed offline zip must succeed");
    assert_eq!(extracted.manifest.version, "0.1.1");
    assert_eq!(extracted.artifact_filename, TEST_INSTALLER_FILENAME);
    assert_eq!(
        extracted.artifact_size_bytes,
        TEST_INSTALLER_PAYLOAD.len() as u64
    );
    assert_eq!(extracted.signature_b64, TEST_SIGNATURE_B64);

    let temp_dir_path = extracted.temp_dir.path().to_path_buf();
    assert!(temp_dir_path.exists());

    // 2. Start one-time-token localhost loopback HTTP server
    let guard = start_offline_loopback_server(
        extracted.temp_dir,
        &extracted.manifest,
        extracted.artifact_filename,
        extracted.artifact_path,
    )
    .await
    .expect("start_offline_loopback_server");

    assert_eq!(guard.token.len(), 64);
    assert!(guard.manifest_url.starts_with(&format!(
        "http://127.0.0.1:{}/{}/latest.json",
        guard.port, guard.token
    )));
    assert!(guard.artifact_url.ends_with(".exe"));

    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("reqwest client");

    // 3. GET /{token}/latest.json returns rewritten loopback artifact URL
    let manifest_resp = client
        .get(&guard.manifest_url)
        .send()
        .await
        .expect("GET latest.json");
    assert_eq!(manifest_resp.status(), reqwest::StatusCode::OK);
    let served_json: Value = manifest_resp.json().await.expect("parse served json");
    assert_eq!(served_json["version"].as_str(), Some("0.1.1"));
    assert_eq!(
        served_json["platforms"]["windows-x86_64"]["url"].as_str(),
        Some(guard.artifact_url.as_str())
    );
    assert_eq!(
        served_json["platforms"]["windows-x86_64"]["signature"].as_str(),
        Some(TEST_SIGNATURE_B64)
    );

    // 4. GET /{token}/{filename} streams complete installer bytes
    let artifact_resp = client
        .get(&guard.artifact_url)
        .send()
        .await
        .expect("GET artifact");
    assert_eq!(artifact_resp.status(), reqwest::StatusCode::OK);
    let served_bytes = artifact_resp.bytes().await.expect("read artifact bytes");
    assert_eq!(served_bytes.as_ref(), TEST_INSTALLER_PAYLOAD);

    // 5. Wrong token -> 403 Forbidden
    let bad_token_url = format!(
        "http://127.0.0.1:{}/{}/latest.json",
        guard.port,
        "0".repeat(64)
    );
    let bad_token_resp = client
        .get(&bad_token_url)
        .send()
        .await
        .expect("GET wrong token");
    assert_eq!(bad_token_resp.status(), reqwest::StatusCode::FORBIDDEN);

    // 6. Unknown path with valid token -> 404 Not Found
    let unknown_path_url = format!(
        "http://127.0.0.1:{}/{}/does-not-exist.exe",
        guard.port, guard.token
    );
    let unknown_resp = client
        .get(&unknown_path_url)
        .send()
        .await
        .expect("GET unknown file");
    assert_eq!(unknown_resp.status(), reqwest::StatusCode::NOT_FOUND);

    // 7. POST method -> rejected (403 Forbidden)
    let post_resp = client
        .post(&guard.manifest_url)
        .body("malicious")
        .send()
        .await
        .expect("POST manifest");
    assert!(
        post_resp.status() == reqwest::StatusCode::FORBIDDEN
            || post_resp.status() == reqwest::StatusCode::METHOD_NOT_ALLOWED
    );

    // 8. Dropping RAII guard deletes temp dir and shuts down listener
    let saved_manifest_url = guard.manifest_url.clone();
    drop(guard);
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;

    assert!(
        !temp_dir_path.exists(),
        "TempDir must be automatically deleted when OfflineUpdateServerGuard drops"
    );
    let after_drop = client.get(&saved_manifest_url).send().await;
    assert!(
        after_drop.is_err(),
        "Loopback server must stop accepting connections after guard drop"
    );
}

#[test]
fn offline_zip_rejects_zip_slip_missing_manifest_downgrade_and_tampered_artifact() {
    let dir = tempfile::tempdir().expect("tempdir");

    // 1. Zip Slip attack (`../evil.txt`)
    let zip_slip_path = dir.path().join("zip_slip.zip");
    write_zip_entries(&zip_slip_path, &[("../evil.txt", b"pwned")]);
    let slip_err = extract_and_validate_offline_zip(&zip_slip_path, "0.1.0", TEST_PUBKEY_B64)
        .err()
        .expect("Zip Slip must be rejected");
    assert_eq!(slip_err.code, ErrorCode::UpdatePackageInvalid);
    assert!(
        !dir.path().join("evil.txt").exists(),
        "Zero files may be written outside temp dir on Zip Slip"
    );
    if let Some(parent) = dir.path().parent() {
        assert!(!parent.join("evil.txt").exists());
    }

    // 2. Missing `latest.json`
    let no_manifest_path = dir.path().join("no_manifest.zip");
    write_zip_entries(
        &no_manifest_path,
        &[(TEST_INSTALLER_FILENAME, TEST_INSTALLER_PAYLOAD)],
    );
    let missing_err =
        extract_and_validate_offline_zip(&no_manifest_path, "0.1.0", TEST_PUBKEY_B64)
            .err()
            .expect("missing latest.json must fail");
    assert_eq!(missing_err.code, ErrorCode::UpdatePackageInvalid);

    // 3. Downgrade version (0.0.9 < 0.1.0) & Same version (0.1.0 == 0.1.0)
    let downgrade_zip = dir.path().join("downgrade.zip");
    let downgrade_manifest = build_manifest_json(
        "0.0.9",
        &format!("https://releases.example.com/{TEST_INSTALLER_FILENAME}"),
        TEST_SIGNATURE_B64,
    );
    write_zip_entries(
        &downgrade_zip,
        &[
            ("latest.json", downgrade_manifest.as_bytes()),
            (TEST_INSTALLER_FILENAME, TEST_INSTALLER_PAYLOAD),
        ],
    );
    let downgrade_err =
        extract_and_validate_offline_zip(&downgrade_zip, "0.1.0", TEST_PUBKEY_B64)
            .err()
            .expect("downgrade zip must fail");
    assert_eq!(downgrade_err.code, ErrorCode::UpdatePackageInvalid);

    let same_ver_zip = dir.path().join("same_ver.zip");
    let same_manifest = build_manifest_json(
        "0.1.0",
        &format!("https://releases.example.com/{TEST_INSTALLER_FILENAME}"),
        TEST_SIGNATURE_B64,
    );
    write_zip_entries(
        &same_ver_zip,
        &[
            ("latest.json", same_manifest.as_bytes()),
            (TEST_INSTALLER_FILENAME, TEST_INSTALLER_PAYLOAD),
        ],
    );
    let same_err = extract_and_validate_offline_zip(&same_ver_zip, "0.1.0", TEST_PUBKEY_B64)
        .err()
        .expect("same version zip must fail");
    assert_eq!(same_err.code, ErrorCode::UpdatePackageInvalid);

    // 4. 1-byte tampered artifact inside ZIP -> UpdateSignatureInvalid
    let tampered_zip = dir.path().join("tampered.zip");
    let mut tampered_bytes = TEST_INSTALLER_PAYLOAD.to_vec();
    tampered_bytes[12] ^= 0xFF;
    let valid_manifest = build_manifest_json(
        "0.1.1",
        &format!("https://releases.example.com/{TEST_INSTALLER_FILENAME}"),
        TEST_SIGNATURE_B64,
    );
    write_zip_entries(
        &tampered_zip,
        &[
            ("latest.json", valid_manifest.as_bytes()),
            (TEST_INSTALLER_FILENAME, &tampered_bytes),
        ],
    );
    let tampered_err =
        extract_and_validate_offline_zip(&tampered_zip, "0.1.0", TEST_PUBKEY_B64)
            .err()
            .expect("tampered artifact in zip must fail");
    assert_eq!(tampered_err.code, ErrorCode::UpdateSignatureInvalid);

    // 5. Companion `.sig` mismatch -> UpdateSignatureInvalid
    let sig_mismatch_zip = dir.path().join("sig_mismatch.zip");
    let sig_filename = format!("{TEST_INSTALLER_FILENAME}.sig");
    write_zip_entries(
        &sig_mismatch_zip,
        &[
            ("latest.json", valid_manifest.as_bytes()),
            (TEST_INSTALLER_FILENAME, TEST_INSTALLER_PAYLOAD),
            (&sig_filename, b"mismatched-sig-content"),
        ],
    );
    let mismatch_err =
        extract_and_validate_offline_zip(&sig_mismatch_zip, "0.1.0", TEST_PUBKEY_B64)
            .err()
            .expect("mismatched companion .sig must fail");
    assert_eq!(mismatch_err.code, ErrorCode::UpdateSignatureInvalid);
}

#[tokio::test]
async fn wiremock_online_latest_json_and_db_updater_state_persistence() {
    let server = MockServer::start().await;
    let artifact_url = format!("{}/{TEST_INSTALLER_FILENAME}", server.uri());
    let manifest_body = build_manifest_json("0.1.1", &artifact_url, TEST_SIGNATURE_B64);

    Mock::given(method("GET"))
        .and(path("/latest.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_string(manifest_body),
        )
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path(format!("/{TEST_INSTALLER_FILENAME}")))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/octet-stream")
                .set_body_bytes(TEST_INSTALLER_PAYLOAD.to_vec()),
        )
        .mount(&server)
        .await;

    // 1. Local wiremock URL is allowed by endpoint validator
    let endpoint_url = format!("{}/latest.json", server.uri());
    let validated_endpoint =
        validate_update_endpoint_url(&endpoint_url).expect("loopback wiremock URL allowed");

    // 2. Fetch `latest.json`, parse, compare SemVer, fetch artifact & verify Ed25519 signature
    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("reqwest client");
    let raw_manifest = client
        .get(&validated_endpoint)
        .send()
        .await
        .expect("GET mock latest.json")
        .text()
        .await
        .expect("read manifest text");
    let manifest = parse_latest_manifest(&raw_manifest).expect("parse mock latest.json");
    assert_eq!(
        compare_versions("0.1.0", &manifest.version).expect("compare semver"),
        VersionComparison::UpgradeAvailable
    );

    let win_artifact = manifest.windows_x86_64().expect("win artifact");
    let downloaded_bytes = client
        .get(&win_artifact.url)
        .send()
        .await
        .expect("GET mock installer")
        .bytes()
        .await
        .expect("read mock installer bytes");
    verify_minisign_signature(TEST_PUBKEY_B64, &downloaded_bytes, &win_artifact.signature)
        .expect("downloaded wiremock artifact signature must verify");

    // 3. Persist `last_update_check_at` & `skipped_update_version` in SQLite temp DB
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState::new");
    state.with_db(db::init_database).expect("init_database");

    let checked_ts = "2026-12-27T14:30:00Z";
    state
        .with_db(|conn| db::record_last_update_check_at(conn, checked_ts))
        .expect("record_last_update_check_at");

    let after_check = state
        .with_db(db::get_app_settings)
        .expect("get_app_settings after check");
    assert_eq!(
        after_check.last_update_check_at.as_deref(),
        Some(checked_ts)
    );

    // Skip version via updater helper (normalizes leading `v`)
    let after_skip = skip_update_version_internal(&state, Some("v0.1.1"))
        .expect("skip_update_version_internal");
    assert_eq!(after_skip.skipped_update_version.as_deref(), Some("0.1.1"));

    // Invalid semver skip is rejected
    let invalid_skip_err = skip_update_version_internal(&state, Some("bad-ver"))
        .expect_err("invalid skipped semver must fail");
    assert_eq!(invalid_skip_err.code, ErrorCode::ValidationError);

    // Clear skipped version with None
    let after_clear =
        skip_update_version_internal(&state, None).expect("clear skipped version");
    assert_eq!(after_clear.skipped_update_version, None);

    // Cancel helper returns false cleanly when no download is active
    let cancelled = cancel_update_download_internal(&state, Some("upd-nonexistent"))
        .await
        .expect("cancel_update_download_internal");
    assert!(!cancelled);
}
