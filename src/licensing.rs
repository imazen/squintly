//! Per-corpus license registry.
//!
//! Squintly never claims to know the license of every individual image — that
//! information is generally not in corpus-builder's manifest. What we *do*
//! know is the *corpus* an image came from, and corpora carry policies. This
//! module surfaces the policy so the curator and rating UIs can show honest
//! attribution and downstream consumers (training pipelines) can filter by
//! license posture.
//!
//! When per-image attribution exists in the manifest (`license_id`,
//! `license_url`), the database row carries it; the registry below is the
//! fallback when the manifest only tells us the corpus.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LicensePolicy {
    /// Stable id used in DB rows and TSV exports.
    pub id: &'static str,
    /// Human-readable label.
    pub label: &'static str,
    /// SPDX-style identifier or "mixed" / "research-only".
    pub spdx_or_status: &'static str,
    /// One-sentence policy text shown in UI badges.
    pub summary: &'static str,
    /// Permanent reference URL for full terms.
    pub terms_url: &'static str,
    /// Whether redistributing the original bytes is permitted.
    pub redistribute_bytes: bool,
    /// Whether commercial training is permitted.
    pub commercial_training: bool,
    /// Whether attribution is required when redistributing.
    pub attribution_required: bool,
}

/// Look up policy by corpus name (matches corpus-builder's `corpus`/`source_label`
/// columns). Returns `MIXED_RESEARCH` if unknown.
pub fn lookup(corpus: &str) -> &'static LicensePolicy {
    let lower = corpus.to_ascii_lowercase();
    for entry in REGISTRY {
        for prefix in entry.match_prefixes {
            if lower.starts_with(prefix) {
                return entry.policy;
            }
        }
    }
    &MIXED_RESEARCH
}

/// Get a policy by its stable id (used when DB rows persist `license_id`).
pub fn by_id(id: &str) -> &'static LicensePolicy {
    for p in ALL_POLICIES {
        if p.id == id {
            return p;
        }
    }
    &MIXED_RESEARCH
}

struct Entry {
    match_prefixes: &'static [&'static str],
    policy: &'static LicensePolicy,
}

pub const UNSPLASH: LicensePolicy = LicensePolicy {
    id: "unsplash",
    label: "Unsplash License",
    spdx_or_status: "Unsplash-License",
    summary: "Free to use. No attribution required, but credit appreciated. No selling unmodified.",
    terms_url: "https://unsplash.com/license",
    redistribute_bytes: true,
    commercial_training: true,
    attribution_required: false,
};

pub const WIKIMEDIA: LicensePolicy = LicensePolicy {
    id: "wikimedia-mixed",
    label: "Wikimedia Commons (mixed)",
    spdx_or_status: "mixed-CC",
    summary: "Mixed CC-BY / CC-BY-SA / CC0 — per-image attribution required when known.",
    terms_url: "https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia",
    redistribute_bytes: true,
    commercial_training: true,
    attribution_required: true,
};

pub const CC_INDEX: LicensePolicy = LicensePolicy {
    id: "common-crawl",
    label: "Common Crawl Index",
    spdx_or_status: "research-fair-use",
    summary: "Crawled web images. Research/fair-use only. Do not redistribute bytes.",
    terms_url: "https://commoncrawl.org/terms-of-use",
    redistribute_bytes: false,
    commercial_training: false,
    attribution_required: true,
};

pub const FLICKR_PHOTO: LicensePolicy = LicensePolicy {
    id: "flickr-mixed",
    label: "Flickr (mixed CC)",
    spdx_or_status: "mixed-CC",
    summary: "Per-photo CC license — see source URL for terms.",
    terms_url: "https://www.flickr.com/creativecommons/",
    redistribute_bytes: true,
    commercial_training: false,
    attribution_required: true,
};

pub const GITHUB_REPRO: LicensePolicy = LicensePolicy {
    id: "github-issues",
    label: "GitHub issue repros",
    spdx_or_status: "research-fair-use",
    summary: "Bug-report attachments scraped from public issues. Research only.",
    terms_url: "https://docs.github.com/en/site-policy/github-terms",
    redistribute_bytes: false,
    commercial_training: false,
    attribution_required: true,
};

