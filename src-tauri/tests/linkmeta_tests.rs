//! Integration tests for SSRF-safe public link metadata fetching (`linkmeta`),
//! IP blocklist coverage, Cookie-less HTTP requests, cover image magic validation,
//! 2MB HTML truncation, redirect enforcement, and graceful degradation.

use std::net::IpAddr;
use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::linkmeta::{
    fetch_link_metadata_internal, fetch_link_metadata_with_policy, is_forbidden_ip,
    LinkFetchPolicy,
};
use origicue_desktop_lib::models::{FetchLinkMetadataPayload, LinkMetadataStatus};
use origicue_desktop_lib::state::AppState;

fn make_png_bytes() -> Vec<u8> {
    let img = RgbaImage::from_pixel(24, 24, Rgba([220, 90, 60, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .expect("encode png");
    cursor.into_inner()
}

#[test]
fn forbidden_ip_matrix_blocks_all_private_loopback_cgnat_linklocal_and_mapped_ipv6() {
    let forbidden = [
        "127.0.0.1",
        "127.255.255.254",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.254",
        "192.168.1.1",
        "169.254.169.254",
        "100.64.0.1",
        "100.127.255.254",
        "0.0.0.0",
        "224.0.0.1",
        "255.255.255.255",
        "::1",
        "::",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:169.254.169.254",
        "::ffff:192.168.1.10",
    ];
    for raw in forbidden {
        let ip: IpAddr = raw.parse().expect("valid ip");
        assert!(is_forbidden_ip(ip), "expected IP {raw} to be forbidden");
    }

    let allowed = ["93.184.216.34", "1.1.1.1", "2606:2800:220:1:248:1893:25c8:1946"];
    for raw in allowed {
        let ip: IpAddr = raw.parse().expect("valid public ip");
        assert!(!is_forbidden_ip(ip), "expected public IP {raw} to be allowed");
    }
}

#[tokio::test]
async fn production_fetcher_blocks_all_ssrf_targets_and_non_http_schemes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");

    let blocked_urls = [
        "http://127.0.0.1:8080/internal",
        "http://localhost:3000/admin",
        "http://sub.localhost/test",
        "http://10.0.0.1/secret",
        "http://172.16.5.4/secret",
        "http://192.168.1.1/router",
        "http://169.254.169.254/latest/meta-data/",
        "http://[::1]:8080/secret",
        "http://metadata.google.internal/computeMetadata/v1/",
        "file:///C:/Windows/win.ini",
        "javascript:alert(1)",
        "http://user:pass@93.184.216.34/page",
    ];

    for url in blocked_urls {
        let err = fetch_link_metadata_internal(
            &state,
            &FetchLinkMetadataPayload {
                url: url.to_string(),
                item_id: None,
                download_image: Some(true),
            },
        )
        .await
        .expect_err(&format!("production policy MUST block {url}"));
        assert_eq!(err.code, ErrorCode::LinkFetchFailed, "url={url}");
    }
}

#[tokio::test]
async fn fetches_og_metadata_and_saves_cover_image_to_media_without_cookies() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");
    let png_bytes = make_png_bytes();

    let cover_url = format!("{}/assets/cover.png", server.uri());
    let html = format!(
        r#"<!doctype html>
        <html>
        <head>
            <meta charset="utf-8" />
            <title>Fallback Title</title>
            <meta property="og:title" content="OrigiCue &amp; 光影设计指南" />
            <meta property="og:description" content="探索电影感构图与自然布光的实用笔记。" />
            <meta property="og:site_name" content="Design Weekly" />
            <meta property="og:image" content="{cover_url}" />
            <link rel="canonical" href="{}/articles/lighting" />
        </head>
        <body><h1>Hello</h1></body>
        </html>"#,
        server.uri()
    );

    Mock::given(method("GET"))
        .and(path("/articles/lighting"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("set-cookie", "session=secret-cookie-should-not-stick")
                .set_body_string(html),
        )
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/assets/cover.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png_bytes))
        .mount(&server)
        .await;

    let meta = fetch_link_metadata_with_policy(
        &state,
        &FetchLinkMetadataPayload {
            url: format!("{}/articles/lighting", server.uri()),
            item_id: None,
            download_image: Some(true),
        },
        LinkFetchPolicy::allow_private_for_test(),
    )
    .await
    .expect("link fetch should succeed");

    assert_eq!(meta.status, LinkMetadataStatus::Fetched);
    assert_eq!(meta.title.as_deref(), Some("OrigiCue & 光影设计指南"));
    assert_eq!(
        meta.description.as_deref(),
        Some("探索电影感构图与自然布光的实用笔记。")
    );
    assert_eq!(meta.site_name.as_deref(), Some("Design Weekly"));

    let cover_rel = meta.image_media_path.as_deref().expect("cover relative path");
    assert!(cover_rel.starts_with("media/"));
    let cover_abs = meta.image_absolute_path.as_deref().expect("cover abs path");
    assert!(Path::new(cover_abs).is_file());

    // Ensure ZERO Cookie or Authorization headers were sent on either request
    let requests = server.received_requests().await.expect("received requests");
    assert_eq!(requests.len(), 2);
    for req in &requests {
        assert!(!req.headers.contains_key("cookie"), "must never send Cookie");
        assert!(
            !req.headers.contains_key("authorization"),
            "must never send Authorization"
        );
    }
}

