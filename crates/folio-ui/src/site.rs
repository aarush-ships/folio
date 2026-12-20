//! Site-wide constants (mirrors `lib/site-config.ts`).

pub const SITE_NAME: &str = "Folio";
pub const SITE_AUTHOR: &str = "aarush-ships";
pub const GITHUB_REPO: &str = "https://github.com/aarush-ships/folio";
pub const GITHUB_PROFILE: &str = "https://github.com/aarush-ships";
pub const RELEASES_URL: &str = "https://github.com/aarush-ships/folio/releases/latest";

/// Router base path, e.g. `/folio` for GitHub Pages. Set `FOLIO_BASE` at build time.
pub const BASE: &str = match option_env!("FOLIO_BASE") {
    Some(base) => base,
    None => "",
};

pub struct NavLink {
    pub href: &'static str,
    pub label: &'static str,
}

pub const NAV_LINKS: [NavLink; 3] = [
    NavLink {
        href: "/workbench",
        label: "Workbench",
    },
    NavLink {
        href: "/docs",
        label: "Docs",
    },
    NavLink {
        href: "/security",
        label: "Security",
    },
];

/// Prefix a site path with [`BASE`] for plain `<a>` / asset links.
pub fn asset(path: &str) -> String {
    format!("{BASE}{path}")
}
