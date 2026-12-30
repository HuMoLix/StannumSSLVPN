/// Converts a build tag (`vYYYYMMDDHHMM[a-z]`) into a lossless, strictly ordered
/// SemVer string (`YYYY.(M*100+D).((HH*100+MM)*26+(letter-'a'))`).
/// Every numeric component stays within `0..=65535`, satisfying Cargo, `semver`,
/// NSIS/Windows `VIProductVersion`, macOS bundle versions, and Linux `.deb` rules.
pub fn build_tag_to_semver(tag: &str) -> Option<String> {
    let body = tag.strip_prefix('v')?;
    if body.len() != 13 {
        return None;
    }
    let bytes = body.as_bytes();
    if !bytes[..12].iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let suffix = bytes[12];
    if !suffix.is_ascii_lowercase() {
        return None;
    }

    let year: u16 = body[0..4].parse().ok()?;
    let month: u16 = body[4..6].parse().ok()?;
    let day: u16 = body[6..8].parse().ok()?;
    let hour: u16 = body[8..10].parse().ok()?;
    let minute: u16 = body[10..12].parse().ok()?;

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }

    let minor = month * 100 + day;
    let patch = (hour * 100 + minute) * 26 + u16::from(suffix - b'a');
    Some(format!("{year}.{minor}.{patch}"))
}

/// Decodes an encoded SemVer string (`YYYY.(M*100+D).((HH*100+MM)*26+(letter-'a'))`)
/// back to its build tag (`vYYYYMMDDHHMM[a-z]`).
pub fn semver_to_build_tag(version: &str) -> Option<String> {
    let clean = version.strip_prefix('v').unwrap_or(version);
    let mut parts = clean.split('.');
    let major: u16 = parts.next()?.parse().ok()?;
    let minor: u16 = parts.next()?.parse().ok()?;
    let patch: u16 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }

    if !(2000..=9999).contains(&major) {
        return None;
    }
    let month = minor / 100;
    let day = minor % 100;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let hhmm = patch / 26;
    let letter_idx = (patch % 26) as u8;
    let hour = hhmm / 100;
    let minute = hhmm % 100;
    if hour > 23 || minute > 59 {
        return None;
    }

    let letter = (b'a' + letter_idx) as char;
    Some(format!(
        "v{major:04}{month:02}{day:02}{hour:02}{minute:02}{letter}"
    ))
}

/// Formats any build tag or SemVer string as the user-facing version tag.
pub fn format_display_version(raw: &str) -> String {
    if build_tag_to_semver(raw).is_some() {
        return raw.to_string();
    }
    if let Some(tag) = semver_to_build_tag(raw) {
        return tag;
    }
    if raw.starts_with('v') {
        raw.to_string()
    } else {
        format!("v{raw}")
    }
}

/// Parses a build tag (`vYYYYMMDDHHMM[a-z]`) or SemVer (`major.minor.patch`) into a
/// comparable `(major, minor, patch)` tuple.
pub fn parse_comparable_version(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let semver = build_tag_to_semver(trimmed).unwrap_or_else(|| {
        trimmed
            .strip_prefix('v')
            .unwrap_or(trimmed)
            .split('-')
            .next()
            .unwrap_or(trimmed)
            .to_string()
    });
    let mut parts = semver.split('.');
    let major: u64 = parts.next()?.parse().ok()?;
    let minor: u64 = parts.next()?.parse().ok()?;
    let patch: u64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Compares two build tags or SemVer strings semantically.
pub fn compare_versions(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    Some(parse_comparable_version(a)?.cmp(&parse_comparable_version(b)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_build_tags_and_semver() {
        for tag in [
            "v202601010000a",
            "v202612261908a",
            "v202612261908z",
            "v202612261909a",
            "v202612312359z",
            "v202701010000a",
        ] {
            let semver = build_tag_to_semver(tag).expect("valid build tag");
            assert_eq!(semver_to_build_tag(&semver).as_deref(), Some(tag));
            assert_eq!(format_display_version(&semver), tag);
            assert_eq!(format_display_version(tag), tag);
        }
        assert_eq!(
            build_tag_to_semver("v202612261908a").as_deref(),
            Some("2026.1226.49608")
        );
    }

    #[test]
    fn preserves_strict_ordering_across_minutes_and_days() {
        let tags = [
            "v202601010000a",
            "v202612261908a",
            "v202612261908b",
            "v202612261909a",
            "v202612262359z",
            "v202612270000a",
            "v202701010000a",
        ];
        let parsed: Vec<(u16, u16, u16)> = tags
            .iter()
            .map(|t| {
                let s = build_tag_to_semver(t).unwrap();
                let mut p = s.split('.').map(|x| x.parse::<u16>().unwrap());
                (p.next().unwrap(), p.next().unwrap(), p.next().unwrap())
            })
            .collect();
        for pair in parsed.windows(2) {
            assert!(pair[0] < pair[1], "{:?} should be < {:?}", pair[0], pair[1]);
        }
    }

    #[test]
    fn rejects_invalid_tags_and_falls_back_for_legacy_semver() {
        assert!(build_tag_to_semver("1.0.0").is_none());
        assert!(build_tag_to_semver("v202613010000a").is_none());
        assert!(build_tag_to_semver("v202612262400a").is_none());
        assert!(build_tag_to_semver("v202612261908A").is_none());
        assert_eq!(semver_to_build_tag("1.0.0"), None);
        assert_eq!(format_display_version("1.0.0"), "v1.0.0");
        assert_eq!(format_display_version("v1.0.0"), "v1.0.0");
    }

    #[test]
    fn compares_build_tags_and_semver_across_formats() {
        use std::cmp::Ordering;

        assert_eq!(
            compare_versions("v202612300535a", "2026.1230.13910"),
            Some(Ordering::Equal)
        );
        assert_eq!(
            compare_versions("v202612300535a", "v202612300536a"),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare_versions("v202612300535b", "v202612300535a"),
            Some(Ordering::Greater)
        );
        assert_eq!(
            compare_versions("1.2.3", "1.2.4-beta"),
            Some(Ordering::Less)
        );
        assert_eq!(compare_versions("invalid", "1.0.0"), None);
    }
}