pub const GENERATED_BUILT: LicensePolicy = LicensePolicy {
    id: "generated-built",
    label: "Built corpus (re-encoded)",
    spdx_or_status: "derived-mixed",
    summary: "Re-encoded variants of the source corpora. Inherits source license.",
    terms_url: "https://github.com/imazen/squintly/blob/main/docs/HANDOFF.md#19-reading-list",
    redistribute_bytes: false,
    commercial_training: false,
    attribution_required: true,
};

// ---- imazen-26 -------------------------------------------------------------
// The corpus is a *mix*, and its licensing is settled and documented with the
// corpus itself (PROVENANCE.md + per-folder files). Splitting it into several
// policies rather than one keeps the badge on each trial honest — a
// US-government document and a third-party screenshot do not share terms.

pub const IMAZEN26_USGOV_PD: LicensePolicy = LicensePolicy {
    id: "imazen26-usgov-pd",
    label: "US Government (public domain)",
    spdx_or_status: "public-domain",
    summary: "Works of the US federal government (NASA, NOAA, NPS, IRS, USPTO, Federal Register). Public domain under 17 U.S.C. §105.",
    terms_url: "https://www.usa.gov/government-copyright",
    redistribute_bytes: true,
    commercial_training: true,
    attribution_required: false,
};

pub const IMAZEN26_PUBLIC_DOMAIN: LicensePolicy = LicensePolicy {
    id: "imazen26-public-domain",
    label: "Public domain (archival scans)",
    spdx_or_status: "public-domain",
    summary: "Out-of-copyright works digitised by the Internet Archive / Library of Congress, plus CC0 icon sets.",
    terms_url: "https://github.com/imazen/squintly/blob/main/DEPLOY.md#15-the-imazen-26-demo-corpus",
    redistribute_bytes: true,
    commercial_training: true,
    attribution_required: false,
};

pub const IMAZEN26_OWNED: LicensePolicy = LicensePolicy {
    id: "imazen26-owned",
    label: "Operator's own work",
    spdx_or_status: "owned",
    summary: "Photographs, plots and generated imagery produced by the study operator and contributed to this corpus.",
    terms_url: "https://github.com/imazen/squintly/blob/main/DEPLOY.md#15-the-imazen-26-demo-corpus",
    redistribute_bytes: true,
    commercial_training: true,
    attribution_required: false,
};

/// Screenshots of third-party sites. Useful research material — squintly#4
/// specifically needs screen/UI content — but redistributing the bytes is a
/// different question from measuring against them, so this policy says so
/// rather than quietly claiming more than we have.
pub const IMAZEN26_SCREENSHOTS: LicensePolicy = LicensePolicy {
    id: "imazen26-screenshots",
    label: "Screenshots (research only)",
    spdx_or_status: "research-fair-use",
    summary: "Screenshots of third-party web pages, captured for quality measurement. Not cleared for redistribution.",
    terms_url: "https://github.com/imazen/squintly/blob/main/DEPLOY.md#15-the-imazen-26-demo-corpus",
    redistribute_bytes: false,
    commercial_training: false,
    attribution_required: true,
};

pub const MIXED_RESEARCH: LicensePolicy = LicensePolicy {
    id: "mixed-research",
    label: "Mixed (research only)",
    spdx_or_status: "research-fair-use",
    summary: "Mixed-provenance research corpus. Treat as fair-use; do not redistribute.",
    terms_url: "https://github.com/imazen/squintly/blob/main/CLAUDE.md",
    redistribute_bytes: false,
    commercial_training: false,
    attribution_required: true,
};

pub const BENCHMARK_PUBLIC: LicensePolicy = LicensePolicy {
    id: "benchmark-public",
    label: "Public codec benchmark (CC / research)",
    spdx_or_status: "mixed-CC-benchmark",
    summary: "Publicly published image-compression evaluation benchmarks (CID22, CLIC, GB82-SC, QOI-Web). Held-out evaluation only.",
    terms_url: "https://github.com/imazen/codec-corpus",
    redistribute_bytes: true,
    commercial_training: false,
    attribution_required: true,
};

