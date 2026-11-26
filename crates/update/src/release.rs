//! Where updates come from, and a release as GitHub's release API describes it.

use serde_json::Value;

use crate::{Error, Version};

/// The repository releases come from when nothing else is set: the one the release build was made
/// in (`FRAMECRAFT_UPDATE_REPO` at build time, which the release workflow sets), else FrameCraft's
/// own.
pub const DEFAULT_REPO: &str = match option_env!("FRAMECRAFT_UPDATE_REPO") {
    Some(r) => r,
    None => "ottimai/framecraft",
};

/// The longest address followed.
const MAX_URL: usize = 2048;
/// Release notes beyond this many characters are cut.
const MAX_NOTES: usize = 20_000;
/// The most assets of one release read.
const MAX_ASSETS: usize = 500;

/// Where updates come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A GitHub repository (`owner/repo`): its latest published release. Drafts and pre-releases
    /// are never offered.
    GitHub(String),
    /// A document in the format of GitHub's release API at an `https://` address: a mirror.
    Url(String),
}

impl Default for Source {
    fn default() -> Self {
        Source::parse(DEFAULT_REPO).unwrap_or_else(|_| Source::GitHub("ottimai/framecraft".into()))
    }
}

impl Source {
    /// `owner/repo`, or an `https://` address; empty is the default.
    pub fn parse(text: &str) -> Result<Source, Error> {
        let t = text.trim();
        if t.is_empty() {
            return Ok(Source::default());
        }
        if t.starts_with("https://") {
            return https(t).map(|u| Source::Url(u.to_string()));
        }
        let bad = || Error::Source(t.chars().take(100).collect());
        let (owner, repo) = t.split_once('/').ok_or_else(bad)?;
        let part = |p: &str| {
            (1..=100).contains(&p.len()) && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if part(owner) && part(repo) { Ok(Source::GitHub(format!("{owner}/{repo}"))) } else { Err(bad()) }
    }

    /// The address of the latest release's description.
    pub fn latest_url(&self) -> String {
        match self {
            Source::GitHub(repo) => format!("https://api.github.com/repos/{repo}/releases/latest"),
            Source::Url(u) => u.clone(),
        }
    }

    /// The page that lists the releases, for a person to open; a mirror has none.
    pub fn releases_page(&self) -> Option<String> {
        match self {
            Source::GitHub(repo) => Some(format!("https://github.com/{repo}/releases")),
            Source::Url(_) => None,
        }
    }
}

/// `url` when it is an `https://` address without spaces or control characters.
pub(crate) fn https(url: &str) -> Result<&str, Error> {
    let ok = url.len() <= MAX_URL
        && url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if ok { Ok(url) } else { Err(Error::BadRelease(format!("not an https address: {}", url.chars().take(100).collect::<String>()))) }
}

/// A published release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Its tag (`v0.2.0`).
    pub tag: String,
    pub version: Version,
    /// Its title, or the tag.
    pub name: String,
    /// Its page, for a person to open; empty when the description has none.
    pub page: String,
    /// Its notes (Markdown), cut at [`MAX_NOTES`] characters.
    pub notes: String,
    pub assets: Vec<Asset>,
}

/// One file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    /// Where to download it: GitHub's API address of the asset (which a token can reach in a
    /// private repository), else its download address.
    pub url: String,
    pub size: u64,
    /// The SHA-256 GitHub computed when the file was uploaded (lower-case hex), if it says.
    pub sha256: Option<String>,
}

impl Release {
    /// A release from GitHub's JSON for one release. Assets with a missing name or address are
    /// left out.
    pub fn parse(json: &[u8]) -> Result<Release, Error> {
        let v: Value = serde_json::from_slice(json).map_err(|e| Error::BadRelease(e.to_string()))?;
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        let tag = text(&v, "tag_name");
        if tag.is_empty() || tag.len() > 100 {
            return Err(Error::BadRelease("no tag".into()));
        }
        let version = Version::parse(&tag).ok_or_else(|| Error::BadRelease(format!("tag {tag} is not a version")))?;
        if v.get("draft").and_then(Value::as_bool) == Some(true) || v.get("prerelease").and_then(Value::as_bool) == Some(true) {
            return Err(Error::BadRelease(format!("{tag} is a draft or a pre-release")));
        }
        let name = Some(text(&v, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| tag.clone()).chars().take(200).collect();
        let page = Some(text(&v, "html_url")).filter(|u| https(u).is_ok()).unwrap_or_default();
        let notes = text(&v, "body").chars().take(MAX_NOTES).collect();
        let assets = v.get("assets").and_then(Value::as_array).map(|a| a.iter().take(MAX_ASSETS).filter_map(asset).collect()).unwrap_or_default();
        Ok(Release { tag, version, name, page, notes, assets })
    }

    /// The asset called `name`.
    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == name)
    }
}

fn asset(v: &Value) -> Option<Asset> {
    let s = |k: &str| v.get(k).and_then(Value::as_str);
    let name = s("name")?.trim();
    if name.is_empty() || name.len() > 255 {
        return None;
    }
    let api = s("url").filter(|u| u.starts_with("https://api.github.com/") && https(u).is_ok());
    let url = api.or_else(|| s("browser_download_url").filter(|u| https(u).is_ok()))?;
    let size = v.get("size").and_then(Value::as_u64).unwrap_or(0);
    let sha256 = s("digest").and_then(|d| d.strip_prefix("sha256:")).and_then(sha256_hex);
    Some(Asset { name: name.to_string(), url: url.to_string(), size, sha256 })
}

/// `text` when it is a SHA-256 in hex, in lower case.
pub(crate) fn sha256_hex(text: &str) -> Option<String> {
    let t = text.trim();
    (t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())).then(|| t.to_ascii_lowercase())
}
