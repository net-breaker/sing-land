#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release(
        tag: &str,
        draft: bool,
        prerelease: bool,
        has_manifest: bool,
    ) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.to_string(),
            html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"),
            body: Some(format!("Notes for {tag}")),
            published_at: Some("2026-12-30T00:00:00Z".to_string()),
            draft,
            prerelease,
            assets: if has_manifest {
                vec![GitHubReleaseAsset {
                    name: "latest.json".to_string(),
                    browser_download_url: format!(
                        "https://github.com/{GITHUB_REPO}/releases/download/{tag}/latest.json"
                    ),
                }]
            } else {
                vec![]
            },
        }
    }

    #[test]
    fn parses_and_compares_semver_tags() {
        assert_eq!(parse_semver_tag("v0.0.6"), Some(Version::new(0, 0, 6)));
        assert_eq!(parse_semver_tag("0.1.0-alpha.2"), Version::parse("0.1.0-alpha.2").ok());
        assert_eq!(parse_semver_tag("pre-alpha-4"), None);

        assert!(is_newer_version("0.0.5", "0.0.6"));
        assert!(is_newer_version("0.0.5", "v0.0.6-alpha.1"));
        assert!(is_newer_version("0.0.6-alpha.1", "0.0.6"));
        assert!(!is_newer_version("0.0.5", "0.0.5"));
        assert!(!is_newer_version("0.0.6", "0.0.5"));
    }

    #[test]
    fn selects_highest_eligible_github_release() {
        let releases = vec![
            sample_release("v0.0.8", true, false, true),
            sample_release("v0.0.7-alpha.1", false, true, true),
            sample_release("v0.0.6", false, false, true),
            sample_release("v0.0.5", false, false, false),
            sample_release("pre-alpha-4", false, true, false),
        ];

        let stable = select_github_release(&releases, false, true).unwrap();
        assert_eq!(stable.tag_name, "v0.0.6");

        let pre = select_github_release(&releases, true, true).unwrap();
        assert_eq!(pre.tag_name, "v0.0.7-alpha.1");
        assert!(find_manifest_asset_url(pre)
            .unwrap()
            .as_str()
            .ends_with("/v0.0.7-alpha.1/latest.json"));
    }

    #[test]
    fn checks_skipped_version_matching_and_local_proxy_url() {
        let settings = UpdaterSettings {
            skipped_version: Some("v0.0.6".to_string()),
            ..UpdaterSettings::default()
        };
        assert!(is_version_skipped(&settings, "0.0.6"));
        assert!(is_version_skipped(&settings, "v0.0.6"));
        assert!(!is_version_skipped(&settings, "0.0.7"));

        assert_eq!(resolve_local_proxy_url(false, 7890), None);
        assert_eq!(resolve_local_proxy_url(true, 0), None);
        assert_eq!(
            resolve_local_proxy_url(true, 7890).unwrap().as_str(),
            "http://127.0.0.1:7890/"
        );
    }

    #[test]
    fn persists_and_loads_updater_settings() {
        let temp_dir = std::env::temp_dir().join(format!(
            "singland-updater-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let mgr = SettingsManager::new(&temp_dir).unwrap();
        assert_eq!(load_updater_settings(&mgr), UpdaterSettings::default());

        let updated = UpdaterSettings {
            auto_check: false,
            auto_download: true,
            include_prerelease: true,
            skipped_version: Some("0.0.9".to_string()),
        };
        let saved = persist_updater_settings(&mgr, &updated).unwrap();
        assert_eq!(saved, updated);
        assert_eq!(load_updater_settings(&mgr), updated);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