const ALL_POLICIES: &[&LicensePolicy] = &[
    &UNSPLASH,
    &WIKIMEDIA,
    &CC_INDEX,
    &FLICKR_PHOTO,
    &GITHUB_REPRO,
    &GENERATED_BUILT,
    &IMAZEN26_USGOV_PD,
    &IMAZEN26_PUBLIC_DOMAIN,
    &IMAZEN26_OWNED,
    &IMAZEN26_SCREENSHOTS,
    &BENCHMARK_PUBLIC,
    &MIXED_RESEARCH,
];

const REGISTRY: &[Entry] = &[
    // imazen-26 entries come first: `lookup` is prefix-based and first-match,
    // and these corpus names are the more specific ones.
    //
    // Two naming schemes are covered. The numbered ones
    // (`imazen26-5300-noaa-hurricane-documents`) come from the canonical
    // stratified corpus `codec-corpus/imazen-26-png-v3`; the bare ones from the
    // older local-folder build. `build_demo_corpus.py::R2_STRATA` declares the
    // same mapping on the Python side — `every_v3_stratum_has_a_real_policy`
    // below is the guard against the two drifting apart, because a stratum that
    // falls through to MIXED_RESEARCH mislabels the badge on every one of its
    // trials without failing anything.
    Entry {
        match_prefixes: &[
            "imazen26-5000-",
            "imazen26-5200-",
            "imazen26-5300-",
            "imazen26-15000-",
            "imazen26-15200-",
            "imazen26-15300-",
            "imazen26-office-documents",
            "imazen26-nasa",
            "imazen26-noaa",
            "imazen26-parks",
        ],
        policy: &IMAZEN26_USGOV_PD,
    },
    Entry {
        match_prefixes: &[
            "imazen26-3000-",
            "imazen26-3300-",
            "imazen26-6000-",
            "imazen26-6600-",
            "imazen26-6800-",
            "imazen26-13000-",
            "imazen26-13300-",
            "imazen26-16000-",
            "imazen26-16600-",
            "imazen26-16800-",
            "imazen26-illustration-scans",
            "imazen26-icons",
            "imazen26-loc",
        ],
        policy: &IMAZEN26_PUBLIC_DOMAIN,
    },
    Entry {
        match_prefixes: &[
            "imazen26-1000-",
            "imazen26-1200-",
            "imazen26-1400-",
            "imazen26-1600-",
            "imazen26-7000-",
            "imazen26-9000-",
            "imazen26-9094-",
            "imazen26-9226-",
            "imazen26-11000-",
            "imazen26-11200-",
            "imazen26-11400-",
            "imazen26-11600-",
            "imazen26-17000-",
            "imazen26-19000-",
            "imazen26-photo-own",
        ],
        policy: &IMAZEN26_OWNED,
    },
    Entry {
        match_prefixes: &[
            "imazen26-8000-",
            "imazen26-8100-",
            "imazen26-18000-",
            "imazen26-18100-",
            "imazen26-screen-ui",
        ],
        policy: &IMAZEN26_SCREENSHOTS,
    },
    Entry {
        match_prefixes: &[
            "imazen26-2000-",
            "imazen26-2200-",
            "imazen26-2400-",
            "imazen26-12000-",
            "imazen26-12200-",
            "imazen26-12400-",
        ],
        policy: &UNSPLASH,
    },
    Entry {
        match_prefixes: &[
            "gb82-sc", "gb82_sc", "qoi-web", "qoi_web", "cid22", "clic2025",
        ],
        policy: &BENCHMARK_PUBLIC,
    },
    Entry {
        match_prefixes: &["unsplash"],
        policy: &UNSPLASH,
    },
    Entry {
        match_prefixes: &["wikimedia", "wide-gamut", "wikimedia-webshapes"],
        policy: &WIKIMEDIA,
    },
    Entry {
        match_prefixes: &["cc-index", "scraping/cc", "common-crawl"],
        policy: &CC_INDEX,
    },
    Entry {
        match_prefixes: &["flickr"],
        policy: &FLICKR_PHOTO,
    },
    Entry {
        match_prefixes: &["github-issues", "repro-images"],
        policy: &GITHUB_REPRO,
    },
    Entry {
        match_prefixes: &["corpus/", "built", "generated", "png-", "gif-", "apng"],
        policy: &GENERATED_BUILT,
    },
];

