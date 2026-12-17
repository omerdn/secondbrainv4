//! Whether this build is still supported (`GET /client/policy`, ADR-0023, T8.4.4).

use contracts::client::{ClientPolicy, PlatformPolicy};

use crate::api::Platform;

/// The policy for `platform`: macOS and Windows share the desktop one.
pub fn policy_for(policy: &ClientPolicy, platform: Platform) -> &PlatformPolicy {
    match platform {
        Platform::MacOs | Platform::Windows => &policy.desktop,
        Platform::Android => &policy.android,
        Platform::Ios => &policy.ios,
    }
}

fn parts(version: &str) -> Option<[u64; 3]> {
    let mut parts = version
        .trim()
        .split('.')
        .map(|part| part.parse::<u64>().ok());
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}

/// `false` only when `current` is older than a readable `minimum`: a version either side cannot
/// read never locks anyone out.
pub fn is_supported(current: &str, minimum: Option<&str>) -> bool {
    match (parts(current), minimum.and_then(parts)) {
        (Some(current), Some(minimum)) => current >= minimum,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_than_the_minimum_is_not_supported() {
        assert!(is_supported("0.2.0", Some("0.2.0")));
        assert!(is_supported("0.10.0", Some("0.9.9")));
        assert!(is_supported("1.0.0", None));
        assert!(!is_supported("0.1.0", Some("0.2.0")));
        assert!(!is_supported("0.2.9", Some("0.10.0")));
        // Unreadable versions do not lock anyone out.
        assert!(is_supported("0.1.0", Some("next")));
        assert!(is_supported("0.1", Some("0.2.0")));
    }

    #[test]
    fn desktops_share_a_policy() {
        let policy = ClientPolicy {
            desktop: PlatformPolicy {
                min_version: Some("1.0.0".into()),
                download_url: None,
            },
            ..ClientPolicy::default()
        };
        for platform in [Platform::MacOs, Platform::Windows] {
            assert_eq!(
                policy_for(&policy, platform).min_version.as_deref(),
                Some("1.0.0")
            );
        }
        assert_eq!(policy_for(&policy, Platform::Android).min_version, None);
    }
}