#[tokio::test]
async fn truncates_oversized_html_safely_at_2mb_and_still_extracts_head_tags() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");

    let head = r#"<!doctype html><html><head><title>Oversized Document</title><meta property="og:description" content="Head parsed before 2MB cutoff"></head><body>"#;
    // Build > 2.5 MB body
    let mut big_html = String::with_capacity(head.len() + 2_600_000 + 20);
    big_html.push_str(head);
    big_html.push_str(&"A".repeat(2_600_000));
    big_html.push_str("</body></html>");

    Mock::given(method("GET"))
        .and(path("/huge"))
        .respond_with(ResponseTemplate::new(200).set_body_string(big_html))
        .mount(&server)
        .await;

    let meta = fetch_link_metadata_with_policy(
        &state,
        &FetchLinkMetadataPayload {
            url: format!("{}/huge", server.uri()),
            item_id: None,
            download_image: Some(false),
        },
        LinkFetchPolicy::allow_private_for_test(),
    )
    .await
    .expect("oversized HTML must truncate cleanly without error");

    assert_eq!(meta.status, LinkMetadataStatus::Fetched);
    assert_eq!(meta.title.as_deref(), Some("Oversized Document"));
    assert_eq!(
        meta.description.as_deref(),
        Some("Head parsed before 2MB cutoff")
    );
}

#[tokio::test]
async fn enforces_same_origin_redirects_and_degrades_gracefully_on_upstream_500() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");

    // 1. Valid same-origin 2-hop redirect succeeds
    Mock::given(method("GET"))
        .and(path("/r1"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/r2"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r2"))
        .respond_with(ResponseTemplate::new(301).insert_header("location", "/final"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/final"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string("<html><head><title>Redirect Target</title></head></html>"),
        )
        .mount(&server)
        .await;

    let redirected = fetch_link_metadata_with_policy(
        &state,
        &FetchLinkMetadataPayload {
            url: format!("{}/r1", server.uri()),
            item_id: None,
            download_image: Some(false),
        },
        LinkFetchPolicy::allow_private_for_test(),
    )
    .await
    .expect("2-hop same-origin redirect should succeed");
    assert_eq!(redirected.status, LinkMetadataStatus::Fetched);
    assert_eq!(redirected.title.as_deref(), Some("Redirect Target"));

    // 2. Cross-origin redirect MUST be rejected by security policy
    Mock::given(method("GET"))
        .and(path("/evil-redirect"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", "https://evil.example.com/steal"),
        )
        .mount(&server)
        .await;

    let cross_err = fetch_link_metadata_with_policy(
        &state,
        &FetchLinkMetadataPayload {
            url: format!("{}/evil-redirect", server.uri()),
            item_id: None,
            download_image: Some(false),
        },
        LinkFetchPolicy::allow_private_for_test(),
    )
    .await
    .expect_err("cross-origin redirect must be blocked");
    assert_eq!(cross_err.code, ErrorCode::LinkFetchFailed);
    assert!(cross_err.message.contains("安全策略"));

    // 2b. Redirect to non-HTTP scheme (`file://`) must also return explicit LinkFetchFailed (not degrade)
    Mock::given(method("GET"))
        .and(path("/file-redirect"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", "file:///C:/Windows/win.ini"),
        )
        .mount(&server)
        .await;

    let file_redir_err = fetch_link_metadata_with_policy(
        &state,
        &FetchLinkMetadataPayload {
            url: format!("{}/file-redirect", server.uri()),
            item_id: None,
            download_image: Some(false),
        },
        LinkFetchPolicy::allow_private_for_test(),
    )
    .await
    .expect_err("redirect to file:// must be blocked explicitly");
    assert_eq!(file_redir_err.code, ErrorCode::LinkFetchFailed);
    assert!(file_redir_err.message.contains("安全策略"));

    // 3. Upstream HTTP 500 degrades gracefully without blocking item saving
    Mock::given(method("GET"))
        .and(path("/broken-500"))
        .respond_with(ResponseTemplate::new(500).set_body_string("internal error"))
        .mount(&server)
        .await;

    let degraded = fetch_link_metadata_with_policy(
        &state,
        &FetchLinkMetadataPayload {
            url: format!("{}/broken-500", server.uri()),
            item_id: None,
            download_image: Some(false),
        },
        LinkFetchPolicy::allow_private_for_test(),
    )
    .await
    .expect("upstream 500 should degrade gracefully to Failed metadata");
    assert_eq!(degraded.status, LinkMetadataStatus::Failed);
    assert_eq!(
        degraded.canonical_url.as_deref(),
        Some(format!("{}/broken-500", server.uri()).as_str())
    );
    assert!(degraded.site_name.is_some());
}