/// All known policies, for the welcome-screen credits panel.
pub fn all_policies() -> &'static [&'static LicensePolicy] {
    ALL_POLICIES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsplash_corpus_resolves() {
        let p = lookup("unsplash-webp");
        assert_eq!(p.id, "unsplash");
        assert!(p.redistribute_bytes);
    }

    #[test]
    fn wikimedia_resolves() {
        let p = lookup("wikimedia-webshapes");
        assert_eq!(p.id, "wikimedia-mixed");
    }

    #[test]
    fn unknown_falls_back_to_mixed_research() {
        let p = lookup("never-heard-of-this-corpus");
        assert_eq!(p.id, "mixed-research");
        assert!(!p.redistribute_bytes);
    }

    #[test]
    fn lookup_is_case_insensitive() {
        let p = lookup("UNSPLASH-WEBP-extra");
        assert_eq!(p.id, "unsplash");
    }

    #[test]
    fn by_id_round_trip() {
        let p = lookup("unsplash");
        let q = by_id(p.id);
        assert_eq!(q.id, p.id);
    }

    /// Every stratum of the canonical corpus must resolve to a real policy.
    ///
    /// The trial badge is derived with `lookup(source.corpus)` — the
    /// `license_id` the builder writes into its meta files is not read by
    /// `coefficient::SourceMeta` at all. So a stratum missing from REGISTRY
    /// does not fail anything; it silently labels every trial from that
    /// stratum "Mixed (research only)", which is both wrong and the sort of
    /// wrong nobody notices.
    ///
    /// Keep this list in sync with `scripts/build_demo_corpus.py::R2_STRATA`.
    #[test]
    fn every_v3_stratum_has_a_real_policy() {
        let strata = [
            "1000-lilith-photos-general",
            "1200-lilith-interiors",
            "1400-lilith-nature",
            "1600-lilith-food",
            "2000-unsplash-people",
            "2200-unsplash-renders",
            "2400-unsplash-textures",
            "3000-art-institute-of-chicago-photos",
            "3300-met-museum-photos",
            "5000-national-park-service-brochures",
            "5200-epa-climate-impact-2021-report",
            "5300-noaa-hurricane-documents",
            "6000-lilith-scans-public-patents",
            "6600-ia-scans-manuscript-illustrations",
            "6800-ia-scans-manuscript-text",
            "7000-lilith-plots",
            "8000-lilith-mobile-screenshots",
            "8100-lilith-web-screenshots",
            "9000-lilith-ai-clipart",
            "9094-lilith-ai-illustrations",
            "9226-lilith-ai-products",
        ];
        for s in strata {
            let corpus = format!("imazen26-{s}");
            let p = lookup(&corpus);
            assert_ne!(
                p.id, MIXED_RESEARCH.id,
                "stratum {corpus} fell through to the research-only fallback; \
                 add it to REGISTRY"
            );
        }
    }

    /// Spot-check that the grouping is actually right, not merely non-fallback.
    #[test]
    fn v3_strata_map_to_the_expected_policies() {
        assert_eq!(
            lookup("imazen26-5300-noaa-hurricane-documents").id,
            "imazen26-usgov-pd"
        );
        assert_eq!(
            lookup("imazen26-6800-ia-scans-manuscript-text").id,
            "imazen26-public-domain"
        );
        assert_eq!(lookup("imazen26-7000-lilith-plots").id, "imazen26-owned");
        assert_eq!(
            lookup("imazen26-8100-lilith-web-screenshots").id,
            "imazen26-screenshots"
        );
        assert_eq!(lookup("imazen26-2000-unsplash-people").id, "unsplash");
    }
}
