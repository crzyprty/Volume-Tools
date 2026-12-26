use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use rand::seq::SliceRandom;
use scraper::{Html, Selector};
use serde_json::Value;
use url::Url;

use super::{
    WIKIMEDIA_PROVIDER, WallpaperSort, balanced_json_value, get_wikimedia_user_agent,
    is_already_visited, live_history_key, load_source_cursor, page_video_url, save_source_cursor,
    source_cursor_key, video_file_mime, wallpaper_api_error,
};

pub(super) const WALLHAVEN_CATEGORIES: &[(&str, &str)] =
    &[("General", "100"), ("Anime", "010"), ("People", "001")];
pub(super) const PIXABAY_CATEGORIES: &[(&str, &str)] = &[
    ("Backgrounds", "backgrounds"),
    ("Fashion", "fashion"),
    ("Nature", "nature"),
    ("Science", "science"),
    ("Education", "education"),
    ("Feelings", "feelings"),
    ("Health", "health"),
    ("People", "people"),
    ("Religion", "religion"),
    ("Places", "places"),
    ("Animals", "animals"),
    ("Industry", "industry"),
    ("Computer", "computer"),
    ("Food", "food"),
    ("Sports", "sports"),
    ("Transportation", "transportation"),
    ("Travel", "travel"),
    ("Buildings", "buildings"),
    ("Business", "business"),
    ("Music", "music"),
];
pub(super) const WALLHAVEN_CATEGORY_START: usize = 1000;
pub(super) const PIXABAY_CATEGORY_START: usize = 1100;

#[derive(Clone, Debug)]
pub(super) struct PlatformCategory {
    pub id: u32,
    pub name: String,
    path: String,
}

#[derive(Clone, Debug)]
pub(super) struct PlatformMedia {
    pub url: String,
    pub title: String,
}

fn order_unplayed_then_oldest(media: &mut [PlatformMedia], history: &[String]) {
    let ranks = super::wallpaper_ranks(history);
    media.sort_by_cached_key(|item| {
        ranks.get(&live_history_key(&item.url)).copied().unwrap_or(0)
    });
}

#[derive(Clone, Copy)]
pub(super) struct Feed {
    live: bool,
    provider: u32,
    name: &'static str,
    base: &'static str,
    index: &'static str,
    category_links: &'static str,
    media: &'static str,
}

pub(super) fn feed(live: bool, provider: u32) -> Option<Feed> {
    let (name, base, index, category_links, media) = match (live, provider) {
        (_, WIKIMEDIA_PROVIDER) => (
            "Wikimedia",
            "https://commons.wikimedia.org",
            if live {
                "/w/api.php?action=query&list=categorymembers&cmtitle=Category%3AVideos%20of%20nature&cmtype=subcat&cmlimit=100&format=json"
            } else {
                "/w/api.php?action=query&list=categorymembers&cmtitle=Category%3AFeatured%20pictures%20by%20subject&cmtype=subcat&cmlimit=100&format=json"
            },
            "",
            "",
        ),
        (false, 122) => (
            "Backiee",
            "https://backiee.com",
            "/categories",
            "a.category-card[href]",
            "a[href*='/wallpaper/'] img[src*='/static/wallpapers/456x257/']",
        ),
        (true, 115) => (
            "Backiee",
            "https://backiee.com",
            "/live-wallpapers",
            "a[href*='live-wallpapers?category=']",
            "a.wall-link[href*='/live-wallpaper/']",
        ),
        (true, 100) => (
            "DesktopHut",
            "https://www.desktophut.com",
            "/",
            "a[role='menuitem'][href*='/category/']",
            "a.wallpaper-card[href]",
        ),
        (true, 101) => (
            "MotionBGS",
            "https://motionbgs.com",
            "/",
            "#MegaMenuDD a[href^='/tag:']",
            "a[title$=' live wallpaper'][href^='/']",
        ),
        (true, 103) => (
            "WallsFlow",
            "https://wallsflow.com",
            "/",
            "a[href^='/live-wallpapers/']",
            "source[data-src][type='video/mp4']",
        ),
        (true, 104) => (
            "LiveWallpapers4Free",
            "https://livewallpapers4free.com",
            "/wp-json/wp/v2/categories?per_page=100&hide_empty=true&_fields=id,name",
            "",
            "",
        ),
        (true, 105) => (
            "MoeWalls",
            "https://moewalls.com",
            "/",
            "a[href*='/category/']",
            "a.g1-frame[href][title]",
        ),
        (true, 106) => (
            "WallpaperWaifu",
            "https://wallpaperwaifu.com",
            "/",
            "a[href*='/category/']",
            ".wall-grid-item a[href][title]",
        ),
        _ => return None,
    };
    Some(Feed {
        live,
        provider,
        name,
        base,
        index,
        category_links,
        media,
    })
}

#[derive(Default)]
struct CategoryCache {
    entries: Arc<Vec<PlatformCategory>>,
    retry_after: Option<Instant>,
    loading: bool,
}

static CATEGORIES: LazyLock<Mutex<HashMap<(bool, u32), CategoryCache>>> =
    LazyLock::new(Mutex::default);

pub(super) fn owns_category(provider: u32, category: usize) -> bool {
    category >> 20 == (0x800 | provider as usize)
}

fn category_id(provider: u32, path: &str) -> u32 {
    let hash = path.bytes().fold(2_166_136_261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    ((0x800 | provider) << 20) | (hash & 0x000f_ffff)
}

pub(super) fn published_video_urls(page: &Url, document: &Html) -> Vec<Url> {
    let host = page.host_str().unwrap_or_default();
    if matches!(host, "wallpaperwaifu.com" | "www.wallpaperwaifu.com") {
        let script_sel = Selector::parse("script").unwrap();
        let mut videos = Vec::new();
        for script in document.select(&script_sel) {
            let text = script.text().collect::<String>();
            let mut rest = text.as_str();
            while let Some(pos) = rest.find("__wfplayersOptions__.push(") {
                let after = &rest[pos + "__wfplayersOptions__.push(".len()..];
                let Some(open) = after.find('{') else { break };
                let Some(json_slice) = balanced_json_value(after, open) else {
                    break;
                };
                if let Some(url) = serde_json::from_str::<Value>(json_slice)
                    .ok()
                    .and_then(|val| val["src"].as_str().map(str::to_owned))
                    .and_then(|src| page.join(&src).ok())
                    .filter(|url| url.scheme() == "https" && video_file_mime(url.path()).is_some())
                {
                    videos.push(url);
                }
                rest = &after[open + json_slice.len()..];
            }
        }
        return videos;
    }
    let selector = match host {
        "www.desktophut.com" | "desktophut.com" => "a#primaryDownloadBtn[href]",
        "motionbgs.com" => "a[href^='/dl/4k/'], a[href^='/dl/hd/']",
        "livewallpapers4free.com" => "a.dlm-download-link[href]",
        _ => return Vec::new(),
    };
    let selector = Selector::parse(selector).unwrap();
    let mut videos: Vec<_> = document
        .select(&selector)
        .filter_map(|link| {
            let url = page.join(link.value().attr("href")?).ok()?;
            if url.scheme() != "https" {
                return None;
            }
            let quality = match (host, url.host_str()?) {
                (
                    "www.desktophut.com" | "desktophut.com",
                    "media.desktophut.com" | "www.desktophut.com" | "desktophut.com",
                ) if url.path().starts_with("/files/") && video_file_mime(url.path()).is_some() => {
                    1
                }
                ("motionbgs.com", "motionbgs.com") => {
                    let (quality, id) = url
                        .path()
                        .strip_prefix("/dl/")?
                        .trim_end_matches('/')
                        .split_once('/')?;
                    id.parse::<u64>().ok()?;
                    match quality {
                        "4k" => 2160,
                        "hd" => 1080,
                        _ => return None,
                    }
                }
                ("livewallpapers4free.com", "livewallpapers4free.com") => {
                    url.path()
                        .strip_prefix("/download/")?
                        .trim_end_matches('/')
                        .parse::<u64>()
                        .ok()?;
                    let text = link.text().collect::<String>().to_ascii_lowercase();
                    let (name, _) = text.split_once(".mp4")?;
                    name.split(|ch: char| !ch.is_ascii_alphanumeric())
                        .filter_map(|word| match word {
                            "8k" | "4320p" => Some(4320),
                            "5k" | "5k2k" | "2880p" => Some(2880),
                            "4k" | "2160p" => Some(2160),
                            "2k" | "qhd" | "1440p" => Some(1440),
                            "hd" | "fhd" | "1080p" => Some(1080),
                            "720p" => Some(720),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(1)
                }
                _ => return None,
            };
            Some((quality, url))
        })
        .collect();
    videos.sort_by_key(|(quality, _)| std::cmp::Reverse(*quality));
    videos.into_iter().map(|(_, url)| url).collect()
}

pub(super) fn wikimedia_query(live: bool, category: usize) -> Result<String, String> {
    let feed = feed(live, WIKIMEDIA_PROVIDER).unwrap();
    let entries = feed.cached_categories();
    let entries = if entries.is_empty() {
        feed.load_categories()?
    } else {
        entries
    };
    let entry = entries
        .iter()
        .find(|entry| entry.id as usize == category)
        .ok_or_else(|| "This category is no longer available from Wikimedia".to_owned())?;
    let file_type = if live { "video" } else { "bitmap" };
    let category_name = entry.path.replace('"', "");
    Ok(format!("filetype:{file_type} deepcat:\"{category_name}\""))
}

impl Feed {
    pub(super) fn cached_categories(self) -> Arc<Vec<PlatformCategory>> {
        CATEGORIES
            .lock()
            .unwrap()
            .entry((self.live, self.provider))
            .or_default()
            .entries
            .clone()
    }

    pub(super) fn refresh_categories(self, on_complete: impl FnOnce() + Send + 'static) {
        let mut categories = CATEGORIES.lock().unwrap();
        let key = (self.live, self.provider);
        let state = categories.entry(key).or_default();
        if state.loading
            || state
                .retry_after
                .is_some_and(|after| Instant::now() < after)
        {
            return;
        }
        state.loading = true;
        drop(categories);
        if std::thread::Builder::new()
            .name("wallpaper_categories".to_owned())
            .spawn(move || {
                let _ = self.load_categories();
                on_complete();
            })
            .is_err()
        {
            let mut categories = CATEGORIES.lock().unwrap();
            let state = categories.entry(key).or_default();
            state.loading = false;
            state.retry_after = Some(Instant::now() + Duration::from_secs(30));
        }
    }

    fn load_categories(self) -> Result<Arc<Vec<PlatformCategory>>, String> {
        let entries = self
            .request(self.index)
            .and_then(|body| self.parse_categories(&body));
        let mut categories = CATEGORIES.lock().unwrap();
        let state = categories.entry((self.live, self.provider)).or_default();
        state.loading = false;
        match entries {
            Ok(entries) => {
                state.entries = Arc::new(entries);
                state.retry_after = Some(Instant::now() + Duration::from_secs(60 * 60));
                Ok(state.entries.clone())
            }
            Err(error) => {
                state.retry_after = Some(Instant::now() + Duration::from_secs(30));
                if state.entries.is_empty() {
                    Err(error)
                } else {
                    Ok(state.entries.clone())
                }
            }
        }
    }

    fn request(self, path: &str) -> Result<String, String> {
        let request = ureq::get(&format!("{}{path}", self.base))
            .set("User-Agent", get_wikimedia_user_agent())
            .timeout(Duration::from_secs(10));
        let response = request
            .call()
            .map_err(|error| wallpaper_api_error(self.name, error))?;
        let mut body = String::new();
        response
            .into_reader()
            .take(4 * 1024 * 1024)
            .read_to_string(&mut body)
            .map_err(|error| format!("Could not read {}: {error}", self.name))?;
        Ok(body)
    }

    fn parse_categories(self, body: &str) -> Result<Vec<PlatformCategory>, String> {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut push = |path: String, name: String| {
            let id = category_id(self.provider, &path);
            if !name.is_empty() && seen.insert(id) {
                entries.push(PlatformCategory { id, name, path });
            }
        };
        if self.provider == WIKIMEDIA_PROVIDER {
            let result: Value = serde_json::from_str(body)
                .map_err(|error| format!("Invalid Wikimedia category results: {error}"))?;
            if let Some(items) = result
                .pointer("/query/categorymembers")
                .and_then(Value::as_array)
            {
                for item in items {
                    let Some(name) = item["title"]
                        .as_str()
                        .and_then(|title| title.strip_prefix("Category:"))
                    else {
                        continue;
                    };
                    push(name.to_owned(), name.to_owned());
                }
            }
        } else if self.provider == 104 {
            let items: Vec<Value> = serde_json::from_str(body)
                .map_err(|error| format!("Invalid {} category results: {error}", self.name))?;
            for item in items {
                if let (Some(id), Some(name)) = (item["id"].as_u64(), item["name"].as_str()) {
                    let label = Html::parse_fragment(name)
                        .root_element()
                        .text()
                        .collect::<String>();
                    push(id.to_string(), label);
                }
            }
        } else if self.provider == 115 {
            let document = Html::parse_document(body);
            let base_url = Url::parse(self.base).unwrap();
            for link in document.select(&Selector::parse(self.category_links).unwrap()) {
                let Some(href) = link.value().attr("href") else {
                    continue;
                };
                let Ok(url) = base_url.join(href) else {
                    continue;
                };
                let Some(slug) = url
                    .query_pairs()
                    .find(|(key, _)| key == "category")
                    .map(|(_, value)| value.into_owned())
                else {
                    continue;
                };
                if slug.is_empty()
                    || !slug.bytes().any(|byte| byte.is_ascii_alphabetic())
                    || !slug
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                {
                    continue;
                }
                let mut chars = slug.chars();
                let Some(first) = chars.next() else {
                    continue;
                };
                let label = format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
                push(format!("/live-wallpapers?category={slug}"), label);
            }
        } else {
            let document = Html::parse_document(body);
            for link in document.select(&Selector::parse(self.category_links).unwrap()) {
                let href = link.value().attr("href").unwrap_or_default();
                let path = href.strip_prefix(self.base).unwrap_or(href);
                let Some(slug) = path.trim_end_matches('/').rsplit(['/', ':']).next() else {
                    continue;
                };
                if !path.starts_with('/')
                    || path.contains('?')
                    || path.contains("/page/")
                    || slug.is_empty()
                    || !slug.bytes().any(|byte| byte.is_ascii_alphabetic())
                    || !slug
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                    || matches!(
                        slug,
                        "live-wallpapers" | "pc-software" | "phone-live-wallpapers"
                    )
                {
                    continue;
                }
                let label = link
                    .text()
                    .flat_map(str::split_whitespace)
                    .collect::<Vec<_>>()
                    .join(" ");
                push(path.to_owned(), label);
            }
        }
        if entries.is_empty() {
            return Err(format!("No categories returned by {}", self.name));
        }
        entries.sort_by_cached_key(|entry| entry.name.to_ascii_lowercase());
        Ok(entries)
    }

    #[cfg(test)]
    pub(super) fn candidates(
        self,
        category: usize,
        sort: WallpaperSort,
        excluded: &HashSet<String>,
    ) -> Result<Vec<PlatformMedia>, String> {
        self.candidates_with_history(category, sort, &[], excluded)
    }

    fn page_path(self, base_path: &str, sort: WallpaperSort, page: u32) -> String {
        let mut path = match (self.provider, sort) {
            (100, WallpaperSort::Popular) if base_path == "/" => {
                "/popular-live-wallpapers".to_owned()
            }
            (103, WallpaperSort::Popular) if base_path == "/" => {
                "/popular-live-wallpapers.html".to_owned()
            }
            (115 | 122, WallpaperSort::Popular | WallpaperSort::MostDownloaded) => {
                let sep = if base_path.contains('?') { '&' } else { '?' };
                format!("{base_path}{sep}sort=downloads")
            }
            (115 | 122, WallpaperSort::TopRated) => {
                let sep = if base_path.contains('?') { '&' } else { '?' };
                format!("{base_path}{sep}sort=rating")
            }
            (115 | 122, WallpaperSort::Newest) => {
                let sep = if base_path.contains('?') { '&' } else { '?' };
                format!("{base_path}{sep}sort=date")
            }
            _ => base_path.to_owned(),
        };
        if page > 1 {
            if self.provider == 101 {
                if path != "/" {
                    path = format!("{}/{page}", path.trim_end_matches('/'));
                }
            } else if matches!(self.provider, 105 | 106) {
                path = format!("{}/page/{page}/", path.trim_end_matches('/'));
            } else {
                let sep = if path.contains('?') { '&' } else { '?' };
                path = format!("{path}{sep}page={page}");
            }
        }
        if self.provider == 106 {
            let orderby = match sort {
                WallpaperSort::Oldest => Some("date-oldest"),
                WallpaperSort::MostViewed => Some("most_viewed"),
                WallpaperSort::MostFavorited => Some("most_favorited"),
                _ => None,
            };
            if let Some(orderby) = orderby {
                let sep = if path.contains('?') { '&' } else { '?' };
                path = format!("{path}{sep}orderby={orderby}");
            }
        }
        path
    }

    pub(super) fn candidates_with_history(
        self,
        category: usize,
        sort: WallpaperSort,
        history: &[String],
        excluded: &HashSet<String>,
    ) -> Result<Vec<PlatformMedia>, String> {
        let entries = self.cached_categories();
        let entries = if entries.is_empty() && (category != 0 || self.provider == 122) {
            self.load_categories()?
        } else {
            entries
        };
        let mut rng = rand::thread_rng();
        let selected = if category == 0 {
            if !entries.is_empty()
                && (self.provider == 122
                    || (sort == WallpaperSort::Random
                        && matches!(self.provider, 100 | 101 | 103 | 104 | 105 | 106 | 115)))
            {
                entries.choose(&mut rng)
            } else {
                None
            }
        } else {
            Some(
                entries
                    .iter()
                    .find(|entry| entry.id as usize == category)
                    .ok_or_else(|| {
                        format!("This category is no longer available from {}", self.name)
                    })?,
            )
        };
        let effective_cat = selected.map_or(category, |entry| entry.id as usize);
        let label = selected.map_or("Random / All", |entry| entry.name.as_str());
        let root_path = if self.provider == 115 {
            self.index
        } else {
            "/"
        };
        let base_path = selected.map_or(root_path, |entry| entry.path.as_str());
        let cursor_key = source_cursor_key(self.live, self.provider, effective_cat, sort);
        let start_page = load_source_cursor(&cursor_key).max(1);

        let mut fallback = Vec::new();
        let mut last_err = None;
        let mut page = start_page;
        let mut wrapped = false;
        for _ in 0..5 {
            let page_media_res = if self.provider == 104 {
                self.wordpress_media(
                    selected.map(|entry| entry.path.as_str()),
                    sort,
                    page,
                    excluded,
                )
            } else {
                let path = self.page_path(base_path, sort, page);
                self.request(&path)
                    .map(|body| self.page_media_filtered(&body, label, sort, history, excluded))
            };

            let mut media = match page_media_res {
                Ok(list) => list,
                Err(error) => {
                    last_err = Some(error);
                    if page > 1 {
                        save_source_cursor(&cursor_key, 1);
                        if !wrapped {
                            wrapped = true;
                            page = 1;
                            continue;
                        }
                    }
                    break;
                }
            };
            media.retain(|item| !excluded.contains(&live_history_key(&item.url)));
            if media.is_empty() {
                if page > 1 {
                    save_source_cursor(&cursor_key, 1);
                    if !wrapped {
                        wrapped = true;
                        page = 1;
                        continue;
                    }
                }
                break;
            }
            fallback.extend(media.iter().cloned());
            let mut unvisited: Vec<_> = media
                .into_iter()
                .filter(|item| !is_already_visited(history, &item.title, &item.url))
                .collect();
            if !unvisited.is_empty() {
                let next_page =
                    if unvisited.len() <= 3 && !(self.provider == 101 && base_path == "/") {
                        page + 1
                    } else {
                        page
                    };
                save_source_cursor(&cursor_key, next_page);
                if sort == WallpaperSort::Random {
                    unvisited.shuffle(&mut rng);
                }
                return Ok(unvisited);
            }
            if self.provider == 101 && base_path == "/" {
                save_source_cursor(&cursor_key, 1);
                break;
            }
            page += 1;
            save_source_cursor(&cursor_key, page);
        }

        order_unplayed_then_oldest(&mut fallback, history);
        if fallback.is_empty()
            && category == 0
            && selected.is_some()
            && let Ok(body) = self.request("/")
        {
            let mut root_media =
                self.page_media_filtered(&body, "Random / All", sort, history, excluded);
            root_media.retain(|item| !excluded.contains(&live_history_key(&item.url)));
            if !root_media.is_empty() {
                if sort == WallpaperSort::Random {
                    root_media.shuffle(&mut rng);
                }
                order_unplayed_then_oldest(&mut root_media, history);
                return Ok(root_media);
            }
        }
        if fallback.is_empty() {
            return Err(last_err.unwrap_or_else(|| {
                format!("No matching wallpapers from {} in {label}", self.name)
            }));
        }
        Ok(fallback)
    }

    fn wordpress_media(
        self,
        category: Option<&str>,
        sort: WallpaperSort,
        page_num: u32,
        excluded: &HashSet<String>,
    ) -> Result<Vec<PlatformMedia>, String> {
        let mut path =
            format!("/wp-json/wp/v2/posts?per_page=20&page={page_num}&_fields=title,content");
        if sort == WallpaperSort::Oldest {
            path.push_str("&order=asc");
        }
        if let Some(category) = category {
            path.push_str("&categories=");
            path.push_str(category);
        }
        let items: Vec<Value> = serde_json::from_str(&self.request(&path)?)
            .map_err(|error| format!("Invalid {} wallpaper results: {error}", self.name))?;
        let page =
            Url::parse(self.base).map_err(|error| format!("Invalid {} URL: {error}", self.name))?;
        Ok(items
            .iter()
            .filter_map(|item| {
                let title = Html::parse_fragment(item["title"]["rendered"].as_str()?)
                    .root_element()
                    .text()
                    .collect::<String>();
                let (url, _) =
                    page_video_url(&page, item["content"]["rendered"].as_str()?, excluded)?;
                Some(PlatformMedia {
                    url,
                    title: format!("{} · {title}", self.name),
                })
            })
            .collect())
    }

    fn page_media_filtered(
        self,
        body: &str,
        label: &str,
        sort: WallpaperSort,
        history: &[String],
        excluded: &HashSet<String>,
    ) -> Vec<PlatformMedia> {
        let document = Html::parse_document(body);
        let elements = Selector::parse(self.media).unwrap();
        let mut seen = HashSet::new();
        let mut matches: Vec<_> = document
            .select(&elements)
            .filter_map(|element| {
                let value = element.value();
                let (url, title) = match self.provider {
                    122 => {
                        let url = value
                            .attr("src")?
                            .strip_prefix("https://backiee.com/static/wallpapers/456x257/")?;
                        (
                            format!("https://backiee.com/static/wallpapers/1000x563/{url}"),
                            value.attr("alt").unwrap_or(label),
                        )
                    }
                    115 => {
                        let href = value.attr("href")?;
                        let id = href.trim_end_matches('/').rsplit('/').next()?;
                        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
                            return None;
                        }
                        let title = value
                            .attr("aria-label")
                            .map(str::trim)
                            .map(|s| s.strip_prefix("View ").unwrap_or(s))
                            .map(|s| s.strip_suffix(" live wallpaper").unwrap_or(s))
                            .filter(|s| !s.is_empty())
                            .unwrap_or(label);
                        (
                            format!("https://backiee.com/static/wallpapers/live_wallpapers/original/{id}.mp4"),
                            title,
                        )
                    }
                    100 | 101 => {
                        let path = value.attr("href")?;
                        if path.strip_prefix('/')?.contains('/') {
                            return None;
                        }
                        (path.to_owned(), value.attr("title").unwrap_or(path.trim_matches('/')))
                    }
                    105 | 106 => {
                        let raw = value.attr("href")?;
                        let path = raw.strip_prefix(self.base).unwrap_or(raw);
                        let trimmed = path.trim_matches('/');
                        let mut parts = trimmed.split('/');
                        let (Some(cat), Some(slug), None) = (parts.next(), parts.next(), parts.next()) else {
                            return None;
                        };
                        if !path.starts_with('/')
                            || path.contains('?')
                            || matches!(
                                cat,
                                "category" | "tag" | "resolution" | "page" | "wp-content" | "wp-admin" | "cdn-cgi"
                            )
                            || slug.is_empty()
                        {
                            return None;
                        }
                        (path.to_owned(), value.attr("title").unwrap_or(path.trim_matches('/')))
                    }
                    _ => {
                        let url = value.attr("data-src")?;
                        if !(url.starts_with("https://play.wallsflow.com/files/")
                            || url.starts_with("https://cloud.wallsflow.com/"))
                            || !url.ends_with(".mp4")
                        {
                            return None;
                        }
                        (url.to_owned(), label)
                    }
                };
                seen.insert(url.clone()).then(|| PlatformMedia {
                    url,
                    title: format!("{} · {title}", self.name),
                })
            })
            .collect();
        if matches!(self.provider, 100 | 101 | 105 | 106) {
            if sort == WallpaperSort::Random {
                matches.shuffle(&mut rand::thread_rng());
            }
            let mut unvisited: Vec<_> = matches
                .iter()
                .filter(|item| {
                    !excluded.contains(&live_history_key(&item.url))
                        && !is_already_visited(history, &item.title, &item.url)
                })
                .cloned()
                .collect();
            if unvisited.is_empty() {
                let ranks = super::wallpaper_ranks(history);
                matches.sort_by_cached_key(|item| {
                    ranks.get(&live_history_key(&item.title)).copied().unwrap_or(0)
                });
                unvisited = matches;
            }
            return unvisited
                .into_iter()
                .take(5)
                .filter_map(|item| {
                    let page = Url::parse(&format!("{}{}", self.base, item.url)).ok()?;
                    let (url, _) = page_video_url(&page, &self.request(&item.url).ok()?, excluded)?;
                    Some(PlatformMedia {
                        url,
                        title: item.title,
                    })
                })
                .collect();
        }
        matches
    }

    #[cfg(test)]
    fn page_media(self, body: &str, label: &str, excluded: &HashSet<String>) -> Vec<PlatformMedia> {
        self.page_media_filtered(body, label, WallpaperSort::Random, &[], excluded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_feed_uses_unplayed_then_oldest_instead_of_repeating_recent_media() {
        let mut media = vec![
            PlatformMedia {
                url: "https://example.com/recent.mp4".into(),
                title: "Recent".into(),
            },
            PlatformMedia {
                url: "https://example.com/fresh.mp4".into(),
                title: "Fresh".into(),
            },
            PlatformMedia {
                url: "https://example.com/old.mp4".into(),
                title: "Old".into(),
            },
        ];
        let history = vec![
            "https://example.com/old.mp4".into(),
            "https://example.com/recent.mp4".into(),
        ];

        order_unplayed_then_oldest(&mut media, &history);

        assert_eq!(media[0].title, "Fresh");
        assert_eq!(media[1].title, "Old");
        assert_eq!(media[2].title, "Recent");
    }

    #[test]
    fn wallpaper_pages_prefer_the_best_published_video_and_skip_failed_versions() {
        let desktop = Url::parse("https://www.desktophut.com/sample").unwrap();
        let motion = Url::parse("https://motionbgs.com/sample").unwrap();
        let live_wallpapers = Url::parse("https://livewallpapers4free.com/sample/").unwrap();
        for (page, html, best, fallback) in [
            (
                desktop,
                r#"<meta property="og:video" content="/other.mp4">
                <video id="nativePlayer"><source src="https://www.desktophut.com/previews/sample.mp4"></video>
                <a id="primaryDownloadBtn" href="https://www.desktophut.com/files/sample.mp4">Download Original</a>"#,
                "https://www.desktophut.com/files/sample.mp4",
                "https://www.desktophut.com/previews/sample.mp4",
            ),
            (
                motion,
                r#"<meta property="og:video" content="/media/sample.960x540.mp4">
                <a href="/dl/hd/42">HD</a><a href="/dl/4k/42">4K</a>"#,
                "https://motionbgs.com/dl/4k/42",
                "https://motionbgs.com/dl/hd/42",
            ),
            (
                live_wallpapers,
                r#"<video><source src="/preview.mp4"></video>
                <a class="dlm-download-link" href="/download/72/">sample-2k.mp4</a>
                <a class="dlm-download-link" href="/download/82/">sample-8k.mp4</a>
                <a class="dlm-download-link" href="/download/42/">sample-4k.mp4</a>"#,
                "https://livewallpapers4free.com/download/82/",
                "https://livewallpapers4free.com/download/42/",
            ),
        ] {
            assert_eq!(
                page_video_url(&page, html, &HashSet::new()),
                Some((best.to_owned(), "video/mp4"))
            );
            let excluded = HashSet::from([live_history_key(best)]);
            assert_eq!(
                page_video_url(&page, html, &excluded),
                Some((fallback.to_owned(), "video/mp4"))
            );
        }
        let motion_feed = feed(true, 101).unwrap();
        assert_eq!(
            motion_feed.page_path("/tag:cyberpunk", WallpaperSort::Random, 2),
            "/tag:cyberpunk/2"
        );
        assert_eq!(motion_feed.page_path("/", WallpaperSort::Random, 2), "/");
        let desktop_feed = feed(true, 100).unwrap();
        assert_eq!(
            desktop_feed.page_path("/category/anime", WallpaperSort::Random, 3),
            "/category/anime?page=3"
        );
        assert_eq!(
            desktop_feed.page_path("/", WallpaperSort::Popular, 2),
            "/popular-live-wallpapers?page=2"
        );
        let wallsflow_feed = feed(true, 103).unwrap();
        assert_eq!(
            wallsflow_feed.page_path("/", WallpaperSort::Popular, 2),
            "/popular-live-wallpapers.html?page=2"
        );
        let backiee_live = feed(true, 115).unwrap();
        assert_eq!(
            backiee_live.page_path("/live-wallpapers?category=anime", WallpaperSort::Popular, 2),
            "/live-wallpapers?category=anime&sort=downloads&page=2"
        );
        let backiee_cats = backiee_live.parse_categories(
            r#"<a href="https://backiee.com/live-wallpapers?category=anime&resolution=4k">4K Anime</a>
               <a href="https://backiee.com/live-wallpapers?category=nature">Nature</a>"#,
        ).unwrap();
        assert_eq!(
            backiee_cats
                .iter()
                .map(|c| (c.name.as_str(), c.path.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("Anime", "/live-wallpapers?category=anime"),
                ("Nature", "/live-wallpapers?category=nature"),
            ]
        );
        let backiee_live_media = backiee_live.page_media_filtered(
            r#"<a class="wall-link" href="https://backiee.com/live-wallpaper/demo/10011" aria-label="View Crimson Eclipse live wallpaper"></a>"#,
            "Anime",
            WallpaperSort::Popular,
            &[],
            &HashSet::new(),
        );
        assert_eq!(
            backiee_live_media[0].url,
            "https://backiee.com/static/wallpapers/live_wallpapers/original/10011.mp4"
        );
        assert_eq!(backiee_live_media[0].title, "Backiee · Crimson Eclipse");
        let waifu_feed = feed(true, 106).unwrap();
        assert_eq!(
            waifu_feed.page_path("/category/anime/", WallpaperSort::MostViewed, 2),
            "/category/anime/page/2/?orderby=most_viewed"
        );
        assert_eq!(
            waifu_feed.page_path("/", WallpaperSort::MostFavorited, 1),
            "/?orderby=most_favorited"
        );
        let moewalls_feed = feed(true, 105).unwrap();
        assert_eq!(
            moewalls_feed.page_path("/category/anime/", WallpaperSort::Random, 2),
            "/category/anime/page/2/"
        );
        assert_eq!(
            moewalls_feed.page_path("/", WallpaperSort::Random, 2),
            "/page/2/"
        );
        let moewalls_doc = Html::parse_document(
            r#"<video id="p1"><source src="/wp-content/uploads/preview/2026/sample-preview.webm" type="video/mp4" /></video>"#,
        );
        assert_eq!(
            page_video_url(
                &Url::parse("https://moewalls.com/anime/sample/").unwrap(),
                &moewalls_doc.html(),
                &HashSet::new()
            ),
            Some((
                "https://moewalls.com/wp-content/uploads/preview/2026/sample-preview.webm"
                    .to_owned(),
                "video/webm"
            ))
        );
        assert_eq!(
            page_video_url(
                &Url::parse("https://wallpaperwaifu.com/anime/sample/").unwrap(),
                r#"<script>__wfplayersOptions__.push({"id":"1","src":"\/wp-content\/uploads\/preview\/2026\/waifu-preview.webm"});</script>"#,
                &HashSet::new()
            ),
            Some((
                "https://wallpaperwaifu.com/wp-content/uploads/preview/2026/waifu-preview.webm"
                    .to_owned(),
                "video/webm"
            ))
        );
    }

    #[test]
    #[ignore = "uses public video download links"]
    fn published_high_resolution_versions_can_be_streamed() {
        for (url, expected) in [
            (
                "https://www.desktophut.com/nihilist-penguin-live-wallpaper",
                "https://media.desktophut.com/files/1769685217.mp4",
            ),
            (
                "https://motionbgs.com/full-moon-samurai",
                "https://motionbgs.com/dl/4k/4121",
            ),
            (
                "https://livewallpapers4free.com/yuta-okkotsu-and-rika-jujutsu-kaisen/",
                "https://livewallpapers4free.com/download/54093/",
            ),
        ] {
            let media = super::super::resolve_wallpaper_url(url).unwrap();
            assert_eq!(
                media.source().trim_end_matches('/'),
                expected.trim_end_matches('/')
            );
            let response = ureq::get(media.source())
                .set("User-Agent", get_wikimedia_user_agent())
                .set("Range", "bytes=0-31")
                .timeout(Duration::from_secs(10))
                .call()
                .unwrap();
            assert_eq!(response.status(), 206);
            let mut header = [0; 12];
            response.into_reader().read_exact(&mut header).unwrap();
            assert_eq!(&header[4..8], b"ftyp");
        }
    }

    #[test]
    fn category_ids_preserve_platform_and_ignore_list_order() {
        let source = feed(true, 103).unwrap();
        let nature = r#"<a href="/live-wallpapers/nature/">Nature &amp; Forest</a>"#;
        let anime = r#"<a href="/live-wallpapers/anime/">Anime</a>"#;
        let first = source
            .parse_categories(&format!("{nature}{anime}{nature}"))
            .unwrap();
        let reordered = source
            .parse_categories(&format!("{anime}{nature}"))
            .unwrap();
        assert_eq!(first.len(), 2);
        assert_eq!(first[1].name, "Nature & Forest");
        assert_eq!(first[1].id, reordered[1].id);
        assert!(owns_category(103, first[1].id as usize));
        assert!(!owns_category(100, first[1].id as usize));
    }

    #[test]
    fn media_results_stay_on_the_selected_platform() {
        let source = feed(true, 103).unwrap();
        let body = r#"<video><source type="video/mp4" data-src="https://play.wallsflow.com/files/nature.mp4">
            <source type="video/mp4" data-src="https://elsewhere.example/other.mp4"></video>"#;
        let media = source.page_media(body, "Nature", &HashSet::new());
        assert_eq!(media.len(), 1);
        assert!(media[0].url.ends_with("/nature.mp4"));

        let backiee = feed(false, 122).unwrap();
        let backiee_html = r#"
            <a href="/wallpaper/seen"><img src="https://backiee.com/static/wallpapers/456x257/seen.jpg" alt="Seen Landscape"></a>
            <a href="/wallpaper/fresh"><img src="https://backiee.com/static/wallpapers/456x257/fresh.jpg" alt="Brand New Landscape"></a>
        "#;
        let history = vec!["Backiee · Seen Landscape".to_owned()];
        let all = backiee.page_media_filtered(
            backiee_html,
            "Nature",
            WallpaperSort::Random,
            &history,
            &HashSet::new(),
        );
        let fresh: Vec<_> = all
            .into_iter()
            .filter(|item| !is_already_visited(&history, &item.title, &item.url))
            .collect();
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].title, "Backiee · Brand New Landscape");
    }

    #[test]
    #[ignore = "uses public wallpaper platforms"]
    fn public_platform_categories_return_playable_media() {
        for (live, provider, label) in [
            (false, 122, "Nature"),
            (true, 100, "Nature"),
            (true, 101, "Nature"),
            (true, 103, "Nature"),
            (true, 104, "Nature Live Wallpapers"),
            (true, 105, "Anime"),
            (true, 106, "Anime"),
            (true, 115, "Anime"),
        ] {
            let feed = feed(live, provider).unwrap();
            let categories = feed.load_categories().unwrap();
            let category = categories
                .iter()
                .find(|entry| entry.name == label)
                .unwrap_or_else(|| panic!("{} categories: {categories:?}", feed.name));
            let media = feed
                .candidates(category.id as usize, WallpaperSort::Random, &HashSet::new())
                .unwrap();
            assert!(
                media.iter().any(|item| {
                    ureq::get(&item.url)
                        .set("Range", "bytes=0-1023")
                        .timeout(Duration::from_secs(8))
                        .call()
                        .is_ok_and(|response| {
                            response.header("Content-Type").is_some_and(|mime| {
                                mime.starts_with(if live { "video/" } else { "image/" })
                            })
                        })
                }),
                "{} did not return usable media",
                feed.name
            );
        }
        for (live, name) in [
            (false, "Featured pictures of landscapes"),
            (true, "Videos of sunsets"),
        ] {
            let feed = feed(live, WIKIMEDIA_PROVIDER).unwrap();
            let categories = feed.load_categories().unwrap();
            let category = categories.iter().find(|entry| entry.name == name).unwrap();
            if live {
                let media = super::super::fetch_wikimedia_live_media(
                    category.id as usize,
                    WallpaperSort::Random,
                    &[],
                    &HashSet::new(),
                )
                .unwrap();
                assert!(media.source().starts_with("https://upload.wikimedia.org/"));
            } else {
                let query = wikimedia_query(false, category.id as usize).unwrap();
                let (bytes, _) = super::super::fetch_from_wikimedia_search(
                    &query,
                    0,
                    WallpaperSort::Newest,
                    &[],
                )
                .unwrap();
                assert!(super::super::static_image_extension(&bytes).is_some());
            }
        }
    }
}
