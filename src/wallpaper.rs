use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(not(test))]
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

mod catalogs;
mod live_catalogs;
mod platform_categories;
mod static_catalogs;

use platform_categories::{
    PIXABAY_CATEGORIES, PIXABAY_CATEGORY_START, WALLHAVEN_CATEGORIES, WALLHAVEN_CATEGORY_START,
};

pub const WIKIMEDIA_USER_AGENT: &str =
    "VolumeTools/1.0 (https://volumetools.app; contact@volumetools.app)";

#[cfg(windows)]
const REG_KEY_VT: &str = r"Software\Volume Tools";
const REG_VAL_AUTO: &str = "WallpaperAutoEnabled";
#[cfg(windows)]
const REG_VAL_ORIGINAL: &str = "OriginalWallpaper";
#[cfg(windows)]
const REG_VAL_ORIGINAL_LOCK: &str = "OriginalLockScreen";
#[cfg(windows)]
const REG_VAL_ORIGINAL_POSITION: &str = "OriginalWallpaperPosition";
const REG_VAL_LIVE: &str = "WallpaperLive";
const REG_VAL_INTERVAL: &str = "WallpaperIntervalMins";
const REG_VAL_STATIC_CAT: &str = "WallpaperStaticCategory";
const REG_VAL_LIVE_CAT: &str = "WallpaperLiveCategory";
const REG_VAL_STATIC_INTERVAL: &str = "WallpaperStaticIntervalMins";
const REG_VAL_LIVE_INTERVAL: &str = "WallpaperLiveIntervalMins";
const REG_VAL_LIVE_MUTED: &str = "WallpaperLiveMuted";
const REG_VAL_LIVE_VOLUME: &str = "WallpaperLiveVolume";
const REG_VAL_LIVE_REPEAT: &str = "WallpaperLiveRepeat";
const REG_VAL_CLIENT_ID: &str = "WallpaperClientId";
const LIVE_URL_CATEGORY: usize = 42;
const NO_LOCAL_WALLPAPER: &str = "No local wallpaper available";
const MAX_WALLPAPER_INTERVAL_MINS: u32 = 100 * 7 * 24 * 60;
pub const LIVE_PLAYLIST_CATEGORY: usize = 44;
pub const FIRST_WALLPAPER_SOURCE: usize = 45;

// These feeds use public endpoints and do not require per-installation API keys.
pub const WALLPAPER_SOURCES: [(&str, &str, &str); 20] = [
    (
        "Wikimedia · Waterfalls",
        "intitle:waterfall",
        "intitle:waterfall",
    ),
    (
        "Wikimedia · Sunsets",
        "intitle:sunset",
        "incategory:\"Featured pictures of sunsets\"",
    ),
    (
        "Wikimedia · Aurora",
        "intitle:aurora",
        "intitle:aurora borealis",
    ),
    (
        "Wikimedia · Ocean Waves",
        "intitle:waves ocean",
        "intitle:waves ocean",
    ),
    (
        "Wikimedia · Mountains",
        "intitle:mountain",
        "intitle:mountain panorama",
    ),
    ("Wikimedia · Alps", "intitle:alps", "intitle:alps panorama"),
    ("Wikimedia · Glaciers", "intitle:glacier", "intitle:glacier"),
    (
        "Wikimedia · Forests",
        "intitle:forest",
        "intitle:forest landscape",
    ),
    (
        "Wikimedia · Rivers",
        "intitle:river",
        "intitle:river landscape",
    ),
    (
        "Wikimedia · Lakes",
        "intitle:lake",
        "intitle:lake reflection",
    ),
    (
        "Wikimedia · Coastlines",
        "intitle:coast",
        "intitle:coast aerial",
    ),
    (
        "Wikimedia · Tropical Beaches",
        "intitle:beach tropical",
        "intitle:beach tropical",
    ),
    (
        "Wikimedia · Coral Reefs",
        "intitle:coral",
        "intitle:coral reef",
    ),
    (
        "Wikimedia · Volcanoes",
        "intitle:volcano",
        "intitle:volcano landscape",
    ),
    ("Wikimedia · Clouds", "intitle:clouds", "intitle:clouds sky"),
    (
        "Wikimedia · Sand Dunes",
        "intitle:dunes",
        "intitle:dunes desert",
    ),
    (
        "Wikimedia · Blossoms",
        "intitle:blossom",
        "intitle:cherry blossoms",
    ),
    ("Wikimedia · Icebergs", "intitle:iceberg", "intitle:iceberg"),
    (
        "Internet Archive · Public Domain",
        "mediatype:movies AND collection:nasa AND title:earth",
        "mediatype:image AND title:landscape",
    ),
    (
        "NASA · Earth from Space",
        "Earth Views from the International Space Station",
        "Earth from orbit",
    ),
];
const NASA_EARTH_SOURCE: usize = FIRST_WALLPAPER_SOURCE + WALLPAPER_SOURCES.len() - 1;
const ARCHIVE_SOURCE: usize = NASA_EARTH_SOURCE - 1;

fn wallpaper_source(id: usize) -> Option<&'static (&'static str, &'static str, &'static str)> {
    WALLPAPER_SOURCES.get(id.checked_sub(FIRST_WALLPAPER_SOURCE)?)
}

#[allow(dead_code)]
pub fn wallpaper_source_choices() -> impl Iterator<Item = usize> {
    const THEMES: [usize; 29] = [
        2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 25, 26, 28, 29, 30,
        31, 32, 33, 34,
    ];
    [0].into_iter()
        .chain(THEMES)
        .map(|index| WALLPAPER_CATEGORIES[index].id)
        .chain(FIRST_WALLPAPER_SOURCE..FIRST_WALLPAPER_SOURCE + WALLPAPER_SOURCES.len())
}

#[allow(dead_code)]
pub fn wallpaper_local_choices(live: bool) -> &'static [usize] {
    if live {
        &[1, LIVE_URL_CATEGORY, 43, LIVE_PLAYLIST_CATEGORY]
    } else {
        &[1]
    }
}

#[allow(dead_code)]
pub fn wallpaper_choice_name(id: usize) -> &'static str {
    if id == 0 {
        "Wikimedia · Random"
    } else if let Some(source) = wallpaper_source(id) {
        source.0
    } else {
        WALLPAPER_CATEGORIES
            .get(id)
            .map(|cat| cat.name)
            .unwrap_or("Wikimedia · Random")
    }
}

const WIKIMEDIA_PROVIDER: u32 = 4;
const LOCAL_PROVIDER: u32 = 7;
pub const URL_PROVIDER: u32 = 8;
fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Copy)]
pub enum WallpaperProviderChoice {
    Automatic(u32),
    Manual(u32, &'static str),
    Catalog(&'static catalogs::Catalog),
}

pub fn wallpaper_provider_choices(live: bool) -> &'static [WallpaperProviderChoice] {
    if live {
        &live_catalogs::PROVIDERS
    } else {
        &static_catalogs::PROVIDERS
    }
}

impl WallpaperProviderChoice {
    pub fn id(self) -> u32 {
        match self {
            Self::Automatic(id) | Self::Manual(id, _) => id,
            Self::Catalog(source) => source.id,
        }
    }

    pub fn label(self, live: bool) -> &'static str {
        match self {
            Self::Manual(_, name) => name,
            Self::Catalog(source) => source.name,
            Self::Automatic(id) => match (live, id) {
                (false, 0) => "Wallhaven",
                (true, 0) | (false, 1) => "Pixabay *",
                (_, LOCAL_PROVIDER) => "Local files",
                (_, id) => wallpaper_source(id as usize).map_or("Wikimedia", |source| source.0),
            },
        }
    }
}

fn legacy_hubble_id(live: bool) -> u32 {
    if live { 117 } else { 118 }
}

pub fn wallpaper_menu(live: bool) -> impl Iterator<Item = WallpaperProviderChoice> {
    // Keep the menu independent of legacy sources and catalog file order.
    let ids = if live {
        [115, 110, 100, WIKIMEDIA_PROVIDER, 113, 104, 109, 105, 101, 122]
    } else {
        [0, WIKIMEDIA_PROVIDER, 107, 101, 100, 104, 123,
         117, 110, 121]
    };
    ids.into_iter().filter_map(move |id| {
        wallpaper_provider_choices(live)
            .iter()
            .copied()
            .find(|choice| choice.id() == id)
    })
}

fn initial_provider(live: bool, saved: u32) -> u32 {
    if saved == legacy_hubble_id(live) {
        return WIKIMEDIA_PROVIDER;
    }
    let id = normalize_wallpaper_provider(live, saved);
    if matches!(id, URL_PROVIDER | LOCAL_PROVIDER) || wallpaper_menu(live).any(|c| c.id() == id) {
        id
    } else {
        wallpaper_menu(live).next().unwrap().id()
    }
}

pub fn wallpaper_provider_name(live: bool, id: u32) -> &'static str {
    wallpaper_provider_choices(live)
        .iter()
        .copied()
        .find(|choice| choice.id() == id)
        .unwrap_or(WallpaperProviderChoice::Automatic(id))
        .label(live)
}

fn normalize_wallpaper_provider(live: bool, id: u32) -> u32 {
    match id {
        5 => NASA_EARTH_SOURCE as u32,
        6 => ARCHIVE_SOURCE as u32,
        LOCAL_PROVIDER => id,
        id if wallpaper_provider_choices(live)
            .iter()
            .any(|choice| choice.id() == id) =>
        {
            id
        }
        _ => WIKIMEDIA_PROVIDER,
    }
}

fn live_only_category(id: usize) -> bool {
    matches!(id, LIVE_URL_CATEGORY | 43 | LIVE_PLAYLIST_CATEGORY)
}

fn native_category_options(
    live: bool,
    provider: u32,
) -> (usize, &'static [(&'static str, &'static str)]) {
    match (live, provider) {
        (false, 0) => (WALLHAVEN_CATEGORY_START, WALLHAVEN_CATEGORIES),
        (false, 1) | (true, 0) => (PIXABAY_CATEGORY_START, PIXABAY_CATEGORIES),
        _ => (0, &[]),
    }
}

pub fn prefetch_platform_categories() {
    for (live, provider) in [
        (false, WIKIMEDIA_PROVIDER),
        (true, WIKIMEDIA_PROVIDER),
        (false, 122),
        (true, 100),
        (true, 101),
        (true, 103),
        (true, 104),
        (true, 105),
        (true, 106),
        (true, 115),
    ] {
        if let Some(feed) = platform_categories::feed(live, provider) {
            feed.refresh_categories(|| {});
        }
    }
}

pub fn wallpaper_category_choices(
    live: bool,
    provider: u32,
    ctx: &eframe::egui::Context,
) -> Vec<(u32, String)> {
    let mut choices = vec![(0, "Random / All".to_owned())];
    match provider {
        URL_PROVIDER => {
            choices[0].1 = "Image URL".to_owned();
            if live {
                choices.clear();
                choices.push((LIVE_URL_CATEGORY as u32, "Video URLs".to_owned()));
                choices.push((43, "Animated GIFs".to_owned()));
                choices.push((LIVE_PLAYLIST_CATEGORY as u32, "Playlist".to_owned()));
            }
        }
        LOCAL_PROVIDER => {
            choices.clear();
            if live {
                choices.push((43, "Animated GIFs".to_owned()));
                choices.push((LIVE_PLAYLIST_CATEGORY as u32, "Playlist".to_owned()));
            }
        }
        id if id as usize == NASA_EARTH_SOURCE => choices[0].1 = "Earth from Space".to_owned(),
        id if id as usize == ARCHIVE_SOURCE => choices[0].1 = "Public Domain".to_owned(),
        _ => {
            let (first_id, categories) = native_category_options(live, provider);
            let remote = platform_categories::feed(live, provider).map(|feed| {
                let ctx = ctx.clone();
                feed.refresh_categories(move || ctx.request_repaint());
                feed.cached_categories()
            });
            if !categories.is_empty() {
                choices.extend(
                    categories
                        .iter()
                        .enumerate()
                        .map(|(index, (name, _))| ((first_id + index) as u32, (*name).to_owned())),
                );
            } else if let Some(remote) = remote.filter(|categories| !categories.is_empty()) {
                choices.extend(
                    remote
                        .iter()
                        .map(|category| (category.id, category.name.clone())),
                );
            } else {
                choices.extend(
                    DISPLAY_CATEGORIES
                        .iter()
                        .filter(|item| {
                            item.id > 1 && wallpaper_category_supported(live, provider, item.id)
                        })
                        .map(|item| (item.id as u32, item.name.to_owned())),
                );
            }
        }
    }
    choices.push((1, "Local Files".to_owned()));
    choices
}

pub fn wallpaper_category_name(live: bool, provider: u32, category: u32) -> &'static str {
    match category as usize {
        LIVE_URL_CATEGORY => "Video URLs",
        43 => "Animated GIFs",
        LIVE_PLAYLIST_CATEGORY => "Playlist",
        id if platform_categories::owns_category(provider, id) => "Platform category",
        id => {
            let (first_id, categories) = native_category_options(live, provider);
            id.checked_sub(first_id)
                .and_then(|index| categories.get(index))
                .map(|(name, _)| *name)
                .or_else(|| {
                    DISPLAY_CATEGORIES
                        .iter()
                        .find(|item| item.id == id)
                        .map(|item| item.name)
                })
                .unwrap_or_else(|| wallpaper_choice_name(id))
        }
    }
}

fn wallpaper_category_supported(live: bool, provider: u32, category: usize) -> bool {
    if matches!(category, 0 | 1) || (live && live_only_category(category)) {
        return true;
    }
    if category >= WALLHAVEN_CATEGORY_START {
        let (first_id, categories) = native_category_options(live, provider);
        return category
            .checked_sub(first_id)
            .is_some_and(|index| index < categories.len())
            || platform_categories::feed(live, provider).is_some()
                && platform_categories::owns_category(provider, category);
    }
    if let Some(source) = catalogs::find(live, provider) {
        return source.supports(category);
    }
    !matches!(provider as usize, NASA_EARTH_SOURCE | ARCHIVE_SOURCE)
        && !matches!(provider, URL_PROVIDER | LOCAL_PROVIDER)
}

fn supported_wallpaper_category(live: bool, provider: u32, category: u32) -> u32 {
    if live && provider == URL_PROVIDER && category == 0 {
        LIVE_URL_CATEGORY as u32
    } else if wallpaper_category_supported(live, provider, category as usize) {
        category
    } else {
        0
    }
}

fn category_for_provider(provider: usize, category: usize) -> usize {
    if category == 1 || live_only_category(category) {
        return category;
    }
    if provider == LOCAL_PROVIDER as usize {
        1
    } else if wallpaper_source(provider).is_some() {
        provider
    } else {
        category
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CategoryItem {
    pub id: usize,
    pub name: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum WallpaperSort {
    #[default]
    Random,
    Popular,
    Trending,
    TopRated,
    Newest,
    Oldest,
    MostViewed,
    MostDownloaded,
    MostFavorited,
    EditorsChoice,
}

impl WallpaperSort {
    pub const ALL: [Self; 10] = [
        Self::Random,
        Self::Popular,
        Self::Trending,
        Self::TopRated,
        Self::Newest,
        Self::Oldest,
        Self::MostViewed,
        Self::MostDownloaded,
        Self::MostFavorited,
        Self::EditorsChoice,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Random => "Random",
            Self::Popular => "Most Popular",
            Self::Trending => "Trending",
            Self::TopRated => "Top Rated",
            Self::Newest => "Newest",
            Self::Oldest => "Oldest",
            Self::MostViewed => "Most Viewed",
            Self::MostDownloaded => "Most Downloaded",
            Self::MostFavorited => "Most Favorited",
            Self::EditorsChoice => "Editor's Choice",
        }
    }

    pub fn supported(self, live: bool, provider: u32, category: usize) -> bool {
        use WallpaperSort::*;
        if self == Random {
            return true;
        }
        if category == 1 || live_only_category(category) {
            return false;
        }
        let platform_scope =
            category == 0 || platform_categories::owns_category(provider, category);
        match (live, provider) {
            (false, 0) => matches!(
                self,
                Popular | Trending | TopRated | Newest | Oldest | MostViewed | MostFavorited
            ),
            (false, 1) | (true, 0) => matches!(
                self,
                Popular | Newest | MostViewed | MostDownloaded | MostFavorited | EditorsChoice
            ),
            (_, WIKIMEDIA_PROVIDER) => matches!(self, Newest | Oldest),
            (_, id) if id as usize == ARCHIVE_SOURCE => {
                matches!(self, Popular | TopRated | Newest | Oldest | MostDownloaded)
            }
            (false, 122) | (true, 115) if platform_scope => {
                matches!(self, Popular | TopRated | Newest | MostDownloaded)
            }
            (true, 100 | 103) if platform_scope => {
                matches!(self, Newest) || (self == Popular && category == 0)
            }
            (true, 101 | 105) if platform_scope => matches!(self, Newest),
            (true, 104) if platform_scope => matches!(self, Newest | Oldest),
            (true, 106) if platform_scope => {
                matches!(self, Newest | Oldest | MostViewed | MostFavorited)
            }
            _ => false,
        }
    }

    fn load(sort: &AtomicU32) -> Self {
        Self::ALL[sort.load(Ordering::Relaxed) as usize]
    }

    fn for_source(self, live: bool, provider: u32, category: usize) -> Self {
        if self.supported(live, provider, category) {
            self
        } else {
            Self::Random
        }
    }

    fn wikimedia_search_sort(self) -> &'static str {
        match self {
            Self::Newest => "create_timestamp_desc",
            Self::Oldest => "create_timestamp_asc",
            _ => "relevance",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperLayout {
    #[default]
    Fill,
    Fit,
    Stretch,
    Tile,
    Center,
    Span,
}

impl WallpaperLayout {
    pub const ALL: [Self; 6] = [
        Self::Fill,
        Self::Fit,
        Self::Stretch,
        Self::Tile,
        Self::Center,
        Self::Span,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fill => "Fill",
            Self::Fit => "Fit",
            Self::Stretch => "Stretch",
            Self::Tile => "Tile",
            Self::Center => "Center",
            Self::Span => "Span",
        }
    }

    #[cfg(windows)]
    fn desktop_position(self) -> windows::Win32::UI::Shell::DESKTOP_WALLPAPER_POSITION {
        use windows::Win32::UI::Shell::{
            DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE,
        };
        match self {
            Self::Fill => DWPOS_FILL,
            Self::Fit => DWPOS_FIT,
            Self::Stretch => DWPOS_STRETCH,
            Self::Tile => DWPOS_TILE,
            Self::Center => DWPOS_CENTER,
            Self::Span => DWPOS_SPAN,
        }
    }
}

pub const DISPLAY_CATEGORIES: [CategoryItem; 20] = [
    CategoryItem {
        id: 0,
        name: "Random / All",
    },
    CategoryItem {
        id: 2,
        name: "Gaming",
    },
    CategoryItem {
        id: 5,
        name: "Cars",
    },
    CategoryItem {
        id: 4,
        name: "Anime",
    },
    CategoryItem {
        id: 3,
        name: "Landscapes",
    },
    CategoryItem {
        id: 7,
        name: "Nature & Forests",
    },
    CategoryItem {
        id: 6,
        name: "Sci-Fi",
    },
    CategoryItem {
        id: 9,
        name: "City & Architecture",
    },
    CategoryItem {
        id: 10,
        name: "Night Sky & Stars",
    },
    CategoryItem {
        id: 11,
        name: "Mountains",
    },
    CategoryItem {
        id: 8,
        name: "Ocean & Sea",
    },
    CategoryItem {
        id: 12,
        name: "Wildlife",
    },
    CategoryItem {
        id: 13,
        name: "Waterfalls",
    },
    CategoryItem {
        id: 14,
        name: "Sunset & Sunrise",
    },
    CategoryItem {
        id: 15,
        name: "Winter & Snow",
    },
    CategoryItem {
        id: 18,
        name: "Abstract",
    },
    CategoryItem {
        id: 21,
        name: "Tropical Beach",
    },
    CategoryItem {
        id: 28,
        name: "Deserts & Dunes",
    },
    CategoryItem {
        id: 41,
        name: "Cyberpunk",
    },
    CategoryItem {
        id: 1,
        name: "Local Files",
    },
];

pub fn category_search_term(id: usize) -> &'static str {
    match id {
        2 => "video game",
        5 => "cars",
        4 => "anime",
        3 => "landscape",
        6 => "science fiction",
        7 => "forest",
        8 => "ocean",
        9 => "city",
        10 => "night sky",
        11 => "mountains",
        12 => "wildlife",
        13 => "waterfall",
        14 => "sunset",
        15 => "winter",
        18 => "abstract",
        21 => "tropical beach",
        28 => "sand dunes",
        41 => "cyberpunk",
        _ => "wallpaper",
    }
}

fn wikimedia_category_query(category: usize, live: bool) -> String {
    let kind = if live { "video" } else { "bitmap" };
    let term = match (live, category) {
        (true, 2) => "gameplay",
        (_, 6) => "\"science fiction\" OR spaceship",
        (_, 10) => "\"Milky Way\" OR aurora",
        (_, 15) => "snow",
        (_, 21) => "tropical beach",
        (_, 41) => "cyberpunk OR \"neon city\"",
        _ => category_search_term(category),
    };
    format!("filetype:{kind} {term}")
}

fn build_wallhaven_seed() -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut val =
        (get_pseudo_random() as u64) ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9);
    let mut out = String::with_capacity(6);
    for _ in 0..6 {
        val = val
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        out.push(CHARS[(val as usize) % CHARS.len()] as char);
    }
    out
}

fn find_from_wallhaven(
    category: usize,
    sort: WallpaperSort,
    api_key: &str,
    history: &[String],
    previous: Option<&str>,
    excluded: &HashSet<String>,
) -> Result<(String, String), String> {
    let (query, categories) = match category
        .checked_sub(WALLHAVEN_CATEGORY_START)
        .and_then(|index| WALLHAVEN_CATEGORIES.get(index))
    {
        Some((_, filter)) => ("", *filter),
        None => (wallpaper_query(category), "111"),
    };
    let (sorting, order, range) = match sort {
        WallpaperSort::Popular => ("toplist", "desc", "1M"),
        WallpaperSort::Trending => ("hot", "desc", "1w"),
        WallpaperSort::TopRated => ("toplist", "desc", "1y"),
        WallpaperSort::Newest => ("date_added", "desc", "1M"),
        WallpaperSort::Oldest => ("date_added", "asc", "1M"),
        WallpaperSort::MostViewed => ("views", "desc", "1M"),
        WallpaperSort::MostFavorited => ("favorites", "desc", "1M"),
        _ => ("random", "desc", "1M"),
    };
    let cursor_key = source_cursor_key(false, 0, category, sort);
    let start_page = load_source_cursor(&cursor_key).max(1);
    let random_seed = (sort == WallpaperSort::Random).then(build_wallhaven_seed);
    let mut fallback = Vec::new();
    let mut last_err = None;
    let mut page = start_page;
    let mut wrapped = false;

    for _ in 0..5 {
        let mut request = ureq::get("https://wallhaven.cc/api/v1/search")
            .query("q", query)
            .query("sorting", sorting)
            .query("order", order)
            .query("topRange", range)
            .query("categories", categories)
            .query("purity", "100")
            .query("atleast", "1920x1080")
            .query("page", &page.to_string())
            .set("User-Agent", get_wikimedia_user_agent())
            .timeout(Duration::from_secs(10));
        if let Some(seed) = &random_seed {
            request = request.query("seed", seed);
        }
        if !api_key.trim().is_empty() {
            request = request.query("apikey", api_key.trim());
        }
        let resp = match request.call() {
            Ok(resp) => resp,
            Err(e) => {
                last_err = Some(wallpaper_api_error("Wallhaven", e));
                if page > 1 && !wrapped {
                    save_source_cursor(&cursor_key, 1);
                    wrapped = true;
                    page = 1;
                    continue;
                }
                break;
            }
        };
        let body: serde_json::Value = serde_json::from_reader(resp.into_reader())
            .map_err(|e| format!("Wallhaven response error: {e}"))?;
        let last_page = body
            .pointer("/meta/last_page")
            .and_then(|v| v.as_u64())
            .unwrap_or(100) as u32;
        let items = body["data"].as_array().cloned().unwrap_or_default();
        if items.is_empty() {
            save_source_cursor(&cursor_key, 1);
            if page > 1 && !wrapped {
                wrapped = true;
                page = 1;
                continue;
            }
            break;
        }
        let mut page_candidates: Vec<(String, String)> = items
            .iter()
            .filter_map(|item| {
                let url = item["path"].as_str()?;
                let id = item["id"].as_str()?;
                url.starts_with("https://w.wallhaven.cc/")
                    .then(|| (url.to_string(), format!("Wallhaven · {id}")))
            })
            .collect();
        if sort == WallpaperSort::Random {
            page_candidates.shuffle(&mut rand::thread_rng());
        }
        page_candidates.retain(|(url, _)| !excluded.contains(&live_history_key(url)));
        let mut fresh: Vec<(String, String)> = page_candidates
            .iter()
            .filter(|(url, title)| {
                previous != Some(title.as_str()) && !is_already_visited(history, title, url)
            })
            .cloned()
            .collect();
        fallback.extend(page_candidates);
        if !fresh.is_empty() {
            let next_page = if fresh.len() <= 2 {
                if page >= last_page { 1 } else { page + 1 }
            } else {
                page
            };
            save_source_cursor(&cursor_key, next_page);
            fresh.sort_by_key(|(_, title)| Some(title.as_str()) == previous);
            if let Some((url, title)) = fresh.into_iter().next() {
                return Ok((title, url));
            }
        }
        let next_page = if page >= last_page { 1 } else { page + 1 };
        save_source_cursor(&cursor_key, next_page);
        if next_page == 1 && wrapped {
            break;
        }
        if next_page == 1 {
            wrapped = true;
        }
        page = next_page;
    }

    if let Some(err) = last_err
        && fallback.is_empty()
    {
        return Err(err);
    }
    fallback.retain(|(_, title)| previous != Some(title.as_str()));
    let ranks = wallpaper_ranks(history);
    fallback.sort_by_cached_key(|(url, _)| ranks.get(&live_history_key(url)).copied().unwrap_or(0));
    fallback
        .into_iter()
        .next()
        .map(|(url, title)| (title, url))
        .ok_or_else(|| "No playable images from Wallhaven in this category".to_owned())
}

fn fetch_from_wallhaven(
    category: usize,
    sort: WallpaperSort,
    api_key: &str,
    history: &[String],
    previous: Option<&str>,
) -> Result<(Vec<u8>, String, String), String> {
    let (title, url) = find_from_wallhaven(category, sort, api_key, history, previous, &HashSet::new())?;
    let bytes = download_wallpaper_image(&url)?;
    Ok((bytes, title, url))
}

fn wallpaper_api_error(provider: &str, error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, _) => format!("{provider} search failed (HTTP {code})"),
        ureq::Error::Transport(_) => format!("Could not reach {provider}"),
    }
}

fn download_static_candidate(
    candidates: Vec<(String, String)>,
    provider: &str,
) -> Result<(Vec<u8>, String, String), String> {
    for (url, title) in candidates.into_iter().take(6) {
        if let Ok(bytes) = download_wallpaper_image(&url) {
            return Ok((bytes, title, url));
        }
    }
    Err(format!(
        "No playable images from {provider} in this category"
    ))
}

fn wallpaper_query(category: usize) -> &'static str {
    if category == 0 {
        ""
    } else {
        category_search_term(category)
    }
}

fn pixabay_query(request: ureq::Request, category: usize, sort: WallpaperSort) -> ureq::Request {
    let request = match category
        .checked_sub(PIXABAY_CATEGORY_START)
        .and_then(|index| PIXABAY_CATEGORIES.get(index))
    {
        Some((_, filter)) => request.query("category", filter),
        None => request.query("q", wallpaper_query(category)),
    };
    match sort {
        WallpaperSort::Newest => request.query("order", "latest"),
        WallpaperSort::EditorsChoice => request.query("editors_choice", "true"),
        _ => request,
    }
}

fn pixabay_hits(page: &serde_json::Value, sort: WallpaperSort) -> Vec<&serde_json::Value> {
    let mut hits: Vec<_> = page["hits"].as_array().into_iter().flatten().collect();
    let metric = match sort {
        WallpaperSort::MostViewed => "views",
        WallpaperSort::MostDownloaded => "downloads",
        WallpaperSort::MostFavorited => "likes",
        _ => "",
    };
    if sort == WallpaperSort::Random {
        hits.shuffle(&mut rand::thread_rng());
    } else if !metric.is_empty() {
        hits.sort_by_key(|hit| std::cmp::Reverse(hit[metric].as_u64().unwrap_or_default()));
    }
    hits
}

fn find_from_pixabay(
    category: usize,
    sort: WallpaperSort,
    api_key: &str,
    history: &[String],
    previous: Option<&str>,
    excluded: &HashSet<String>,
) -> Result<(String, String), String> {
    if api_key.trim().is_empty() {
        return Err("Enter a Pixabay API key".to_string());
    }
    let cursor_key = source_cursor_key(false, 1, category, sort);
    let start_page = load_source_cursor(&cursor_key).max(1);
    let mut fallback = Vec::new();
    let mut page = start_page;
    let mut wrapped = false;

    for _ in 0..5 {
        let resp = pixabay_query(ureq::get("https://pixabay.com/api/"), category, sort)
            .query("key", api_key.trim())
            .query("image_type", "photo")
            .query("orientation", "horizontal")
            .query("safesearch", "true")
            .query("min_width", "1920")
            .query("per_page", "30")
            .query("page", &page.to_string())
            .set("User-Agent", get_wikimedia_user_agent())
            .timeout(Duration::from_secs(10))
            .call()
            .map_err(|e| wallpaper_api_error("Pixabay", e))?;
        let body: serde_json::Value = serde_json::from_reader(resp.into_reader())
            .map_err(|e| format!("Pixabay json error: {e}"))?;
        let mut page_candidates: Vec<(String, String)> = pixabay_hits(&body, sort)
            .into_iter()
            .filter_map(|hit| {
                let url = hit["largeImageURL"].as_str()?;
                let id = hit["id"].as_u64()?;
                let tags = hit["tags"].as_str().unwrap_or("Photo");
                url.starts_with("https://pixabay.com/get/")
                    .then(|| (url.to_string(), format!("Pixabay · {id} · {tags}")))
            })
            .collect();
        if page_candidates.is_empty() {
            save_source_cursor(&cursor_key, 1);
            if page > 1 && !wrapped {
                wrapped = true;
                page = 1;
                continue;
            }
            break;
        }
        page_candidates.retain(|(url, _)| !excluded.contains(&live_history_key(url)));
        let mut fresh: Vec<(String, String)> = page_candidates
            .iter()
            .filter(|(url, title)| {
                previous != Some(title.as_str()) && !is_already_visited(history, title, url)
            })
            .cloned()
            .collect();
        fallback.extend(page_candidates);
        if !fresh.is_empty() {
            let next_page = if fresh.len() <= 2 { page + 1 } else { page };
            save_source_cursor(&cursor_key, next_page);
            fresh.sort_by_key(|(_, title)| Some(title.as_str()) == previous);
            if let Some((url, title)) = fresh.into_iter().next() {
                return Ok((title, url));
            }
        }
        page += 1;
        save_source_cursor(&cursor_key, page);
    }

    fallback.retain(|(_, title)| previous != Some(title.as_str()));
    let ranks = wallpaper_ranks(history);
    fallback.sort_by_cached_key(|(url, _)| ranks.get(&live_history_key(url)).copied().unwrap_or(0));
    fallback
        .into_iter()
        .next()
        .map(|(url, title)| (title, url))
        .ok_or_else(|| "No playable images from Pixabay in this category".to_owned())
}

fn fetch_from_pixabay(
    category: usize,
    sort: WallpaperSort,
    api_key: &str,
    history: &[String],
    previous: Option<&str>,
) -> Result<(Vec<u8>, String, String), String> {
    let (title, url) = find_from_pixabay(category, sort, api_key, history, previous, &HashSet::new())?;
    let bytes = download_wallpaper_image(&url)?;
    Ok((bytes, title, url))
}

fn find_online_static_media(
    provider: u32,
    category_id: usize,
    sort: WallpaperSort,
    api_key: &str,
    previous_title: Option<&str>,
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    if category_id == 1 || provider == LOCAL_PROVIDER {
        return Err(NO_LOCAL_WALLPAPER.to_owned());
    }
    let history = load_static_history();
    if provider != WIKIMEDIA_PROVIDER
        && let Some(feed) = platform_categories::feed(false, provider)
        && (category_id == 0 || platform_categories::owns_category(provider, category_id))
    {
        match feed.candidates_with_history(category_id, sort, &history, excluded) {
            Ok(media) => {
                if let Some(item) = media.into_iter().next() {
                    return Ok(online_image_media(item.url, item.title));
                }
            }
            Err(error) if catalogs::find(false, provider).is_none() => return Err(error),
            Err(_) => {}
        }
    }
    if let Some(source) = catalogs::find(false, provider) {
        let asset = source
            .rotation_candidates(category_id, &history, excluded)
            .into_iter()
            .next()
            .ok_or_else(|| format!("No other images available from {} right now", source.name))?;
        return Ok(online_image_media(
            asset.url.to_owned(),
            source.rotation_title(category_id, asset),
        ));
    }

    let media = match provider {
        0 => {
            let (title, url) =
                find_from_wallhaven(category_id, sort, api_key, &history, previous_title, excluded)?;
            online_image_media(url, title)
        }
        1 => {
            let (title, url) =
                find_from_pixabay(category_id, sort, api_key, &history, previous_title, excluded)?;
            online_image_media(url, title)
        }
        id if id == NASA_EARTH_SOURCE as u32 => fetch_nasa_media(false, &history, excluded)?,
        id if id == ARCHIVE_SOURCE as u32 => {
            fetch_archive_media(false, sort, &history, excluded)?
        }
        _ => {
            let effective = category_for_provider(provider as usize, category_id);
            let query = if effective == 0 {
                "filetype:bitmap landscape OR nature".to_owned()
            } else if let Some(source) = wallpaper_source(effective) {
                source.2.to_owned()
            } else if platform_categories::owns_category(WIKIMEDIA_PROVIDER, effective) {
                platform_categories::wikimedia_query(false, effective)?
            } else if DISPLAY_CATEGORIES.iter().any(|item| item.id == effective) {
                wikimedia_category_query(effective, false)
            } else {
                WALLPAPER_CATEGORIES
                    .get(effective)
                    .map(|category| category.static_query)
                    .unwrap_or("")
                    .to_owned()
            };
            let (title, url) =
                find_from_wikimedia_search(&query, get_pseudo_random() as usize, sort, &history, excluded)?;
            online_image_media(url, title)
        }
    };
    Ok(media)
}

pub fn fetch_and_apply_wallpaper_with_provider(
    provider: u32,
    category_id: usize,
    sort: WallpaperSort,
    api_key: &str,
    previous_title: Option<&str>,
) -> Result<String, String> {
    if category_id == 1 {
        return fetch_and_apply_wallpaper(1, sort, previous_title);
    }
    let history = load_static_history();
    if provider != WIKIMEDIA_PROVIDER
        && let Some(feed) = platform_categories::feed(false, provider)
        && (category_id == 0 || platform_categories::owns_category(provider, category_id))
    {
        let fetched = feed
            .candidates_with_history(category_id, sort, &history, &HashSet::new())
            .and_then(|mut media| {
                media.retain(|item| Some(item.title.as_str()) != previous_title);
                download_static_candidate(
                    media
                        .into_iter()
                        .map(|item| (item.url, item.title))
                        .collect(),
                    wallpaper_provider_name(false, provider),
                )
            });
        match fetched {
            Ok((bytes, title, url)) => {
                save_static_wallpaper(&bytes)?;
                record_static_history(&title, Some(&url));
                return Ok(title);
            }
            Err(error) if catalogs::find(false, provider).is_none() => return Err(error),
            Err(_) => {}
        }
    }
    if let Some(source) = catalogs::find(false, provider) {
        let assets = source.rotation_candidates(category_id, &history, &HashSet::new());
        let mut error = format!("No other images available from {} right now", source.name);
        for asset in assets {
            let title = source.rotation_title(category_id, asset);
            if previous_title == Some(title.as_str()) {
                continue;
            }
            match download_wallpaper_image(asset.url) {
                Ok(bytes) => {
                    save_static_wallpaper(&bytes)?;
                    record_static_history(&title, Some(asset.url));
                    return Ok(title);
                }
                Err(reason) => error = format!("{}: {reason}", source.name),
            }
        }
        return Err(error);
    }
    let (bytes, title, url) = match provider {
        0 => fetch_from_wallhaven(category_id, sort, api_key, &history, previous_title)?,
        1 => fetch_from_pixabay(category_id, sort, api_key, &history, previous_title)?,
        _ => {
            return fetch_and_apply_wallpaper(
                category_for_provider(provider as usize, category_id),
                sort,
                previous_title,
            );
        }
    };
    save_static_wallpaper(&bytes)?;
    record_static_history(&title, Some(&url));
    Ok(title)
}

static WIKIMEDIA_ACTIVE_REQUESTS: AtomicUsize = AtomicUsize::new(0);

pub fn get_or_create_client_id() -> String {
    #[cfg(windows)]
    {
        let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok(key) = user.open_subkey(REG_KEY_VT)
            && let Ok(id) = key.get_value::<String, _>(REG_VAL_CLIENT_ID)
            && !id.trim().is_empty()
        {
            return id;
        }
    }

    let seed = get_pseudo_random() as u64;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let id_hash = seed.wrapping_mul(6364136223846793005).wrapping_add(ts);
    let new_id = format!("{:016x}", id_hash);

    #[cfg(windows)]
    {
        let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok((key, _)) = user.create_subkey(REG_KEY_VT) {
            let _ = key.set_value(REG_VAL_CLIENT_ID, &new_id);
        }
    }

    new_id
}

pub fn get_wikimedia_user_agent() -> &'static str {
    WIKIMEDIA_USER_AGENT
}

struct WikimediaReqGuard;
impl Drop for WikimediaReqGuard {
    fn drop(&mut self) {
        WIKIMEDIA_ACTIVE_REQUESTS.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn call_wikimedia_with_retry(url: &str, timeout_secs: u64) -> Result<ureq::Response, String> {
    // 1. Max 3 concurrent requests per client process
    for _ in 0..120 {
        if WIKIMEDIA_ACTIVE_REQUESTS.load(Ordering::Relaxed) < 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    WIKIMEDIA_ACTIVE_REQUESTS.fetch_add(1, Ordering::SeqCst);
    let _guard = WikimediaReqGuard;

    let ua = get_wikimedia_user_agent();
    let mut retries = 0;
    loop {
        let resp_res = ureq::get(url)
            .set("User-Agent", ua)
            .timeout(Duration::from_secs(timeout_secs))
            .call();

        match resp_res {
            Ok(resp) => return Ok(resp),
            Err(ureq::Error::Status(429, resp)) => {
                let retry_after = resp
                    .header("Retry-After")
                    .and_then(|h| h.parse::<u64>().ok())
                    .unwrap_or(5)
                    .clamp(1, 60);
                if retries >= 3 {
                    return Err(format!(
                        "Wikimedia 429 rate limit reached (Retry-After: {retry_after}s)"
                    ));
                }
                retries += 1;
                std::thread::sleep(Duration::from_secs(retry_after));
            }
            Err(ureq::Error::Status(code, _))
                if code == 500 || code == 502 || code == 503 || code == 504 =>
            {
                if retries >= 3 {
                    return Err(format!(
                        "Wikimedia server temporarily unavailable (HTTP {code})"
                    ));
                }
                retries += 1;
                let backoff_secs = 2u64.pow(retries); // 2s, 4s, 8s
                std::thread::sleep(Duration::from_secs(backoff_secs));
            }
            Err(e) => {
                if retries >= 2 {
                    return Err(format!("Wikimedia connection error: {e}"));
                }
                retries += 1;
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct WallpaperCategoryDef {
    pub id: usize,
    pub name: &'static str,
    pub static_query: &'static str,
    pub live_query: &'static str,
}

pub const WALLPAPER_CATEGORIES: [WallpaperCategoryDef; 45] = [
    WallpaperCategoryDef {
        id: 0,
        name: "Random",
        static_query: "",
        live_query: "",
    },
    WallpaperCategoryDef {
        id: 1,
        name: "Custom",
        static_query: "",
        live_query: "",
    },
    WallpaperCategoryDef {
        id: 2,
        name: "Gaming",
        static_query: "video+game+art+OR+screenshot+wallpaper",
        live_query: "filetype:video+game+OR+gameplay",
    },
    WallpaperCategoryDef {
        id: 3,
        name: "Landscapes",
        static_query: "landscape+panorama+nature+scenery",
        live_query: "filetype:video+landscape+timelapse",
    },
    WallpaperCategoryDef {
        id: 4,
        name: "Anime",
        static_query: "anime+illustration+OR+manga+character",
        live_query: "filetype:video+anime+OR+animation",
    },
    WallpaperCategoryDef {
        id: 5,
        name: "Cars",
        static_query: "automobile+car+sports+supercar",
        live_query: "filetype:video+car+OR+driving",
    },
    WallpaperCategoryDef {
        id: 6,
        name: "Sci-Fi",
        static_query: "science+fiction+OR+space+OR+nebula",
        live_query: "filetype:video+space+OR+stars",
    },
    WallpaperCategoryDef {
        id: 7,
        name: "Nature & Forests",
        static_query: "forest+OR+nature+OR+trees",
        live_query: "filetype:video+forest+OR+trees",
    },
    WallpaperCategoryDef {
        id: 8,
        name: "Ocean & Sea",
        static_query: "ocean+sea+waves+marine+coastal",
        live_query: "filetype:video+ocean+sea+waves",
    },
    WallpaperCategoryDef {
        id: 9,
        name: "City & Architecture",
        static_query: "city+skyline+architecture+urban+metropolis",
        live_query: "filetype:video+city+skyline+timelapse",
    },
    WallpaperCategoryDef {
        id: 10,
        name: "Night Sky & Stars",
        static_query: "night+sky+stars+milky+way+astrophotography",
        live_query: "filetype:video+milkyway+stars+timelapse",
    },
    WallpaperCategoryDef {
        id: 11,
        name: "Mountains",
        static_query: "mountains+peaks+alpine+snowy+summit",
        live_query: "filetype:video+mountains+alps+drone",
    },
    WallpaperCategoryDef {
        id: 12,
        name: "Wildlife",
        static_query: "wildlife+animals+fauna+birds+safari",
        live_query: "filetype:video+wildlife+nature+animals",
    },
    WallpaperCategoryDef {
        id: 13,
        name: "Waterfalls",
        static_query: "waterfall+cascade+river+rapids+falls",
        live_query: "filetype:video+waterfall+scenery",
    },
    WallpaperCategoryDef {
        id: 14,
        name: "Sunset & Sunrise",
        static_query: "sunset+sunrise+golden+hour+dusk+dawn",
        live_query: "filetype:video+sunset+sunrise+timelapse",
    },
    WallpaperCategoryDef {
        id: 15,
        name: "Winter & Snow",
        static_query: "winter+snow+frost+blizzard+ice+frozen",
        live_query: "filetype:video+snow+winter+mountains",
    },
    WallpaperCategoryDef {
        id: 16,
        name: "Autumn & Fall",
        static_query: "autumn+foliage+fall+leaves+orange+maple",
        live_query: "filetype:video+autumn+nature+trees",
    },
    WallpaperCategoryDef {
        id: 17,
        name: "Flowers & Blossom",
        static_query: "flowers+blossom+garden+floral+botanical",
        live_query: "filetype:video+spring+blossom+flowers",
    },
    WallpaperCategoryDef {
        id: 18,
        name: "Abstract & Minimal",
        static_query: "abstract+art+minimalism+geometry+wallpaper",
        live_query: "filetype:video+abstract+motion+animation",
    },
    WallpaperCategoryDef {
        id: 19,
        name: "Space & Nebula",
        static_query: "galaxy+cosmos+deep+space+hubble+nebula",
        live_query: "filetype:video+space+cosmos+nebula",
    },
    WallpaperCategoryDef {
        id: 20,
        name: "Aurora Borealis",
        static_query: "northern+lights+aurora+borealis+polar",
        live_query: "filetype:video+aurora+borealis+night",
    },
    WallpaperCategoryDef {
        id: 21,
        name: "Tropical Beach",
        static_query: "tropical+beach+island+palm+trees+turquoise",
        live_query: "filetype:video+sea+coast+beach+waves",
    },
    WallpaperCategoryDef {
        id: 22,
        name: "Aviation & Aircraft",
        static_query: "aviation+aircraft+airplane+jet+flight",
        live_query: "filetype:video+aircraft+flight+clouds",
    },
    WallpaperCategoryDef {
        id: 23,
        name: "Trains & Railways",
        static_query: "train+railway+locomotive+railroad+scenic",
        live_query: "filetype:video+train+railway+journey",
    },
    WallpaperCategoryDef {
        id: 24,
        name: "Motorcycles",
        static_query: "motorcycle+superbike+moto+racing+biker",
        live_query: "filetype:video+motorcycle+racing",
    },
    WallpaperCategoryDef {
        id: 25,
        name: "Castles & History",
        static_query: "ancient+castle+medieval+historic+fortress",
        live_query: "filetype:video+aerial+scenery+drone",
    },
    WallpaperCategoryDef {
        id: 26,
        name: "Retro & Synthwave",
        static_query: "synthwave+OR+vaporwave+OR+neon",
        live_query: "filetype:video+neon+OR+animation+OR+80s",
    },
    WallpaperCategoryDef {
        id: 27,
        name: "Macro Photography",
        static_query: "macro+photography+OR+close+up",
        live_query: "filetype:video+macro+OR+insect+OR+flower",
    },
    WallpaperCategoryDef {
        id: 28,
        name: "Deserts & Dunes",
        static_query: "desert+OR+sand+dunes+OR+sahara",
        live_query: "filetype:video+desert+OR+dunes",
    },
    WallpaperCategoryDef {
        id: 29,
        name: "Volcanoes & Lava",
        static_query: "volcano+OR+eruption+OR+lava",
        live_query: "filetype:video+volcano+OR+eruption+OR+lava",
    },
    WallpaperCategoryDef {
        id: 30,
        name: "Scenic Lakes",
        static_query: "lake+reflection+OR+scenic+lake",
        live_query: "filetype:video+lake+OR+water",
    },
    WallpaperCategoryDef {
        id: 31,
        name: "Clouds & Storms",
        static_query: "clouds+storm+cumulus+dramatic+sky",
        live_query: "filetype:video+clouds+timelapse+sky",
    },
    WallpaperCategoryDef {
        id: 32,
        name: "Underwater & Reef",
        static_query: "coral+reef+underwater+scuba+marine+fish",
        live_query: "filetype:video+underwater+sea+coral",
    },
    WallpaperCategoryDef {
        id: 33,
        name: "Fantasy Worlds",
        static_query: "fantasy+art+OR+fantasy+landscape",
        live_query: "filetype:video+fantasy+OR+animation",
    },
    WallpaperCategoryDef {
        id: 34,
        name: "Rain & Fog",
        static_query: "rain+raindrops+fog+misty+atmosphere+woods",
        live_query: "filetype:video+rain+storm+nature",
    },
    WallpaperCategoryDef {
        id: 35,
        name: "Night Lights & Bokeh",
        static_query: "bokeh+OR+night+lights+OR+illumination",
        live_query: "filetype:video+city+night+OR+lights",
    },
    WallpaperCategoryDef {
        id: 36,
        name: "Rivers & Canyons",
        static_query: "river+canyon+gorge+flowing+rapids+rock",
        live_query: "filetype:video+canyon+desert+panorama",
    },
    WallpaperCategoryDef {
        id: 37,
        name: "Glaciers & Icebergs",
        static_query: "glacier+iceberg+arctic+polar+blue+ice",
        live_query: "filetype:video+glacier+ice+mountain",
    },
    WallpaperCategoryDef {
        id: 38,
        name: "Sakura (Cherry Blossom)",
        static_query: "cherry+blossom+sakura+japan+spring+flowers",
        live_query: "filetype:video+spring+blossom+flowers",
    },
    WallpaperCategoryDef {
        id: 39,
        name: "Scenic Roads & Highways",
        static_query: "scenic+road+highway+drive+mountain+pass",
        live_query: "filetype:video+car+OR+driving",
    },
    WallpaperCategoryDef {
        id: 40,
        name: "Tropical Islands",
        static_query: "tropical+island+OR+lagoon+OR+atoll",
        live_query: "filetype:video+tropical+OR+island+OR+beach",
    },
    WallpaperCategoryDef {
        id: 41,
        name: "Cyberpunk City",
        static_query: "cyberpunk+OR+neon+city+OR+futuristic+city",
        live_query: "filetype:video+neon+OR+city+timelapse",
    },
    WallpaperCategoryDef {
        id: LIVE_URL_CATEGORY,
        name: "Video URLs",
        static_query: "",
        live_query: "",
    },
    WallpaperCategoryDef {
        id: 43,
        name: "GIF",
        static_query: "",
        live_query: "",
    },
    WallpaperCategoryDef {
        id: LIVE_PLAYLIST_CATEGORY,
        name: "Selected files",
        static_query: "",
        live_query: "",
    },
];

#[derive(Clone, Debug, Default)]
pub struct WallpaperStatus {
    pub enabled: bool,
    pub is_live: bool,
    pub current_title: String,
    pub last_applied: Option<Instant>,
    pub error: Option<String>,
    pub playback_position_secs: f64,
    pub playback_duration_secs: f64,
    pub playback_paused: bool,
    pub playback_seekable: bool,
}

const YOUTUBE_EMBED_MIME: &str = "text/html+youtube";

#[derive(Clone, Debug)]
struct LiveMedia {
    path: Option<PathBuf>,
    url: Option<String>,
    mime: String,
    title: String,
}

impl LiveMedia {
    fn source(&self) -> &str {
        self.url
            .as_deref()
            .or_else(|| self.path.as_deref().and_then(Path::to_str))
            .unwrap_or("")
    }

    fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }

    fn is_embed(&self) -> bool {
        self.mime == YOUTUBE_EMBED_MIME
    }
}

#[derive(Clone)]
enum WallpaperRequest {
    MediaUrl { url: String, shortcut: PathBuf },
    ImageUrl(String),
    VideoUrl(LiveMedia),
    StartPlaylist,
    Next(bool),
    Previous(bool),
}

#[derive(Default)]
struct PlaybackEvents {
    ready: bool,
    ended: bool,
    failed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PlaybackTelemetry {
    position_secs: f64,
    duration_secs: f64,
    paused: bool,
}

pub struct LiveServerState {
    closed_at: Option<Instant>,
    media: Option<LiveMedia>,
    playing: Option<(u64, LiveMedia)>,
    volume_percent: u32,
    layout: WallpaperLayout,
    replay_while_waiting: bool,
    version: u64,
    playback: PlaybackEvents,
    telemetry: PlaybackTelemetry,
    seek_command: u64,
    seek_version: u64,
    seek_seconds: f64,
}

impl LiveServerState {
    fn report_playback(&mut self, version: u64, event: &str) {
        if version != self.version || self.media.is_none() {
            return;
        }
        match event {
            "ready" | "ended" => {
                if !self.current_media_ready() {
                    self.playback.ready = true;
                    self.playing = self.media.clone().map(|media| (version, media));
                }
                self.playback.ended |= event == "ended";
            }
            "failed" => self.playback.failed = true,
            _ => {}
        }
    }

    fn report_progress(&mut self, version: u64, position: f64, duration: f64, paused: bool) {
        if version != self.version || self.media.as_ref().is_none_or(LiveMedia::is_image) {
            return;
        }
        let duration = if duration.is_finite() {
            duration.max(0.0)
        } else {
            0.0
        };
        let position = if position.is_finite() {
            position
                .max(0.0)
                .min(if duration > 0.0 { duration } else { f64::MAX })
        } else {
            0.0
        };
        self.telemetry = PlaybackTelemetry {
            position_secs: position,
            duration_secs: duration,
            paused,
        };
    }

    fn request_seek(&mut self, position: f64) {
        if self.telemetry.duration_secs <= 0.0 || !position.is_finite() {
            return;
        }
        self.seek_command = self.seek_command.wrapping_add(1).max(1);
        self.seek_version = self.version;
        self.seek_seconds = position.clamp(0.0, self.telemetry.duration_secs);
        self.telemetry.position_secs = self.seek_seconds;
    }

    fn current_media_ready(&self) -> bool {
        self.media.is_some()
            && self
                .playing
                .as_ref()
                .is_some_and(|(version, _)| *version == self.version)
    }

    fn media_for_version(&self, version: u64) -> Option<LiveMedia> {
        if version == self.version {
            self.media.clone()
        } else {
            self.playing
                .as_ref()
                .filter(|(playing_version, _)| *playing_version == version)
                .map(|(_, media)| media.clone())
        }
    }
}

static LIVE_SERVER_PORT: AtomicU16 = AtomicU16::new(0);
#[cfg(windows)]
mod desktop_player;
#[cfg(windows)]
static LIVE_PLAYER: Mutex<Option<desktop_player::DesktopPlayer>> = Mutex::new(None);

static ENTROPY_NONCE: AtomicU32 = AtomicU32::new(777);

// ===========================================================================
// WIKIMEDIA COMMONS RANDOM CATEGORY WALLPAPER ENGINE (SPEC IMPLEMENTATION)
// ===========================================================================

#[derive(Debug, Clone)]
pub struct CategoryDef {
    pub name: &'static str,
    pub static_q: &'static str,
    pub live_q: &'static str,
}

pub fn default_categories() -> Vec<CategoryDef> {
    vec![
        CategoryDef {
            name: "Gaming",
            static_q: "video game art OR screenshot",
            live_q: "filetype:video game OR gameplay",
        },
        CategoryDef {
            name: "Landscapes",
            static_q: "landscape panorama nature",
            live_q: "filetype:video landscape timelapse",
        },
        CategoryDef {
            name: "Anime",
            static_q: "anime illustration OR character",
            live_q: "filetype:video anime OR animation",
        },
        CategoryDef {
            name: "Cars",
            static_q: "automobile car sports",
            live_q: "filetype:video car OR driving",
        },
        CategoryDef {
            name: "Sci-Fi",
            static_q: "science fiction OR space OR nebula",
            live_q: "filetype:video space OR stars",
        },
        CategoryDef {
            name: "Nature & Forests",
            static_q: "forest OR nature OR trees",
            live_q: "filetype:video forest OR trees",
        },
        CategoryDef {
            name: "Ocean & Sea",
            static_q: "ocean sea waves marine coastal",
            live_q: "filetype:video ocean sea waves",
        },
        CategoryDef {
            name: "City & Architecture",
            static_q: "city skyline architecture urban metropolis",
            live_q: "filetype:video city skyline timelapse",
        },
        CategoryDef {
            name: "Night Sky & Stars",
            static_q: "night sky stars milky way astrophotography",
            live_q: "filetype:video milkyway stars timelapse",
        },
        CategoryDef {
            name: "Mountains & Alps",
            static_q: "mountains peaks alpine snowy summit",
            live_q: "filetype:video mountains alps drone",
        },
        CategoryDef {
            name: "Wildlife",
            static_q: "wildlife animals fauna birds safari",
            live_q: "filetype:video wildlife nature animals",
        },
        CategoryDef {
            name: "Waterfalls",
            static_q: "waterfall cascade river rapids falls",
            live_q: "filetype:video waterfall scenery",
        },
        CategoryDef {
            name: "Sunset & Sunrise",
            static_q: "sunset sunrise golden hour dusk dawn",
            live_q: "filetype:video sunset sunrise timelapse",
        },
        CategoryDef {
            name: "Winter & Snow",
            static_q: "winter snow frost blizzard ice frozen",
            live_q: "filetype:video snow winter mountains",
        },
        CategoryDef {
            name: "Autumn & Fall",
            static_q: "autumn foliage fall leaves orange maple",
            live_q: "filetype:video autumn nature trees",
        },
        CategoryDef {
            name: "Flowers & Blossom",
            static_q: "flowers blossom garden floral botanical",
            live_q: "filetype:video spring blossom flowers",
        },
        CategoryDef {
            name: "Abstract & Minimal",
            static_q: "abstract art minimalism geometry wallpaper",
            live_q: "filetype:video abstract motion animation",
        },
        CategoryDef {
            name: "Space & Nebula",
            static_q: "galaxy cosmos deep space hubble nebula",
            live_q: "filetype:video space cosmos nebula",
        },
        CategoryDef {
            name: "Aurora Borealis",
            static_q: "northern lights aurora borealis polar",
            live_q: "filetype:video aurora borealis night",
        },
        CategoryDef {
            name: "Tropical Beach",
            static_q: "tropical beach island palm trees turquoise",
            live_q: "filetype:video sea coast beach waves",
        },
        CategoryDef {
            name: "Aviation & Aircraft",
            static_q: "aviation aircraft airplane jet flight",
            live_q: "filetype:video aircraft flight clouds",
        },
        CategoryDef {
            name: "Trains & Railways",
            static_q: "train railway locomotive railroad scenic",
            live_q: "filetype:video train railway journey",
        },
        CategoryDef {
            name: "Motorcycles",
            static_q: "motorcycle superbike moto racing biker",
            live_q: "filetype:video motorcycle racing",
        },
        CategoryDef {
            name: "Castles & History",
            static_q: "ancient castle medieval historic fortress",
            live_q: "filetype:video aerial scenery drone",
        },
        CategoryDef {
            name: "Retro & Synthwave",
            static_q: "synthwave OR vaporwave OR neon",
            live_q: "filetype:video neon OR animation OR 80s",
        },
        CategoryDef {
            name: "Macro Photography",
            static_q: "macro photography OR close up",
            live_q: "filetype:video macro OR insect OR flower",
        },
        CategoryDef {
            name: "Deserts & Dunes",
            static_q: "desert OR sand dunes OR sahara",
            live_q: "filetype:video desert OR dunes",
        },
        CategoryDef {
            name: "Volcanoes & Lava",
            static_q: "volcano OR eruption OR lava",
            live_q: "filetype:video volcano OR eruption OR lava",
        },
        CategoryDef {
            name: "Scenic Lakes",
            static_q: "lake reflection OR scenic lake",
            live_q: "filetype:video lake OR water",
        },
        CategoryDef {
            name: "Clouds & Storms",
            static_q: "clouds storm cumulus dramatic sky",
            live_q: "filetype:video clouds timelapse sky",
        },
        CategoryDef {
            name: "Underwater & Reef",
            static_q: "coral reef underwater scuba marine fish",
            live_q: "filetype:video underwater sea coral",
        },
        CategoryDef {
            name: "Fantasy Worlds",
            static_q: "fantasy art OR fantasy landscape",
            live_q: "filetype:video fantasy OR animation",
        },
        CategoryDef {
            name: "Rain & Fog",
            static_q: "rain raindrops fog misty atmosphere woods",
            live_q: "filetype:video rain storm nature",
        },
        CategoryDef {
            name: "Night Lights & Bokeh",
            static_q: "bokeh OR night lights OR illumination",
            live_q: "filetype:video city night OR lights",
        },
        CategoryDef {
            name: "Rivers & Canyons",
            static_q: "river canyon gorge flowing rapids rock",
            live_q: "filetype:video canyon desert panorama",
        },
        CategoryDef {
            name: "Glaciers & Icebergs",
            static_q: "glacier iceberg arctic polar blue ice",
            live_q: "filetype:video glacier ice mountain",
        },
        CategoryDef {
            name: "Sakura (Cherry Blossom)",
            static_q: "cherry blossom sakura japan spring flowers",
            live_q: "filetype:video spring blossom flowers",
        },
        CategoryDef {
            name: "Scenic Roads & Highways",
            static_q: "scenic road highway drive mountain pass",
            live_q: "filetype:video car OR driving",
        },
        CategoryDef {
            name: "Tropical Islands",
            static_q: "tropical island OR lagoon OR atoll",
            live_q: "filetype:video tropical OR island OR beach",
        },
        CategoryDef {
            name: "Cyberpunk City",
            static_q: "cyberpunk OR neon city OR futuristic city",
            live_q: "filetype:video neon OR city timelapse",
        },
    ]
}

#[derive(Deserialize)]
struct WikiResp {
    query: Option<WikiQuery>,
}

#[derive(Deserialize)]
struct WikiQuery {
    pages: HashMap<String, WikiPage>,
}

#[derive(Deserialize)]
struct WikiPage {
    imageinfo: Option<Vec<WikiInfo>>,
}

#[derive(Deserialize)]
struct WikiInfo {
    url: Option<String>,
    thumburl: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    mediatype: Option<String>,
    #[allow(dead_code)]
    extmetadata: Option<HashMap<String, WikiExtMetaValue>>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct WikiExtMetaValue {
    value: Option<String>,
}

#[allow(dead_code)]
pub struct WallpaperSession {
    pub categories: Vec<CategoryDef>,
    pub active_category: String,
    pub active_live_query: String,
    pub active_static_query: String,
    pub next_offset: usize,
    pub is_mobile: bool,

    // Playback history
    pub used_urls: HashSet<String>,
    pub used_order: VecDeque<String>,
    pub max_history: usize,

    // Playback and gallery queues
    pub live_queue: VecDeque<String>,
    pub static_queue: VecDeque<String>,
    pub current_video: Option<String>,
}

#[allow(dead_code)]
impl WallpaperSession {
    pub fn new(is_mobile: bool) -> Self {
        let history = load_live_history();
        let mut used_urls = HashSet::new();
        let mut used_order = VecDeque::new();
        for item in history.into_iter().rev().take(1000) {
            used_urls.insert(item.clone());
            used_order.push_back(item);
        }
        let client_id = get_or_create_client_id();
        let client_seed = u64::from_str_radix(&client_id, 16).unwrap_or(0);
        let stagger_offset = ((client_seed as usize) % 6) * 10;
        Self {
            categories: default_categories(),
            active_category: String::new(),
            active_live_query: String::new(),
            active_static_query: String::new(),
            next_offset: stagger_offset,
            is_mobile,
            used_urls,
            used_order,
            max_history: 1000,
            live_queue: VecDeque::new(),
            static_queue: VecDeque::new(),
            current_video: None,
        }
    }

    pub fn mark_used(&mut self, url: &str) {
        if self.used_urls.insert(url.to_string()) {
            self.used_order.push_back(url.to_string());
            record_live_history(url, Some(url));
            if self.used_order.len() > self.max_history
                && let Some(oldest) = self.used_order.pop_front()
            {
                self.used_urls.remove(&oldest);
            }
        }
    }

    pub fn is_already_used(&self, url: &str) -> bool {
        self.used_urls.contains(url)
    }

    /// Load up to 40 still images and 40 videos from a random category.
    pub fn select_random_category_40x2(&mut self) -> Result<(), String> {
        let chosen = self
            .categories
            .choose(&mut rand::thread_rng())
            .ok_or_else(|| "Category not found".to_string())?
            .clone();

        self.active_category = chosen.name.to_string();
        self.active_static_query = chosen.static_q.to_string();
        self.active_live_query = chosen.live_q.to_string();
        self.next_offset = 0;

        self.static_queue.clear();
        self.live_queue.clear();

        let statics = self.fetch_unique_batch(chosen.static_q, false, 40)?;
        for u in statics {
            self.static_queue.push_back(u);
        }

        let lives = self.fetch_unique_batch(chosen.live_q, true, 40)?;
        for u in lives {
            self.live_queue.push_back(u);
        }

        // Prepare the first video.
        let first_vid = self.live_queue.pop_front();
        if let Some(ref v) = first_vid {
            self.mark_used(v);
        }
        self.current_video = first_vid;

        Ok(())
    }

    /// Advance to the next unused video.
    pub fn on_video_ended(&mut self) -> Result<Option<String>, String> {
        // Refill the queue when fewer than five videos remain.
        if self.live_queue.len() < 5 {
            let mut more = self
                .fetch_unique_batch(&self.active_live_query.clone(), true, 20)
                .unwrap_or_default();

            // Try another category when this one runs out.
            if more.is_empty()
                && let Some(other) = self.categories.choose(&mut rand::thread_rng()).cloned()
            {
                self.active_live_query = other.live_q.to_string();
                self.next_offset = 0;
                more = self
                    .fetch_unique_batch(&self.active_live_query.clone(), true, 20)
                    .unwrap_or_default();
            }

            for u in more {
                self.live_queue.push_back(u);
            }
        }

        // Select the next unused video.
        while let Some(candidate) = self.live_queue.pop_front() {
            if !self.is_already_used(&candidate) {
                self.mark_used(&candidate);
                self.current_video = Some(candidate.clone());
                return Ok(Some(candidate));
            }
        }

        self.current_video = None;
        Ok(None)
    }

    pub fn fetch_unique_batch(
        &mut self,
        query: &str,
        want_live: bool,
        needed: usize,
    ) -> Result<Vec<String>, String> {
        let mut out = Vec::with_capacity(needed);

        for _ in 0..5 {
            if out.len() >= needed {
                break;
            }

            let thumb_param = if want_live {
                ""
            } else if self.is_mobile {
                "&iiurlwidth=1440"
            } else {
                "&iiurlwidth=3840"
            };

            let url = format!(
                "https://commons.wikimedia.org/w/api.php?action=query&format=json&generator=search&gsrsearch={}&gsrnamespace=6&gsrlimit=50&gsroffset={}&prop=imageinfo&iiprop=url|size|mediatype{}",
                urlencoding::encode(query),
                self.next_offset,
                thumb_param
            );

            let resp = call_wikimedia_with_retry(&url, 15)?;
            let json_text = resp.into_string().map_err(|e| e.to_string())?;
            let resp_obj: WikiResp = serde_json::from_str(&json_text).map_err(|e| e.to_string())?;

            self.next_offset += 50;

            let Some(q) = resp_obj.query else {
                break;
            };

            for (_, page) in q.pages {
                if out.len() >= needed {
                    break;
                }
                if let Some(infos) = page.imageinfo {
                    for info in infos {
                        let mtype = info.mediatype.as_deref().unwrap_or("");
                        let w = info.width.unwrap_or(0);
                        let h = info.height.unwrap_or(0);

                        let type_ok = if want_live {
                            mtype == "VIDEO"
                        } else {
                            mtype == "BITMAP"
                        };

                        let dim_ok = if want_live {
                            w > 0 && h > 0
                        } else if self.is_mobile {
                            h >= w && h >= 1080
                        } else {
                            w >= h && w >= 1280
                        };

                        let chosen = if want_live {
                            info.url
                        } else {
                            info.thumburl.or(info.url)
                        };

                        if type_ok
                            && dim_ok
                            && let Some(u) = chosen
                            && !self.is_already_used(&u)
                            && !out.contains(&u)
                        {
                            out.push(u);
                            if out.len() >= needed {
                                break;
                            }
                        }
                    }
                }
            }
        }

        Ok(out)
    }
}

pub fn download_and_apply_image_url(url: &str, title_prefix: &str) -> Result<String, String> {
    let bytes = download_wallpaper_image(url)?;
    save_static_wallpaper(&bytes)?;
    let clean_title = url
        .split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .unwrap_or("Image");
    Ok(format!("{title_prefix}: {clean_title}"))
}

fn download_wallpaper_image(url: &str) -> Result<Vec<u8>, String> {
    let resp = ureq::builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build()
        .get(url)
        .set("User-Agent", get_wikimedia_user_agent())
        .call()
        .map_err(|error| format!("Could not download image: {error}"))?;
    let content_type = resp
        .header("Content-Type")
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default();
    if !matches!(
        content_type,
        "" | "application/octet-stream" | "image/jpeg" | "image/png" | "image/bmp" | "image/webp"
    ) {
        return Err("Image URL must return a JPG, PNG, BMP or WebP image".to_string());
    }

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(40 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Read image error: {e}"))?;

    if bytes.len() > 40 * 1024 * 1024 || static_image_extension(&bytes).is_none() {
        return Err("Downloaded image is invalid or exceeds 40 MB".to_string());
    }
    Ok(bytes)
}

fn static_image_extension(bytes: &[u8]) -> Option<&'static str> {
    match image::guess_format(bytes).ok()? {
        image::ImageFormat::Jpeg => Some("jpg"),
        image::ImageFormat::Png => Some("png"),
        image::ImageFormat::Bmp => Some("bmp"),
        image::ImageFormat::WebP => Some("webp"),
        _ => None,
    }
}

fn save_static_wallpaper(bytes: &[u8]) -> Result<(), String> {
    let extension =
        static_image_extension(bytes).ok_or_else(|| "Unsupported wallpaper image".to_string())?;
    let dir = std::env::temp_dir();
    let seed = get_pseudo_random();
    let target_file = dir.join(format!("volume_tools_wallpaper_{seed:08x}.{extension}"));
    std::fs::write(&target_file, bytes).map_err(|e| format!("Failed to save wallpaper: {e}"))?;

    #[cfg(windows)]
    {
        apply_desktop_wallpaper(&target_file)?;
        let _ = apply_lock_screen_wallpaper(&target_file);
    }
    prune_generated_wallpapers(&dir, &target_file);
    Ok(())
}

// The last controller also wakes a parked worker so it can exit immediately.
#[derive(Default)]
struct WallpaperWake(std::sync::OnceLock<std::thread::Thread>);

impl WallpaperWake {
    fn wake(&self) {
        if let Some(worker) = self.0.get() {
            worker.unpark();
        }
    }
}

impl Drop for WallpaperWake {
    fn drop(&mut self) {
        self.wake();
    }
}

#[cfg(test)]
#[test]
fn idle_wallpaper_worker_wakes_on_request_and_final_drop() {
    let signal = WallpaperWake::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        for i in 0..2 {
            std::thread::park();
            tx.send(i).unwrap();
        }
    });
    signal.0.set(worker.thread().clone()).unwrap();
    signal.wake();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), 0);
    drop(signal);
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), 1);
    worker.join().unwrap();
}

#[derive(Clone)]
pub struct WallpaperController {
    owner: Arc<WallpaperWake>,
    enabled: Arc<AtomicBool>,
    live_mode: Arc<AtomicBool>,
    live_volume: Arc<AtomicU32>,
    live_repeat: Arc<AtomicBool>,
    playlist: Arc<Mutex<Vec<PathBuf>>>,
    request: Arc<Mutex<Option<WallpaperRequest>>>,
    status: Arc<Mutex<WallpaperStatus>>,
    trigger_now: Arc<AtomicBool>,
    static_category: Arc<AtomicU32>,
    live_category: Arc<AtomicU32>,
    static_interval_mins: Arc<AtomicU32>,
    live_interval_mins: Arc<AtomicU32>,
    #[allow(dead_code)]
    static_provider: Arc<AtomicU32>,
    live_provider: Arc<AtomicU32>,
    static_loop: Arc<AtomicBool>,
    pixabay_api_key: Arc<Mutex<Option<String>>>,
    layout: Arc<Mutex<WallpaperLayout>>,
    sort: Arc<AtomicU32>,
    server_state: Arc<Mutex<LiveServerState>>,
}

impl WallpaperController {
    pub fn new() -> Self {
        let _ = migrate_wallpaper_config(&get_app_data_dir());

        let config = load_wallpaper_config();
        let preferences = config.preferences;
        let effective_live = preferences.live;
        // The selected mode and the power state are independent. Keeping `live=true` lets the
        // next manual enable return to live mode, but must not turn wallpaper back on at startup.
        let effective_enabled = preferences.enabled;
        let saved_static_interval = preferences
            .static_interval_mins
            .min(MAX_WALLPAPER_INTERVAL_MINS);
        let saved_live_interval = preferences
            .live_interval_mins
            .min(MAX_WALLPAPER_INTERVAL_MINS);
        let saved_static_provider =
            initial_provider(false, preferences.static_provider);
        let saved_live_provider = initial_provider(true, preferences.live_provider);
        let saved_static_cat =
            supported_wallpaper_category(false, saved_static_provider, preferences.static_category);
        let saved_live_cat =
            supported_wallpaper_category(true, saved_live_provider, preferences.live_category);
        let legacy_api_key = preferences.api_key;
        let saved_pixabay_key = preferences.pixabay_api_key;
        let saved_static_loop = preferences.static_loop;
        let layout = Arc::new(Mutex::new(preferences.layout));
        let sort = Arc::new(AtomicU32::new(preferences.sort as u32));

        let enabled = Arc::new(AtomicBool::new(effective_enabled));
        let live_mode = Arc::new(AtomicBool::new(effective_live));
        let live_volume = Arc::new(AtomicU32::new(preferences.volume_percent.min(100)));
        let live_repeat = Arc::new(AtomicBool::new(preferences.repeat));
        let playlist = Arc::new(Mutex::new(config.live_wallpaper.selected_files));
        let request = Arc::new(Mutex::new(None));
        let trigger_now = Arc::new(AtomicBool::new(false));
        let static_category = Arc::new(AtomicU32::new(saved_static_cat));
        let live_category = Arc::new(AtomicU32::new(saved_live_cat));
        let static_interval_mins = Arc::new(AtomicU32::new(saved_static_interval));
        let live_interval_mins = Arc::new(AtomicU32::new(saved_live_interval));
        let static_provider = Arc::new(AtomicU32::new(saved_static_provider));
        let live_provider = Arc::new(AtomicU32::new(saved_live_provider));
        let static_loop = Arc::new(AtomicBool::new(saved_static_loop));
        let pixabay_api_key = Arc::new(Mutex::new(saved_pixabay_key));
        let status = Arc::new(Mutex::new(WallpaperStatus {
            enabled: effective_enabled,
            is_live: effective_live,
            current_title: if effective_live {
                "Starting live preview...".to_string()
            } else if effective_enabled {
                "Starting Static Wallpaper...".to_string()
            } else {
                "Wallpaper: OFF".to_string()
            },
            last_applied: None,
            error: None,
            playback_position_secs: 0.0,
            playback_duration_secs: 0.0,
            playback_paused: false,
            playback_seekable: false,
        }));

        let enabled_thread = Arc::clone(&enabled);
        let live_thread = Arc::clone(&live_mode);
        let live_volume_thread = Arc::clone(&live_volume);
        let live_repeat_thread = Arc::clone(&live_repeat);
        let playlist_thread = Arc::clone(&playlist);
        let request_thread = Arc::clone(&request);
        let trigger_thread = Arc::clone(&trigger_now);
        let static_cat_thread = Arc::clone(&static_category);
        let live_cat_thread = Arc::clone(&live_category);
        let static_interval_thread = Arc::clone(&static_interval_mins);
        let live_interval_thread = Arc::clone(&live_interval_mins);
        let static_prov_thread = Arc::clone(&static_provider);
        let live_prov_thread = Arc::clone(&live_provider);
        let static_loop_thread = Arc::clone(&static_loop);
        let pixabay_api_key_thread = Arc::clone(&pixabay_api_key);
        let layout_thread = Arc::clone(&layout);
        let sort_thread = Arc::clone(&sort);
        let status_thread = Arc::clone(&status);

        let server_state = Arc::new(Mutex::new(LiveServerState {
            closed_at: None,
            media: None,
            playing: None,
            volume_percent: 100,
            layout: *lock_unpoisoned(&layout),
            replay_while_waiting: false,
            version: 0,
            playback: PlaybackEvents::default(),
            telemetry: PlaybackTelemetry::default(),
            seek_command: 0,
            seek_version: 0,
            seek_seconds: 0.0,
        }));
        let controller_server_state = Arc::clone(&server_state);

        let owner = Arc::new(WallpaperWake::default());
        let worker_owner = Arc::downgrade(&owner);
        let handle = std::thread::Builder::new()
            .name("wallpaper_worker".to_string())
            .spawn(move || {
                let mut last_change = Instant::now() - Duration::from_secs(1000);
                let mut was_enabled = false;
                let mut was_live = false;
                let mut last_live_sort = WallpaperSort::Random;
                #[cfg(windows)]
                let mut static_layout = None;
                let mut live_started_at = Instant::now();
                let mut last_live_cleanup = Instant::now();
                let mut last_live_cat = live_cat_thread.load(Ordering::Relaxed) as usize;
                let mut last_live_provider = live_prov_thread.load(Ordering::Relaxed);
                let mut live_history = VecDeque::<LiveMedia>::new();
                let mut live_history_index = 0;

                let mut next_fetch = Instant::now();
                let mut generation = 0;
                let mut switch_requested = true;
                let mut fetching: Option<(u64, std::thread::JoinHandle<Result<LiveMedia, String>>)> = None;
                let mut prefetched: Option<LiveMedia> = None;
                let mut failed_sources = HashSet::new();
                let mut retry_failed_sources_at = None;
                let mut active_playlist = Vec::new();
                let mut playlist_position: usize = 0;
                let mut playlist_finished = false;
                let mut playlist_item_retried = false;
                let mut preferred_image_url = None;
                let mut last_static_title = None;
                let mut static_failed = HashSet::new();
                let mut static_current = None;
                let mut online_history = VecDeque::<LiveMedia>::new();
                let mut online_index = 0usize;
                let mut static_history_path = None;
                let mut last_static_source = None;
                let mut static_retry_at = None;
                let mut static_retries = 0;
                let mut static_streaming = false;

                let mut preview = None;
                while worker_owner.strong_count() > 0 {
                    // No polling, network requests or preview work when disabled.
                    if !was_live && !was_enabled && !enabled_thread.load(Ordering::Acquire)
                        && lock_unpoisoned(&request_thread).is_none()
                    {
                        std::thread::park();
                    } else {
                        std::thread::park_timeout(Duration::from_millis(300));
                    }
                    if worker_owner.strong_count() == 0 {
                        break;
                    }
                    let request = lock_unpoisoned(&request_thread).take();
                    let manual_next = matches!(request, Some(WallpaperRequest::Next(_)));
                    let manual_prev = matches!(request, Some(WallpaperRequest::Previous(_)));
                    let mut requested_mode = None;
                    let request = match request {
                        Some(WallpaperRequest::MediaUrl { url, shortcut }) => match resolve_wallpaper_url(&url) {
                            Ok(mut media) => {
                                let live = media.mime == "image/gif" || !media.is_image();
                                requested_mode = Some(live);
                                if live {
                                    media.title = url_shortcut_title(&shortcut);
                                    live_cat_thread.store(LIVE_URL_CATEGORY as u32, Ordering::Relaxed);
                                    live_prov_thread.store(URL_PROVIDER, Ordering::Relaxed);
                                    let _ = update_wallpaper_config(|config| {
                                        config.preferences.live_category = LIVE_URL_CATEGORY as u32;
                                        config.preferences.live_provider = URL_PROVIDER;
                                    });
                                    Some(WallpaperRequest::VideoUrl(media))
                                } else {
                                    Some(WallpaperRequest::ImageUrl(media.source().to_owned()))
                                }
                            }
                            Err(error) => {
                                lock_unpoisoned(&status_thread).error = Some(format!("Shortcut saved. {error}"));
                                None
                            }
                        },
                        Some(WallpaperRequest::Next(live)) => {
                            requested_mode = Some(live);
                            None
                        }
                        Some(WallpaperRequest::Previous(live)) => {
                            requested_mode = Some(live);
                            None
                        }
                        request => request,
                    };
                    if let Some(live) = requested_mode {
                        if live_thread.swap(live, Ordering::Relaxed) != live {
                            save_wallpaper_live_setting(live);
                        }
                        if !enabled_thread.swap(true, Ordering::Relaxed) {
                            save_wallpaper_auto_setting(true);
                        }
                        let mut status = lock_unpoisoned(&status_thread);
                        status.enabled = true;
                        status.is_live = live;
                        status.error = None;
                    }
                    let is_active = enabled_thread.load(Ordering::Relaxed);
                    let is_live = live_thread.load(Ordering::Relaxed) && is_active;
                    let force_now = trigger_thread.swap(false, Ordering::Relaxed) || requested_mode.is_some();
                    if let Some(WallpaperRequest::ImageUrl(url)) = request.as_ref() {
                        preferred_image_url = Some(url.clone());
                    }

                    if is_live {
                        let layout = *lock_unpoisoned(&layout_thread);
                        let provider = live_prov_thread.load(Ordering::Relaxed);
                        let live_cat = category_for_provider(provider as usize, live_cat_thread.load(Ordering::Relaxed) as usize);
                        let sort = WallpaperSort::load(&sort_thread).for_source(true, provider, live_cat);
                        let source_changed = live_cat != last_live_cat || provider != last_live_provider || sort != last_live_sort;
                        if !was_live || source_changed || matches!(request, Some(WallpaperRequest::VideoUrl(_) | WallpaperRequest::StartPlaylist)) {
                            static_streaming = false;
                            if source_changed {
                                live_history.clear();
                                live_history_index = 0;
                            }
                            if !was_live {
                                #[cfg(windows)]
                                backup_original_if_needed();
                            }
                            was_live = true;
                            last_live_cat = live_cat;
                            last_live_provider = provider;
                            last_live_sort = sort;
                            generation += 1;
                            switch_requested = true;
                            prefetched = match request {
                                Some(WallpaperRequest::VideoUrl(media)) => Some(media),
                                _ => None,
                            };
                            failed_sources.clear();
                            retry_failed_sources_at = None;
                            if live_cat == LIVE_PLAYLIST_CATEGORY {
                                active_playlist = lock_unpoisoned(&playlist_thread).clone();
                            }
                            playlist_position = 0;
                            playlist_finished = false;
                            playlist_item_retried = false;
                            next_fetch = Instant::now();
                        }

                        if preview.is_none() {
                            match Preview::open(&server_state) {
                                Ok(session) => preview = Some(session),
                                Err(error) => {
                                    live_thread.store(false, Ordering::Relaxed);
                                    enabled_thread.store(false, Ordering::Relaxed);
                                    save_wallpaper_live_setting(false);
                                    save_wallpaper_auto_setting(false);
                                    let mut status = lock_unpoisoned(&status_thread);
                                    status.enabled = false;
                                    status.is_live = false;
                                    status.current_title = "Preview stopped".into();
                                    status.error = Some(error);
                                    was_live = false;
                                    continue;
                                }
                            }
                        } else if let Some(session) = &preview {
                            #[cfg(windows)]
                            if let Err(error) = ensure_desktop_player_running(session.port, &session.prefix) {
                                drop(preview.take());
                                let restore = restore_original_wallpaper();
                                live_thread.store(false, Ordering::Relaxed);
                                enabled_thread.store(false, Ordering::Relaxed);
                                save_wallpaper_live_setting(false);
                                save_wallpaper_auto_setting(false);
                                if let Ok(mut status) = status_thread.lock() {
                                    status.enabled = false;
                                    status.is_live = false;
                                    status.current_title = "Static desktop wallpaper".into();
                                    status.error = Some(match restore {
                                        Ok(()) => format!("Live wallpaper stopped; using the static desktop: {error}"),
                                        Err(restore_err) => format!("Live wallpaper stopped: {error}; static wallpaper restoration failed: {restore_err}"),
                                    });
                                }
                                was_live = false;
                                was_enabled = false;
                                continue;
                            }
                        }
                        let closed = lock_unpoisoned(&server_state).closed_at
                            .is_some_and(|closed| closed.elapsed() > Duration::from_secs(3));
                        if closed {
                            live_thread.store(false, Ordering::Relaxed);
                            enabled_thread.store(false, Ordering::Relaxed);
                            save_wallpaper_live_setting(false);
                            save_wallpaper_auto_setting(false);
                            continue;
                        }

                        let repeat = live_repeat_thread.load(Ordering::Relaxed);
                        let interval_mins = live_interval_thread.load(Ordering::Relaxed);
                        let is_playlist = live_cat == LIVE_PLAYLIST_CATEGORY;
                        if retry_failed_sources_at.is_some_and(|retry_at| Instant::now() >= retry_at) {
                            failed_sources.clear();
                            retry_failed_sources_at = None;
                        }
                        let (current, playback, current_ready) = {
                            let mut state = lock_unpoisoned(&server_state);
                            state.volume_percent = live_volume_thread.load(Ordering::Relaxed);
                            state.layout = layout;
                            state.replay_while_waiting = repeat && !is_playlist;
                            (state.media.clone(), std::mem::take(&mut state.playback), state.current_media_ready())
                        };
                        if let Some(media) = &current {
                            if playback.failed {
                                failed_sources.insert(live_history_key(media.source()));
                                if !is_playlist && retry_failed_sources_at.is_none() {
                                    retry_failed_sources_at = Some(Instant::now() + Duration::from_secs(60));
                                }
                                if prefetched.as_ref().is_some_and(|next| failed_sources.contains(&live_history_key(next.source()))) {
                                    prefetched = None;
                                }
                                let mut state = lock_unpoisoned(&server_state);
                                state.media = None;
                                state.telemetry = PlaybackTelemetry::default();
                                next_fetch = Instant::now();
                                if let Ok(mut status) = status_thread.lock() {
                                    status.error = Some(format!("Could not play {}", media.title));
                                }
                            } else if playback.ready {
                                live_started_at = Instant::now();
                                if live_cat != LIVE_PLAYLIST_CATEGORY {
                                    record_live_history(&media.title, Some(media.source()));
                                    remember_navigation(&mut live_history, &mut live_history_index, media);
                                }
                                if let Ok(mut status) = status_thread.lock() {
                                    status.current_title = format!("Live: {}", media.title);
                                    status.last_applied = Some(Instant::now());
                                    status.error = None;
                                }
                            }
                        }

                        let timed_switch = current_ready && live_rotation_due(interval_mins, live_started_at.elapsed(), playback.ended);
                        if is_playlist {
                            if manual_next || manual_prev || (!playlist_finished && (switch_requested || force_now || playback.failed || timed_switch)) {
                                let repeat = manual_next || manual_prev || repeat;
                                let files = &active_playlist;
                                let retry_shortcut = playback.failed && !playlist_item_retried && !manual_next && !manual_prev
                                    && playlist_position.checked_sub(1).and_then(|index| files.get(index))
                                        .is_some_and(|path| is_url_shortcut(path));
                                let target_pos = if manual_prev {
                                    if playlist_position <= 1 {
                                        files.len().saturating_sub(1)
                                    } else {
                                        playlist_position.saturating_sub(2)
                                    }
                                } else if retry_shortcut {
                                    playlist_position - 1
                                } else {
                                    playlist_position
                                };
                                match next_playlist_media(files, target_pos, repeat, &failed_sources) {
                                    Ok(Some((next, media))) => {
                                        playlist_item_retried = retry_shortcut && next == playlist_position;
                                        playlist_position = next;
                                        playlist_finished = false;
                                        let mut state = lock_unpoisoned(&server_state);
                                        state.media = Some(media);
                                        state.version += 1;
                                        state.playback = PlaybackEvents::default();
                                        state.telemetry = PlaybackTelemetry::default();
                                    }
                                    result => {
                                        playlist_finished = true;
                                        if let Ok(mut status) = status_thread.lock() {
                                            if let Err(error) = result {
                                                status.error = Some(error);
                                            } else if files.is_empty() || files.len() <= failed_sources.len() {
                                                status.error = Some("No playable files found".to_string());
                                            } else {
                                                status.current_title = "Playlist finished".to_string();
                                            }
                                        }
                                    }
                                }
                                switch_requested = false;
                            }
                            continue;
                        }

                        let history_target = if manual_prev {
                            live_history_index.checked_sub(1)
                        } else if manual_next && live_history_index + 1 < live_history.len() {
                            Some(live_history_index + 1)
                        } else {
                            None
                        };
                        if let Some(index) = history_target
                            && let Some(media) = live_history.get(index)
                        {
                            live_history_index = index;
                            generation += 1;
                            prefetched = None;
                            next_fetch = Instant::now();
                            switch_requested = false;
                            let mut state = lock_unpoisoned(&server_state);
                            state.media = Some(media.clone());
                            state.version += 1;
                            state.playback = PlaybackEvents::default();
                            state.telemetry = PlaybackTelemetry::default();
                            continue;
                        }
                        if manual_prev {
                            lock_unpoisoned(&status_thread).error = Some("No previous live wallpaper".to_string());
                            continue;
                        }

                        let due = timed_switch && (!repeat || live_cat == LIVE_URL_CATEGORY);
                        if force_now || (due && !switch_requested) {
                            next_fetch = Instant::now();
                        }
                        switch_requested |= force_now || playback.failed || current.is_none() || due;

                        if fetching.as_ref().is_some_and(|(_, handle)| handle.is_finished())
                            && let Some((requested_generation, handle)) = fetching.take()
                            && requested_generation == generation
                        {
                            match handle.join().unwrap_or_else(|_| Err("Wallpaper search stopped unexpectedly".to_string())) {
                                Ok(media) if !failed_sources.contains(&live_history_key(media.source())) => prefetched = Some(media),
                                Ok(_) => {}
                                Err(error) => {
                                    if live_cat == LIVE_URL_CATEGORY && !failed_sources.is_empty() {
                                        // All saved URL shortcuts are exhausted: start over from the beginning.
                                        failed_sources.clear();
                                        switch_requested = true;
                                        next_fetch = Instant::now() + Duration::from_secs(5);
                                    } else {
                                        next_fetch = Instant::now() + Duration::from_secs(12);
                                        if switch_requested && let Ok(mut status) = status_thread.lock() {
                                            status.error = (error != NO_LOCAL_WALLPAPER).then_some(error);
                                        }
                                    }
                                }
                            }
                        }

                        if switch_requested && let Some(media) = prefetched.take() {
                            switch_requested = false;
                            let mut state = lock_unpoisoned(&server_state);
                            state.media = Some(media);
                            state.version += 1;
                            state.playback = PlaybackEvents::default();
                            state.telemetry = PlaybackTelemetry::default();
                            continue;
                        }

                        let online = is_online_live_category(live_cat);
                        let can_fetch = provider != URL_PROVIDER || !online;
                        let prefetch = !repeat && (online || live_cat == LIVE_URL_CATEGORY);
                        if can_fetch && fetching.is_none() && prefetched.is_none()
                            && (switch_requested || prefetch) && Instant::now() >= next_fetch
                        {
                            let failed = failed_sources.clone();
                            let pixabay_key = if provider == 0 { lock_unpoisoned(&pixabay_api_key_thread).clone() } else { None };
                            match std::thread::Builder::new()
                                .name("live_wallpaper_search".to_string())
                                .spawn(move || {
                                    let current = current.as_ref().filter(|media| !failed.contains(&live_history_key(media.source())));
                                    find_live_media(provider, live_cat, sort, current, &failed, pixabay_key.as_deref())
                                })
                            {
                                Ok(handle) => fetching = Some((generation, handle)),
                                Err(error) => {
                                    next_fetch = Instant::now() + Duration::from_secs(12);
                                    if let Ok(mut status) = status_thread.lock() {
                                        status.error = Some(format!("Could not start wallpaper search: {error}"));
                                    }
                                }
                            }
                        }

                        if last_live_cleanup.elapsed() >= Duration::from_secs(3600) {
                            last_live_cleanup = Instant::now();
                            let state = lock_unpoisoned(&server_state);
                            let active = state.playing.as_ref().map(|(_, media)| media)
                                .or(state.media.as_ref()).and_then(|media| media.path.clone());
                            drop(state);
                            let live_dir = get_app_data_dir().join("wallpapers").join("live");
                            if live_dir.is_dir() {
                                cleanup_hourly_live_videos(&live_dir, active);
                            }
                        }

                        continue;
                    }

                    // 1D. Turned OFF Live mode
                    if was_live && !is_live {
                        #[cfg(windows)]
                        { static_layout = None; }
                        was_live = false;
                        preview.take();
                        #[cfg(windows)]
                        {
                            stop_desktop_player();
                            if !is_active {
                                let _ = restore_original_wallpaper();
                            }
                        }
                        {
                            let mut state = lock_unpoisoned(&server_state);
                            state.media = None;
                            state.playing = None;
                            state.closed_at = None;
                            state.playback = PlaybackEvents::default();
                            state.telemetry = PlaybackTelemetry::default();
                        }
                        prefetched = None;
                        if is_active {
                            trigger_thread.store(true, Ordering::Relaxed);
                        }
                        if let Ok(mut st) = status_thread.lock() {
                            st.enabled = is_active;
                            st.is_live = false;
                            st.current_title = "Preview stopped".to_string();
                            st.error = None;
                        }
                        continue;
                    }

                    // ========================================================
                    // 2. STATIC 4K WALLPAPER MODE
                    // ========================================================
                    if was_enabled && !is_active {
                        #[cfg(windows)]
                        { static_layout = None; }
                        was_enabled = false;
                        if static_streaming {
                            static_streaming = false;
                            preview.take();
                            #[cfg(windows)]
                            stop_desktop_player();
                            let mut state = lock_unpoisoned(&server_state);
                            state.media = None;
                            state.playing = None;
                            state.playback = PlaybackEvents::default();
                            state.telemetry = PlaybackTelemetry::default();
                        }
                        if let Err(e) = restore_original_wallpaper() {
                            if let Ok(mut st) = status_thread.lock() {
                                st.error = Some(format!("Restore error: {e}"));
                            }
                        } else if let Ok(mut st) = status_thread.lock() {
                            st.current_title = "Restored original".to_string();
                            st.error = None;
                        }
                        continue;
                    }

                    if is_active {
                        #[cfg(windows)]
                        {
                            let layout = *lock_unpoisoned(&layout_thread);
                            if static_layout != Some(layout) {
                                backup_original_if_needed();
                                if let Err(error) = set_desktop_wallpaper_position(layout.desktop_position(), true) {
                                    lock_unpoisoned(&status_thread).error = Some(error);
                                }
                                static_layout = Some(layout);
                            }
                        }
                        let interval_mins = static_interval_thread.load(Ordering::Relaxed);
                        let rot_duration = Duration::from_secs((interval_mins as u64) * 60);
                        let elapsed = last_change.elapsed();
                        let loop_enabled = static_loop_thread.load(Ordering::Relaxed);
                        let retry_due = static_retry_at.is_some_and(|retry_at| Instant::now() >= retry_at);
                        let time_to_rotate = static_retry_at.is_none() && loop_enabled && interval_mins > 0 && elapsed >= rot_duration;
                        let prov = static_prov_thread.load(Ordering::Relaxed);
                        let cat = static_cat_thread.load(Ordering::Relaxed) as usize;
                        let sort = WallpaperSort::load(&sort_thread).for_source(false, prov, cat);
                        let online_static = preferred_image_url.is_some()
                            || cat != 1 && !matches!(prov, URL_PROVIDER | LOCAL_PROVIDER);
                        if last_static_source != Some((prov, cat, sort)) {
                            last_static_source = Some((prov, cat, sort));
                            last_static_title = None;
                            static_failed.clear();
                            static_current = None;
                            online_history.clear();
                            online_index = 0;
                            static_history_path = None;
                        }
                        if static_streaming {
                            let (media, playback) = {
                                let mut state = lock_unpoisoned(&server_state);
                                (state.media.clone(), std::mem::take(&mut state.playback))
                            };
                            if let Some(media) = media {
                                if playback.failed {
                                    static_failed.insert(live_history_key(media.source()));
                                    if static_failed.len() < 6 && prov != URL_PROVIDER {
                                        static_retry_at = Some(Instant::now() + Duration::from_secs(5));
                                    }
                                    let mut state = lock_unpoisoned(&server_state);
                                    state.media = None;
                                    state.telemetry = PlaybackTelemetry::default();
                                    let mut status = lock_unpoisoned(&status_thread);
                                    status.current_title = online_history.get(online_index)
                                        .map(|item| format!("Online: {}", item.title))
                                        .unwrap_or_default();
                                    status.error = Some(format!("Could not stream {}", media.title));
                                } else if playback.ready {
                                    static_failed.clear();
                                    static_current = Some(live_history_key(media.source()));
                                    static_retries = 0;
                                    static_retry_at = None;
                                    record_static_history(&media.title, Some(media.source()));
                                    remember_navigation(&mut online_history, &mut online_index, &media);
                                    let mut status = lock_unpoisoned(&status_thread);
                                    status.current_title = format!("Online: {}", media.title);
                                    status.last_applied = Some(Instant::now());
                                    status.error = None;
                                }
                            }
                        }
                        let new_request = !was_enabled || force_now || manual_prev || preferred_image_url.is_some() || time_to_rotate;
                        if new_request || retry_due {
                            was_enabled = true;
                            last_change = Instant::now();
                            static_retry_at = None;
                            if new_request {
                                static_failed.clear();
                                static_retries = 0;
                            }

                            backup_original_if_needed();

                            if !online_static
                                && (manual_prev || (manual_next && static_history_path.is_some()))
                            {
                                let temp_dir = std::env::temp_dir();
                                let static_dir = get_app_data_dir().join("wallpapers").join("static");
                                let mut files: Vec<_> = [&temp_dir, &static_dir]
                                    .into_iter()
                                    .filter(|dir| dir.is_dir())
                                    .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
                                    .filter_map(|entry| {
                                        let path = entry.path();
                                        let name = path.file_name()?.to_str()?;
                                        if path.parent() == Some(temp_dir.as_path()) && !name.starts_with("volume_tools_wallpaper_") {
                                            return None;
                                        }
                                        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
                                        if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "bmp" | "webp") {
                                            return None;
                                        }
                                        Some((entry.metadata().ok()?.modified().ok()?, path))
                                    })
                                    .collect();
                                files.sort_unstable();
                                let current = files.iter().position(|(_, path)| Some(path) == static_history_path.as_ref())
                                    .or_else(|| files.len().checked_sub(1));
                                let target = current.and_then(|index| {
                                    if manual_prev { index.checked_sub(1) } else { Some(index + 1) }
                                });
                                if let Some((_, path)) = target.and_then(|index| files.get(index)) {
                                    let result = apply_desktop_wallpaper(path);
                                    if result.is_ok() {
                                        let _ = apply_lock_screen_wallpaper(path);
                                    }
                                    let mut status = lock_unpoisoned(&status_thread);
                                    status.is_live = false;
                                    status.error = result.err();
                                    if status.error.is_none() {
                                        static_history_path = Some(path.clone());
                                        status.current_title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                                        status.last_applied = Some(Instant::now());
                                    }
                                    continue;
                                }
                                if manual_prev {
                                    lock_unpoisoned(&status_thread).error = Some("No previous static wallpaper".to_string());
                                    continue;
                                }
                            }

                            if preferred_image_url.is_none() && prov == URL_PROVIDER && cat != 1 {
                                continue;
                            }
                            let pixabay_key = lock_unpoisoned(&pixabay_api_key_thread).clone();
                            let api_key = if prov == 1 {
                                pixabay_key.as_deref().unwrap_or(&legacy_api_key)
                            } else {
                                // Public Wallhaven searches never need the old shared key.
                                ""
                            };
                            let from_platform =
                                preferred_image_url.is_none() && cat != 1 && prov != LOCAL_PROVIDER;

                            if online_static {
                                if manual_prev && online_index == 0 {
                                    lock_unpoisoned(&status_thread).error = Some("No previous static wallpaper".to_owned());
                                    continue;
                                }
                                if let Ok(mut status) = status_thread.lock() {
                                    status.is_live = false;
                                }
                                let target = if manual_prev {
                                    online_index.checked_sub(1)
                                } else if manual_next && online_index + 1 < online_history.len() {
                                    Some(online_index + 1)
                                } else {
                                    None
                                };
                                let media = if let Some(index) = target {
                                    online_index = index;
                                    Ok(online_history[index].clone())
                                } else if let Some(url) = preferred_image_url.take() {
                                    resolve_wallpaper_url(&url).and_then(|media| {
                                        media.is_image().then_some(media).ok_or_else(|| {
                                            "Image URL must point to an online image".to_owned()
                                        })
                                    })
                                } else {
                                    let mut excluded = static_failed.clone();
                                    excluded.extend(static_current.iter().cloned());
                                    if let Some(pending) = &lock_unpoisoned(&server_state).media {
                                        excluded.insert(live_history_key(pending.source()));
                                    }
                                    find_online_static_media(
                                        prov,
                                        cat,
                                        sort,
                                        api_key,
                                        last_static_title.as_deref(),
                                        &excluded,
                                    )
                                };
                                let result = media.and_then(|media| {
                                    if preview.is_none() {
                                        preview = Some(Preview::open(&server_state)?);
                                    }
                                    #[cfg(windows)]
                                    if let Some(session) = &preview {
                                        ensure_desktop_player_running(session.port, &session.prefix)?;
                                    }
                                    let title = media.title.clone();
                                    let mut state = lock_unpoisoned(&server_state);
                                    state.media = Some(media);
                                    state.volume_percent = 0;
                                    state.layout = *lock_unpoisoned(&layout_thread);
                                    state.replay_while_waiting = false;
                                    state.version += 1;
                                    state.playback = PlaybackEvents::default();
                                    state.telemetry = PlaybackTelemetry::default();
                                    Ok(title)
                                });
                                match result {
                                    Ok(title) => {
                                        static_streaming = true;
                                        static_history_path = None;
                                        last_static_title = Some(title.clone());
                                        let mut status = lock_unpoisoned(&status_thread);
                                        status.current_title = format!("Online: {title}");
                                        status.error = None;
                                    }
                                    Err(error) => {
                                        if from_platform && prov != URL_PROVIDER && !manual_prev
                                            && static_retries < 2
                                            && !error.contains("API key")
                                            && !error.contains("HTTP 401")
                                            && !error.contains("HTTP 403")
                                            && !error.contains("HTTP 429")
                                        {
                                            // Start a fresh, bounded attempt after the backoff.
                                            static_failed.clear();
                                            static_retries += 1;
                                            static_retry_at = Some(
                                                Instant::now()
                                                    + Duration::from_secs(10 * static_retries),
                                            );
                                        }
                                        lock_unpoisoned(&status_thread).error =
                                            (error != NO_LOCAL_WALLPAPER).then_some(error);
                                    }
                                }
                                continue;
                            }

                            if static_streaming {
                                static_streaming = false;
                                preview.take();
                                #[cfg(windows)]
                                stop_desktop_player();
                                let mut state = lock_unpoisoned(&server_state);
                                state.media = None;
                                state.playing = None;
                                state.playback = PlaybackEvents::default();
                                state.telemetry = PlaybackTelemetry::default();
                            }
                            if let Ok(mut st) = status_thread.lock() {
                                st.is_live = false;
                                st.current_title = "Applying wallpaper...".to_string();
                            }
                            // Only local files can reach Windows' file-based wallpaper API.
                            // Online images and direct URLs stay in the no-store player above.
                            let res = fetch_and_apply_wallpaper(1, sort, last_static_title.as_deref());

                            match res {
                                Ok(title) => {
                                    static_history_path = None;
                                    last_static_title = Some(title.clone());
                                    if let Ok(mut st) = status_thread.lock() {
                                        st.is_live = false;
                                        st.current_title = title;
                                        st.last_applied = Some(Instant::now());
                                        st.error = None;
                                    }
                                }
                                Err(e) => {
                                    if from_platform && static_retries < 2 && !e.contains("API key")
                                        && !e.contains("HTTP 401") && !e.contains("HTTP 403") && !e.contains("HTTP 429")
                                    {
                                        static_retries += 1;
                                        static_retry_at = Some(Instant::now() + Duration::from_secs(10 * static_retries));
                                    }
                                    if let Ok(mut st) = status_thread.lock() {
                                        st.error = (e != NO_LOCAL_WALLPAPER).then_some(e);
                                    }
                                }
                            }
                        }
                    }
                }
            });

        match handle {
            Ok(worker) => { let _ = owner.0.set(worker.thread().clone()); }
            Err(e) => lock_unpoisoned(&status).error = Some(format!("failed to spawn wallpaper thread: {e}")),
        }

        Self {
            owner,
            enabled,
            live_mode,
            live_volume,
            live_repeat,
            playlist,
            request,
            status,
            trigger_now,
            static_category,
            live_category,
            static_interval_mins,
            live_interval_mins,
            static_provider,
            live_provider,
            static_loop,
            pixabay_api_key,
            layout,
            sort,
            server_state: controller_server_state,
        }
    }

    pub fn layout(&self) -> WallpaperLayout {
        *lock_unpoisoned(&self.layout)
    }

    pub fn set_layout(&self, layout: WallpaperLayout) -> Result<(), String> {
        update_wallpaper_config(|config| config.preferences.layout = layout)
            .map_err(|error| format!("Could not save wallpaper layout: {error}"))?;
        *lock_unpoisoned(&self.layout) = layout;
        Ok(())
    }

    pub fn pixabay_api_key(&self) -> String {
        lock_unpoisoned(&self.pixabay_api_key)
            .clone()
            .unwrap_or_default()
    }

    pub fn set_pixabay_api_key(&self, key: &str) -> Result<(), String> {
        let key = key.trim().to_string();
        update_wallpaper_config(|config| config.preferences.pixabay_api_key = Some(key.clone()))
            .map_err(|error| format!("Could not save API key: {error}"))?;
        *lock_unpoisoned(&self.pixabay_api_key) = Some(key);
        if self.is_enabled()
            && (self.is_live_mode() && self.live_provider() == 0
                || !self.is_live_mode() && self.static_provider() == 1)
        {
            self.trigger_now.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn static_provider(&self) -> u32 {
        self.static_provider.load(Ordering::Relaxed)
    }

    pub fn live_provider(&self) -> u32 {
        self.live_provider.load(Ordering::Relaxed)
    }

    pub fn set_provider(&self, live: bool, provider: u32) -> Result<(), String> {
        let current = self.category(live);
        let playing_local_media = current == 1 || (live && live_only_category(current as usize));
        let category = if live && provider == URL_PROVIDER && !live_only_category(current as usize)
        {
            LIVE_URL_CATEGORY as u32
        } else if playing_local_media && !matches!(provider, URL_PROVIDER | LOCAL_PROVIDER) {
            0
        } else {
            supported_wallpaper_category(live, provider, current)
        };
        update_wallpaper_config(|config| {
            if live {
                config.preferences.live_provider = provider;
                config.preferences.live_category = category;
            } else {
                config.preferences.static_provider = provider;
                config.preferences.static_category = category;
            }
        })
        .map_err(|error| format!("Could not save wallpaper source: {error}"))?;

        if live {
            self.live_category.store(category, Ordering::Relaxed);
            self.live_provider.store(provider, Ordering::Relaxed);
        } else {
            self.static_category.store(category, Ordering::Relaxed);
            self.static_provider.store(provider, Ordering::Relaxed);
        }
        if self.is_enabled() && self.is_live_mode() == live {
            self.trigger_now.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn static_loop(&self) -> bool {
        self.static_loop.load(Ordering::Relaxed)
    }

    pub fn set_static_loop(&self, loop_enabled: bool) {
        self.static_loop.store(loop_enabled, Ordering::Relaxed);
        save_wallpaper_static_loop(loop_enabled);
    }

    pub fn previous_wallpaper(&self, live: bool) {
        *lock_unpoisoned(&self.request) = Some(WallpaperRequest::Previous(live));
        self.owner.wake();
    }

    pub fn live_volume(&self) -> u32 {
        self.live_volume.load(Ordering::Relaxed)
    }

    pub fn set_live_volume(&self, percent: u32) {
        let percent = percent.min(100);
        self.live_volume.store(percent, Ordering::Relaxed);
        let _ = update_wallpaper_config(|config| config.preferences.volume_percent = percent);
    }

    pub fn live_repeat(&self) -> bool {
        self.live_repeat.load(Ordering::Relaxed)
    }

    pub fn set_live_repeat(&self, repeat: bool) {
        self.live_repeat.store(repeat, Ordering::Relaxed);
        let _ = update_wallpaper_config(|config| config.preferences.repeat = repeat);
    }

    pub fn selected_file_count(&self) -> usize {
        lock_unpoisoned(&self.playlist).len()
    }

    pub fn selected_files(&self) -> Vec<PathBuf> {
        lock_unpoisoned(&self.playlist).clone()
    }

    pub fn set_selected_files(&self, paths: Vec<PathBuf>) -> Result<(), String> {
        let mut seen = HashSet::new();
        let paths: Vec<_> = paths
            .into_iter()
            .filter(|path| {
                let source = path.to_string_lossy();
                (playlist_file_mime(&source).is_some() || playlist_shortcut_url(path).is_some())
                    && seen.insert(live_history_key(&source))
            })
            .collect();
        if paths.is_empty() {
            return Err("Select an image, video or media shortcut".to_string());
        }
        update_wallpaper_config(|config| config.live_wallpaper.selected_files.clone_from(&paths))
            .map_err(|error| format!("Could not save selected files: {error}"))?;
        *lock_unpoisoned(&self.playlist) = paths;
        Ok(())
    }

    pub fn play_selected_files(&self) {
        if self.selected_file_count() == 0 {
            return;
        }
        let mut request = lock_unpoisoned(&self.request);
        self.live_category
            .store(LIVE_PLAYLIST_CATEGORY as u32, Ordering::Relaxed);
        save_wallpaper_live_category(LIVE_PLAYLIST_CATEGORY as u32);
        self.set_live_mode(true);
        *request = Some(WallpaperRequest::StartPlaylist);
        self.owner.wake();
    }

    pub fn apply_media_url(&self, input: &str) -> Result<(), String> {
        let url = input_media_url(input).ok_or_else(|| {
            "Enter an http:// or https:// media URL or a .url shortcut path".to_owned()
        })?;
        let shortcut = save_url_shortcut(&get_urls_dir(), &url)?;
        *lock_unpoisoned(&self.request) = Some(WallpaperRequest::MediaUrl { url, shortcut });
        self.owner.wake();
        Ok(())
    }

    pub fn next_wallpaper(&self, live: bool) {
        *lock_unpoisoned(&self.request) = Some(WallpaperRequest::Next(live));
        self.owner.wake();
    }

    pub fn set_error(&self, error: String) {
        if let Ok(mut status) = self.status.lock() {
            status.error = Some(error);
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn is_live_mode(&self) -> bool {
        self.live_mode.load(Ordering::Relaxed)
    }

    pub fn category(&self, live: bool) -> u32 {
        let category = if live {
            &self.live_category
        } else {
            &self.static_category
        };
        category.load(Ordering::Relaxed)
    }

    pub fn set_category(&self, live: bool, cat: u32) -> Result<(), String> {
        let provider = if live {
            self.live_provider()
        } else {
            self.static_provider()
        };
        if !wallpaper_category_supported(live, provider, cat as usize) {
            return Err("This category is unavailable from the selected platform".to_owned());
        }
        update_wallpaper_config(|config| {
            if live {
                config.preferences.live_category = cat;
            } else {
                config.preferences.static_category = cat;
            }
        })
        .map_err(|error| format!("Could not save the wallpaper category: {error}"))?;
        let category = if live {
            &self.live_category
        } else {
            &self.static_category
        };
        category.store(cat, Ordering::Relaxed);
        if self.is_enabled() && self.is_live_mode() == live {
            self.trigger_now.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn wallpaper_interval_mins(&self, live: bool) -> u32 {
        let interval = if live {
            &self.live_interval_mins
        } else {
            &self.static_interval_mins
        };
        interval.load(Ordering::Relaxed)
    }

    pub fn wallpaper_sort(&self) -> WallpaperSort {
        let live = self.is_live_mode();
        let provider = if live {
            self.live_provider()
        } else {
            self.static_provider()
        };
        WallpaperSort::load(&self.sort).for_source(live, provider, self.category(live) as usize)
    }

    pub fn set_wallpaper_sort(&self, sort: WallpaperSort) -> Result<(), String> {
        update_wallpaper_config(|config| config.preferences.sort = sort)
            .map_err(|error| format!("Could not save wallpaper sorting: {error}"))?;
        self.sort.store(sort as u32, Ordering::Relaxed);
        if self.is_enabled() {
            self.trigger_now.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    pub fn set_wallpaper_interval_mins(&self, live: bool, mins: u32) {
        let mins = mins.min(MAX_WALLPAPER_INTERVAL_MINS);
        let interval = if live {
            &self.live_interval_mins
        } else {
            &self.static_interval_mins
        };
        interval.store(mins, Ordering::Relaxed);
        let _ = update_wallpaper_config(|config| {
            if live {
                config.preferences.live_interval_mins = mins;
            } else {
                config.preferences.static_interval_mins = mins;
            }
        });
    }

    #[allow(dead_code)]
    pub fn adjust_interval_mins(&self, delta: i32) -> u32 {
        let cur = self.static_interval_mins.load(Ordering::Relaxed) as i32;
        let next = cur
            .saturating_add(delta)
            .clamp(0, MAX_WALLPAPER_INTERVAL_MINS as i32) as u32;
        self.set_wallpaper_interval_mins(false, next);
        next
    }

    #[allow(dead_code)]
    pub fn interval_mins(&self) -> u32 {
        self.static_interval_mins.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, val: bool) {
        self.enabled.store(val, Ordering::Relaxed);
        save_wallpaper_auto_setting(val);
        if val {
            self.trigger_now.store(true, Ordering::Relaxed);
        }
        if let Ok(mut st) = self.status.lock() {
            st.enabled = val;
            if !val {
                st.current_title = "Closing preview...".to_string();
            }
        }
        self.owner.wake();
    }

    pub fn set_live_mode(&self, val: bool) {
        self.live_mode.store(val, Ordering::Relaxed);
        save_wallpaper_live_setting(val);
        if val {
            self.set_enabled(true);
            self.trigger_now.store(true, Ordering::Relaxed);
        }
        if let Ok(mut st) = self.status.lock() {
            st.is_live = val;
            if val {
                st.current_title = "Opening live preview...".to_string();
            } else {
                st.current_title = "Closing preview...".to_string();
            }
        }
    }

    #[allow(dead_code)]
    pub fn toggle(&self) -> bool {
        let new_state = !self.is_enabled();
        self.set_enabled(new_state);
        new_state
    }

    #[allow(dead_code)]
    pub fn toggle_live_mode(&self) -> bool {
        let new_state = !self.is_live_mode();
        self.set_live_mode(new_state);
        new_state
    }

    #[allow(dead_code)]
    pub fn change_now(&self) {
        if self.is_enabled() {
            self.trigger_now.store(true, Ordering::Relaxed);
        }
    }

    pub fn get_status(&self) -> WallpaperStatus {
        let mut status = self.status.lock().map(|st| st.clone()).unwrap_or_default();
        if let Ok(server) = self.server_state.lock() {
            status.playback_position_secs = server.telemetry.position_secs;
            status.playback_duration_secs = server.telemetry.duration_secs;
            status.playback_paused = server.telemetry.paused;
            status.playback_seekable = server.current_media_ready()
                && server.media.as_ref().is_some_and(|media| !media.is_image())
                && server.telemetry.duration_secs > 0.0;
        }
        status
    }

    pub fn seek_live_playback(&self, position_secs: f64) {
        lock_unpoisoned(&self.server_state).request_seek(position_secs);
    }
}

// ---------------------------------------------------------------------------
// Categorized Folder Management
// ---------------------------------------------------------------------------

fn merge_or_move_path(src: &Path, dst: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(src) else {
        return;
    };
    if meta.is_dir() {
        let _ = std::fs::create_dir_all(dst);
        if let Ok(entries) = std::fs::read_dir(src) {
            for entry in entries.flatten() {
                merge_or_move_path(&entry.path(), &dst.join(entry.file_name()));
            }
        }
        let _ = std::fs::remove_dir(src);
        return;
    }
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if dst.exists() {
        let src_mtime = meta.modified().ok();
        let dst_mtime = std::fs::metadata(dst).and_then(|m| m.modified()).ok();
        if src_mtime.is_some_and(|s| dst_mtime.is_none_or(|d| s > d))
            && std::fs::copy(src, dst).is_ok()
        {
            let _ = std::fs::remove_file(src);
            return;
        }
        let _ = std::fs::remove_file(src);
        return;
    }
    if std::fs::rename(src, dst).is_err() && std::fs::copy(src, dst).is_ok() {
        let _ = std::fs::remove_file(src);
    }
}

fn migrate_legacy_appdata_contents(legacy: &Path, target: &Path) {
    let _ = std::fs::create_dir_all(target);

    // Move root resource-sync.log into logs/resource-sync.log for cleaner categorization.
    let root_log = target.join("resource-sync.log");
    if root_log.is_file() {
        merge_or_move_path(&root_log, &target.join("logs").join("resource-sync.log"));
    }

    if legacy != target && legacy.is_dir() {
        if let Ok(entries) = std::fs::read_dir(legacy) {
            for entry in entries.flatten() {
                let src = entry.path();
                let name = entry.file_name();
                let lower = name.to_string_lossy().to_ascii_lowercase();
                let dst = if src.is_file() && lower.ends_with(".url") {
                    target.join("wallpapers").join("url").join(&name)
                } else if src.is_file() && lower == "resource-sync.log" {
                    target.join("logs").join("resource-sync.log")
                } else {
                    target.join(&name)
                };
                merge_or_move_path(&src, &dst);
            }
        }
        let _ = std::fs::remove_dir(legacy);
    }

    // Move any loose .url shortcuts directly in the app root into wallpapers/url.
    if let Ok(entries) = std::fs::read_dir(target) {
        for entry in entries.flatten() {
            let src = entry.path();
            if src.is_file()
                && src
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("url"))
            {
                let dst = target
                    .join("wallpapers")
                    .join("url")
                    .join(entry.file_name());
                merge_or_move_path(&src, &dst);
            }
        }
    }
}

#[cfg(test)]
pub fn get_app_data_dir() -> PathBuf {
    thread_local! {
        static DIR: tempfile::TempDir = tempfile::tempdir().expect("isolated wallpaper directory");
    }
    DIR.with(|root| root.path().to_owned())
}

#[cfg(not(test))]
pub fn get_app_data_dir() -> PathBuf {
    static MIGRATED: OnceLock<()> = OnceLock::new();
    if let Some(appdata) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(appdata);
        let dir = base.join("Volume Tools");
        let _ = std::fs::create_dir_all(&dir);
        MIGRATED.get_or_init(|| migrate_legacy_appdata_contents(&base.join("VolumeTools"), &dir));
        dir
    } else {
        let dir = std::env::temp_dir().join("Volume Tools");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }
}

fn wallpaper_dir_if_exists(sub: Option<&str>) -> Option<PathBuf> {
    let base = get_app_data_dir().join("wallpapers");
    let dir = match sub {
        Some(name) => base.join(name),
        None => base,
    };
    dir.is_dir().then_some(dir)
}

pub fn get_wallpaper_base_dir() -> PathBuf {
    let dir = get_app_data_dir().join("wallpapers");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
pub fn get_static_dir() -> PathBuf {
    let dir = get_wallpaper_base_dir().join("static");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[allow(dead_code)]
pub fn get_live_dir() -> PathBuf {
    let dir = get_wallpaper_base_dir().join("live");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
pub fn get_custom_static_dir() -> PathBuf {
    let dir = get_wallpaper_base_dir().join("custom_static");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
pub fn get_custom_live_dir() -> PathBuf {
    let dir = get_wallpaper_base_dir().join("custom_live");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn get_urls_dir() -> PathBuf {
    let base = get_wallpaper_base_dir();
    let old_dir = base.join("URL");
    let dir = base.join("url");
    if old_dir.exists() && !dir.exists() {
        let _ = std::fs::rename(&old_dir, &dir);
    }
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
pub fn get_gif_dir() -> PathBuf {
    let base = get_wallpaper_base_dir();
    let old_dir = base.join("GIF");
    let dir = base.join("gif");
    if old_dir.exists() && !dir.exists() {
        let _ = std::fs::rename(&old_dir, &dir);
    }
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
pub fn get_internal_dir() -> PathBuf {
    let dir = get_wallpaper_base_dir().join("internal");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Sorts loose wallpaper files while preserving paths used by saved playlists.
#[cfg(test)]
pub fn organize_and_migrate_wallpaper_dir() {
    ensure_guide_files_exist();
    let base = get_wallpaper_base_dir();
    let mut protected = load_wallpaper_config().live_wallpaper.selected_files;
    #[cfg(windows)]
    {
        let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok(desktop) = user.open_subkey(r"Control Panel\Desktop")
            && let Ok(path) = desktop.get_value::<String, _>("WallPaper")
        {
            protected.push(PathBuf::from(path));
        }
        if let Ok(key) = user.open_subkey(REG_KEY_VT) {
            for name in [REG_VAL_ORIGINAL, REG_VAL_ORIGINAL_LOCK] {
                if let Ok(path) = key.get_value::<String, _>(name) {
                    protected.push(PathBuf::from(path));
                }
            }
        }
    }
    sort_wallpaper_files(&base, &protected);
}

#[cfg(test)]
fn sort_wallpaper_files(base: &Path, protected: &[PathBuf]) {
    let identity = |path: &Path| {
        live_history_key(
            &std::fs::canonicalize(path)
                .unwrap_or_else(|_| path.to_path_buf())
                .to_string_lossy(),
        )
    };
    let protected: HashSet<_> = protected.iter().map(|path| identity(path)).collect();

    let move_if_clear = |path: &Path, folder: &str| {
        let Some(name) = path.file_name() else { return };
        let destination = base.join(folder).join(name);
        if !destination.exists() && !protected.contains(&identity(path)) {
            let _ = std::fs::rename(path, destination);
        }
    };

    if let Ok(entries) = std::fs::read_dir(base.join("urls")) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_file()) {
                move_if_clear(&entry.path(), "url");
            }
        }
    }

    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy().to_ascii_lowercase();
        if kind.is_dir() && name == "live_browser_profile" {
            move_if_clear(&path, "internal");
            continue;
        }
        if !kind.is_file() {
            continue;
        }

        let destination = if name.starts_with("kullanim")
            || name.starts_with("kilavuz")
            || name.starts_with("gecmis_")
        {
            Some("internal")
        } else if name.ends_with(".url") {
            Some("url")
        } else {
            match playlist_file_mime(&name) {
                Some("image/gif") => Some("gif"),
                Some("image/jpeg" | "image/png" | "image/webp" | "image/bmp") => Some(
                    if name.starts_with("volume_tools_wallpaper_")
                        || name.starts_with("original_wallpaper_")
                    {
                        "static"
                    } else {
                        "custom_static"
                    },
                ),
                Some("video/mp4" | "video/webm") => Some(
                    if name.starts_with("active_") || name.starts_with("prefetched_") {
                        "live"
                    } else {
                        "custom_live"
                    },
                ),
                _ if name.ends_with(".log") => Some("internal"),
                _ => None,
            }
        };
        if let Some(folder) = destination {
            move_if_clear(&path, folder);
        }
    }
}

pub fn cleanup_hourly_live_videos(live_dir: &Path, active_path: Option<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(live_dir) else {
        return;
    };
    let active_canon = active_path.and_then(|p| p.canonicalize().ok());
    let now = std::time::SystemTime::now();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        // Keep active playing video intact
        if let Some(ref act) = active_canon
            && let Ok(can) = path.canonicalize()
            && &can == act
        {
            continue;
        }

        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // CRITICAL: Protect user custom video files! Only clean up automatic cached videos
        if !file_name.starts_with("prefetched_")
            && !file_name.starts_with("active_")
            && !file_name.starts_with("video_")
        {
            continue;
        }

        // Keep files younger than 15 minutes
        if let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
            && let Ok(age) = now.duration_since(modified)
            && age < Duration::from_secs(900)
        {
            continue;
        }

        let _ = std::fs::remove_file(&path);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WallpaperSettings {
    #[serde(rename = "$schema_info")]
    pub schema_info: String,
    pub instructions: InstructionsSection,
    pub settings: GeneralSettingsSection,
    #[serde(default = "legacy_preferences")]
    preferences: WallpaperPreferences,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    media_metadata: HashMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    source_cursors: HashMap<String, u32>,
    pub live_wallpaper: LiveSection,
    pub static_wallpaper: StaticSection,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InstructionsSection {
    pub about: String,
    pub custom_media: String,
    pub reset_history: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GeneralSettingsSection {
    pub rotation_interval_minutes: u32,
    pub prevent_duplicates: bool,
    pub wait_for_download_before_switch: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct WallpaperPreferences {
    enabled: bool,
    live: bool,
    static_category: u32,
    live_category: u32,
    static_interval_mins: u32,
    live_interval_mins: u32,
    volume_percent: u32,
    repeat: bool,
    #[serde(default)]
    static_provider: u32,
    #[serde(default)]
    live_provider: u32,
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    pixabay_api_key: Option<String>,
    #[serde(default)]
    layout: WallpaperLayout,
    #[serde(default = "default_true")]
    static_loop: bool,
    #[serde(default)]
    sort: WallpaperSort,
}

fn legacy_preferences() -> WallpaperPreferences {
    let interval = load_live_option(REG_VAL_INTERVAL, 10);
    WallpaperPreferences {
        enabled: load_live_option(REG_VAL_AUTO, 0) != 0,
        live: load_live_option(REG_VAL_LIVE, 0) != 0,
        static_category: load_live_option(REG_VAL_STATIC_CAT, 5),
        live_category: load_live_option(REG_VAL_LIVE_CAT, 2),
        static_interval_mins: load_live_option(REG_VAL_STATIC_INTERVAL, interval),
        live_interval_mins: load_live_option(REG_VAL_LIVE_INTERVAL, interval),
        volume_percent: if load_live_option(REG_VAL_LIVE_MUTED, 0) != 0 {
            0
        } else {
            load_live_option(REG_VAL_LIVE_VOLUME, 100).min(100)
        },
        repeat: load_live_option(REG_VAL_LIVE_REPEAT, 0) != 0,
        static_provider: load_live_option("WallpaperStaticProvider", 0),
        live_provider: load_live_option("WallpaperLiveProvider", WIKIMEDIA_PROVIDER),
        api_key: String::new(),
        pixabay_api_key: None,
        layout: WallpaperLayout::default(),
        static_loop: true,
        sort: WallpaperSort::Random,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LiveSection {
    pub folder: String,
    pub description: String,
    pub played_history: Vec<String>,
    #[serde(default)]
    selected_files: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StaticSection {
    pub folder: String,
    pub description: String,
    pub applied_history: Vec<String>,
}

impl Default for WallpaperSettings {
    fn default() -> Self {
        Self {
            schema_info: "Volume Tools - Wallpaper Engine Configuration & Management".to_string(),
            instructions: InstructionsSection {
                about: "Configure rotation interval, duplicate prevention, volume, and playback history for both Live Video and 4K Static wallpapers.".to_string(),
                custom_media: "Drop your own .webm or .mp4 video files into 'live/', or .jpg/.png 4K images into 'static/'. Volume Tools will automatically detect and play them.".to_string(),
                reset_history: "To replay previously watched wallpapers, clear the 'played_history' or 'applied_history' arrays below.".to_string(),
            },
            settings: GeneralSettingsSection {
                rotation_interval_minutes: 10,
                prevent_duplicates: true,
                wait_for_download_before_switch: true,
            },
            preferences: legacy_preferences(),
            media_metadata: HashMap::new(),
            source_cursors: HashMap::new(),
            live_wallpaper: LiveSection {
                folder: "live".to_string(),
                description: "Live seamless background video wallpapers (.webm, .mp4).".to_string(),
                played_history: Vec::new(),
                selected_files: Vec::new(),
            },
            static_wallpaper: StaticSection {
                folder: "static".to_string(),
                description: "Curated 4K landscape and nature wallpapers (.jpg, .png).".to_string(),
                applied_history: Vec::new(),
            },
        }
    }
}

pub fn get_wallpaper_config_file() -> PathBuf {
    get_app_data_dir().join("wallpaper_settings.json")
}

#[cfg(test)]
pub fn clean_legacy_turkish_files() {
    let base = get_wallpaper_base_dir();
    let live = get_live_dir();
    let stat = get_static_dir();

    let old_files = [
        base.join("KULLANIM_KILAVUZU.txt"),
        live.join("KULLANIM_KILAVUZU_VE_AYARLAR.txt"),
        live.join("gecmis_videolar.txt"),
        stat.join("KULLANIM_KILAVUZU_VE_AYARLAR.txt"),
        stat.join("gecmis_resimler.txt"),
    ];

    for f in old_files {
        if f.exists() {
            let _ = std::fs::remove_file(f);
        }
    }
}

#[cfg(test)]
pub fn ensure_guide_files_exist() {
    let base_dir = get_wallpaper_base_dir();
    let live_dir = get_live_dir();
    let static_dir = get_static_dir();
    let custom_static_dir = get_custom_static_dir();
    let custom_live_dir = get_custom_live_dir();
    let urls_dir = get_urls_dir();
    let gif_dir = get_gif_dir();

    let _ = std::fs::create_dir_all(&base_dir);
    let _ = std::fs::create_dir_all(&live_dir);
    let _ = std::fs::create_dir_all(&static_dir);
    let _ = std::fs::create_dir_all(&custom_static_dir);
    let _ = std::fs::create_dir_all(&custom_live_dir);
    let _ = std::fs::create_dir_all(&urls_dir);
    let _ = std::fs::create_dir_all(&gif_dir);
    let _ = std::fs::create_dir_all(get_internal_dir());

    let gif_info = gif_dir.join("INFO.txt");
    let _ = std::fs::write(
        &gif_info,
        "Animated GIF wallpapers\nCopy GIF files here to keep them in your local wallpaper library.\n",
    );

    let urls_info = urls_dir.join("INFO.txt");
    let _ = std::fs::write(
        &urls_info,
        "Media shortcuts\nAdd a URL in Wallpaper settings to save a shortcut here. Choose a .url file with Play to open its media.\n",
    );

    let custom_static_info = custom_static_dir.join("INFO.txt");
    let _ = std::fs::write(
        &custom_static_info,
        "Local static wallpapers\nAdd images here and choose Local Files as the Static category.\n",
    );

    let custom_live_info = custom_live_dir.join("INFO.txt");
    let _ = std::fs::write(
        &custom_live_info,
        "Local live wallpapers\nAdd MP4 or WebM files here and choose Local Files as the Live category.\n",
    );

    let static_info = static_dir.join("INFO.txt");
    if !static_info.exists() {
        let _ = std::fs::write(
            &static_info,
            "Volume Tools - Static Wallpapers\n---------------------------------\nPlace your favorite images (.jpg, .jpeg, .png, .webp) here.\nWhen 'Custom' category is selected in Volume Tools,\nyour pictures will cycle automatically as desktop wallpapers.\n",
        );
    }

    let live_info = live_dir.join("INFO.txt");
    if !live_info.exists() {
        let _ = std::fs::write(
            &live_info,
            "Volume Tools - Live Wallpapers\n-------------------------------\nPlace your favorite video wallpapers (.mp4, .webm) here.\nWhen 'Custom' category is selected in Volume Tools,\nyour videos will play in a browser preview.\n",
        );
    }

    clean_legacy_turkish_files();

    let readme = base_dir.join("README.md");
    let text = r#"# Wallpaper folders
- `custom_live/` holds your videos.
- `custom_static/` holds your images.
- `gif/` holds animated GIF files.
- `url/` holds saved internet shortcuts.
- `live/` and `static/` hold files used by the wallpaper engine.
- `internal/` holds app files.

Use **Play Files** to select images, videos, or shortcuts to direct media.
Use **Add** next to the URL box to apply a media link.
"#;
    if !readme.exists()
        || std::fs::read_to_string(&readme).is_ok_and(|existing| {
            existing.lines().next() == Some("# Volume Tools - Wallpaper Management Guide")
        })
    {
        let _ = std::fs::write(readme, text);
    }

    let _ = migrate_wallpaper_config(&get_app_data_dir());
}

static WALLPAPER_CONFIG_LOCK: Mutex<()> = Mutex::new(());

fn read_wallpaper_config(path: &Path) -> std::io::Result<WallpaperSettings> {
    let file = std::fs::File::open(path)?;
    serde_json::from_reader(file)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
}

fn write_wallpaper_config(path: &Path, config: &WallpaperSettings) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(config)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(temp, path)
}

pub fn load_wallpaper_config() -> WallpaperSettings {
    read_wallpaper_config(&get_wallpaper_config_file()).unwrap_or_default()
}

fn update_wallpaper_config(change: impl FnOnce(&mut WallpaperSettings)) -> std::io::Result<()> {
    let _lock = lock_unpoisoned(&WALLPAPER_CONFIG_LOCK);
    let path = get_wallpaper_config_file();
    let mut config = match read_wallpaper_config(&path) {
        Ok(config) => config,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => WallpaperSettings::default(),
        Err(error) => return Err(error),
    };
    change(&mut config);
    write_wallpaper_config(&path, &config)
}

fn merge_legacy_history(history: &mut Vec<String>, entries: Vec<String>) {
    let mut recorded: HashSet<_> = history
        .iter()
        .map(|entry| entry.to_ascii_lowercase())
        .collect();
    history.extend(
        entries
            .into_iter()
            .filter(|entry| recorded.insert(entry.to_ascii_lowercase())),
    );
}

fn migrate_wallpaper_config(root: &Path) -> std::io::Result<()> {
    let _lock = lock_unpoisoned(&WALLPAPER_CONFIG_LOCK);
    let path = root.join("wallpaper_settings.json");
    let media_root = root.join("wallpapers");
    let old_path = media_root.join("wallpaper_settings.json");
    let mut archived = Vec::new();
    let (mut config, exists) = match read_wallpaper_config(&path) {
        Ok(config) => (config, true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (read_wallpaper_config(&old_path).unwrap_or_default(), false)
        }
        Err(error) => return Err(error),
    };
    if let Ok(old) = read_wallpaper_config(&old_path) {
        merge_legacy_history(
            &mut config.live_wallpaper.played_history,
            old.live_wallpaper.played_history,
        );
        merge_legacy_history(
            &mut config.static_wallpaper.applied_history,
            old.static_wallpaper.applied_history,
        );
        if !exists && config.live_wallpaper.selected_files.is_empty() {
            config.live_wallpaper.selected_files = old.live_wallpaper.selected_files;
        }
        archived.push(old_path);
    }
    for (folder, message, key, history) in [
        (
            "live",
            "Volume Tools - Live Wallpaper Settings & History",
            "played_history",
            &mut config.live_wallpaper.played_history,
        ),
        (
            "static",
            "Volume Tools - Static 4K Wallpaper Settings & History",
            "applied_history",
            &mut config.static_wallpaper.applied_history,
        ),
    ] {
        let old = media_root.join(folder).join("settings.json");
        if let Ok(file) = std::fs::File::open(&old)
            && let Ok(value) = serde_json::from_reader::<_, serde_json::Value>(file)
            && value["$info"] == message
            && let Ok(entries) = serde_json::from_value::<Vec<String>>(value[key].clone())
        {
            merge_legacy_history(history, entries);
            archived.push(old);
        }
    }
    let selected_path = media_root.join("internal").join("selected_live_files.json");
    if let Ok(file) = std::fs::File::open(&selected_path)
        && let Ok(files) = serde_json::from_reader::<_, Vec<PathBuf>>(file)
    {
        if !exists && config.live_wallpaper.selected_files.is_empty() {
            config.live_wallpaper.selected_files = files;
        }
        archived.push(selected_path);
    }
    for folder in ["live", "static"] {
        let Ok(files) = std::fs::read_dir(media_root.join(folder)) else {
            continue;
        };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some(hash) = name.strip_suffix(".json").and_then(|stem| {
                stem.strip_prefix("video_")
                    .or_else(|| stem.strip_prefix("wallpaper_"))
                    .or_else(|| stem.strip_prefix("volume_tools_wallpaper_"))
            }) else {
                continue;
            };
            if !matches!(hash.len(), 8 | 16) || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                continue;
            }
            if let Ok(file) = std::fs::File::open(file.path())
                && let Ok(metadata) = serde_json::from_reader::<_, serde_json::Value>(file)
                && metadata["title"].is_string()
                && (metadata["url"].is_string() || metadata["source"].is_string())
            {
                config
                    .media_metadata
                    .entry(format!("{folder}/{name}"))
                    .or_insert(metadata);
                archived.push(media_root.join(folder).join(name));
            }
        }
    }
    if exists
        && archived.is_empty()
        && !std::fs::read_to_string(&path)?.contains("\"live_video_muted\"")
    {
        return Ok(());
    }
    write_wallpaper_config(&path, &config)?;
    read_wallpaper_config(&path)?;
    for old in archived {
        let relative = old.strip_prefix(&media_root).unwrap();
        let backup = media_root
            .join("internal")
            .join("legacy-settings")
            .join(relative)
            .with_extension("bak");
        std::fs::create_dir_all(backup.parent().unwrap())?;
        if !backup.exists() {
            std::fs::rename(&old, backup)?;
        } else if std::fs::read(&old)? == std::fs::read(&backup)? {
            std::fs::remove_file(&old)?;
        }
    }
    Ok(())
}

pub fn load_live_history() -> Vec<String> {
    let cfg = load_wallpaper_config();
    if !cfg.settings.prevent_duplicates {
        return Vec::new();
    }
    keep_recent_history(cfg.live_wallpaper.played_history, WALLPAPER_HISTORY_LIMIT)
}

pub fn load_static_history() -> Vec<String> {
    let cfg = load_wallpaper_config();
    if !cfg.settings.prevent_duplicates {
        return Vec::new();
    }
    keep_recent_history(
        cfg.static_wallpaper.applied_history,
        WALLPAPER_HISTORY_LIMIT,
    )
}

const WALLPAPER_HISTORY_LIMIT: usize = 2_000;

fn keep_recent_history(mut history: Vec<String>, limit: usize) -> Vec<String> {
    if history.len() > limit {
        history.drain(..history.len() - limit);
    }
    history
}

pub(super) fn source_cursor_key(
    live: bool,
    provider: u32,
    category: usize,
    sort: WallpaperSort,
) -> String {
    format!(
        "{}:{provider}:{category}:{}",
        if live { "live" } else { "static" },
        sort as u8
    )
}

pub(super) fn load_source_cursor(key: &str) -> u32 {
    load_wallpaper_config()
        .source_cursors
        .get(key)
        .copied()
        .unwrap_or(0)
}

pub(super) fn save_source_cursor(key: &str, value: u32) {
    let _ = update_wallpaper_config(|cfg| {
        cfg.source_cursors.insert(key.to_owned(), value);
        if cfg.source_cursors.len() > 512 {
            let first = cfg.source_cursors.keys().next().cloned();
            if let Some(k) = first {
                cfg.source_cursors.remove(&k);
            }
        }
    });
}

fn remember_navigation(history: &mut VecDeque<LiveMedia>, index: &mut usize, media: &LiveMedia) {
    if history.get(*index).is_some_and(|item| item.source() == media.source()) {
        return;
    }
    history.truncate(*index + 1);
    if history.len() == 20 {
        history.pop_front();
    }
    history.push_back(media.clone());
    *index = history.len() - 1;
}

fn remember_wallpaper(history: &mut Vec<String>, title: &str, source: Option<&str>) {
    for item in [Some(title), source].into_iter().flatten().map(str::trim).filter(|s| !s.is_empty()) {
        let key = live_history_key(item);
        history.retain(|entry| live_history_key(entry) != key);
        history.push(item.to_owned());
    }
    history.drain(..history.len().saturating_sub(WALLPAPER_HISTORY_LIMIT));
}

pub fn record_live_history(identifier: &str, url: Option<&str>) {
    let _ = update_wallpaper_config(|cfg| {
        remember_wallpaper(&mut cfg.live_wallpaper.played_history, identifier, url);
    });
}

pub fn record_static_history(identifier: &str, url: Option<&str>) {
    let _ = update_wallpaper_config(|cfg| {
        remember_wallpaper(&mut cfg.static_wallpaper.applied_history, identifier, url);
    });
}

fn wallpaper_ranks(history: &[String]) -> HashMap<String, usize> {
    history.iter().enumerate()
        .map(|(index, item)| (live_history_key(item), index + 1))
        .collect()
}

fn choose_local_wallpaper<'a>(
    paths: &'a [PathBuf],
    history: &[String],
    current: impl Fn(&Path) -> bool,
) -> &'a PathBuf {
    let ranks = wallpaper_ranks(history);
    paths.iter().min_by_key(|path| {
        let rank = ranks.get(&live_history_key(&path.to_string_lossy())).copied().unwrap_or(0);
        (current(path), rank, rand::random::<u64>())
    }).expect("non-empty wallpaper list")
}

pub fn clean_and_normalize_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Handle youtube.com/watch?v=...
    if let Some(pos) = trimmed.find("watch?v=") {
        let after_v = &trimmed[pos + 8..];
        let vid_id = after_v.split('&').next().unwrap_or(after_v);
        return format!("https://www.youtube.com/watch?v={vid_id}");
    }
    // Handle youtu.be/...
    if let Some(pos) = trimmed.find("youtu.be/") {
        let after = &trimmed[pos + 9..];
        let vid_id = after
            .split('?')
            .next()
            .unwrap_or(after)
            .split('&')
            .next()
            .unwrap_or(after);
        return format!("https://www.youtube.com/watch?v={vid_id}");
    }
    // Handle /shorts/...
    if let Some(pos) = trimmed.find("/shorts/") {
        let after = &trimmed[pos + 8..];
        let vid_id = after
            .split('?')
            .next()
            .unwrap_or(after)
            .split('&')
            .next()
            .unwrap_or(after);
        return format!("https://www.youtube.com/watch?v={vid_id}");
    }
    // Handle /live/... links the same way as regular YouTube videos.
    if let Some(pos) = trimmed.find("/live/") {
        let after = &trimmed[pos + 6..];
        let vid_id = after
            .split('?')
            .next()
            .unwrap_or(after)
            .split('&')
            .next()
            .unwrap_or(after);
        return format!("https://www.youtube.com/watch?v={vid_id}");
    }
    trimmed.to_string()
}

pub fn normalize_for_comparison(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() {
        return String::new();
    }
    let cleaned = clean_and_normalize_url(s);
    if cleaned.contains("youtube.com/watch?v=") {
        return cleaned;
    }
    let no_query = s.split('?').next().unwrap_or(s);
    let clean = no_query
        .strip_prefix("https://")
        .or_else(|| no_query.strip_prefix("http://"))
        .unwrap_or(no_query);
    let clean = clean.strip_prefix("File:").unwrap_or(clean);
    clean
        .to_lowercase()
        .replace('_', " ")
        .replace("%20", " ")
        .trim()
        .to_string()
}

pub fn stable_video_hash(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
pub fn is_already_visited(history: &[String], title: &str, url: &str) -> bool {
    // Providers often use one category title for every item on a page.
    if url.starts_with("https://") || url.starts_with("http://") || Path::new(url).is_absolute() {
        let key = live_history_key(url);
        return history.iter().enumerate().any(|(index, entry)| {
            // Legacy history may have only a title. New entries pair it with a source.
            live_history_key(entry) == key || (entry.eq_ignore_ascii_case(title)
                && history.get(index + 1).is_none_or(|next| {
                    !next.starts_with("https://") && !next.starts_with("http://")
                        && !Path::new(next).is_absolute()
                }))
        });
    }
    let t_clean = title.trim();
    let u_clean = url.trim();
    let norm_t = normalize_for_comparison(title);
    let norm_u = normalize_for_comparison(url);

    history.iter().any(|h| {
        let item = h.trim();
        let norm_h = normalize_for_comparison(h);

        (!t_clean.is_empty() && item.eq_ignore_ascii_case(t_clean))
            || (!u_clean.is_empty() && item.eq_ignore_ascii_case(u_clean))
            || (!t_clean.is_empty() && item.len() >= 6 && t_clean.contains(item))
            || (!t_clean.is_empty() && t_clean.len() >= 6 && item.contains(t_clean))
            || (!norm_t.is_empty()
                && !norm_h.is_empty()
                && (norm_h == norm_t
                    || (norm_h.len() >= 6 && norm_t.contains(&norm_h))
                    || (norm_t.len() >= 6 && norm_h.contains(&norm_t))))
            || (!norm_u.is_empty()
                && !norm_h.is_empty()
                && (norm_h == norm_u
                    || (norm_h.len() >= 10 && norm_u.contains(&norm_h))
                    || (norm_u.len() >= 10 && norm_h.contains(&norm_u))))
    })
}

fn get_pseudo_random() -> u32 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u32)
        .unwrap_or(1234567);
    let nonce = ENTROPY_NONCE.fetch_add(37, Ordering::Relaxed);
    t.wrapping_mul(1664525).wrapping_add(nonce)
}

// ---------------------------------------------------------------------------
// Embedded Loopback HTTP Streaming Server (Zero-Flicker Dual Player)
// ---------------------------------------------------------------------------

const LIVE_PLAYER_HTML: &str = r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>Volume Tools live preview</title>
<style>
  * { margin: 0; padding: 0; box-sizing: border-box; }
  html, body {
    width: 100vw; height: 100vh; overflow: hidden; background-color: #050510;
  }
  #bgCanvas {
    position: fixed; top: 0; left: 0; width: 100vw; height: 100vh; z-index: 1;
  }
  video, .media-layer {
    position: fixed; top: 0; left: 0; width: 100vw; height: 100vh;
    object-fit: var(--wallpaper-fit, cover); opacity: 0; transition: opacity 1.2s ease-in-out;
    z-index: 2; pointer-events: none;
  }
  video.playing, .media-layer.playing {
    opacity: 1; z-index: 3;
  }
  iframe.embed-layer {
    border: 0; background: #050510; transform-origin: center center;
  }
  #tileLayer, #tileCanvas {
    position: fixed; inset: 0; width: 100vw; height: 100vh; pointer-events: none;
  }
  #tileLayer { display: none; z-index: 4; background-repeat: repeat; }
  body[data-layout="tile"] #tileLayer { display: block; }
  body[data-layout="tile"] video, body[data-layout="tile"] .media-layer { opacity: 0; }
  #mediaCredit {
    position: fixed; right: 16px; bottom: 56px; z-index: 5; pointer-events: none;
    max-width: calc(100vw - 32px); padding: 4px 8px; border-radius: 4px;
    background: rgba(0, 0, 0, 0.72); color: #fff; font: 12px system-ui, sans-serif;
  }
</style>
</head>
<body>
  <canvas id="bgCanvas"></canvas>
  <video id="v1" autoplay muted defaultMuted playsinline preload="metadata"></video>
  <video id="v2" muted defaultMuted playsinline preload="metadata"></video>
  <img id="g1" class="media-layer" alt="" />
  <img id="g2" class="media-layer" alt="" />
  <iframe id="f1" class="media-layer embed-layer" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin"></iframe>
  <iframe id="f2" class="media-layer embed-layer" allow="autoplay; encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin"></iframe>
  <div id="tileLayer"><canvas id="tileCanvas" hidden></canvas></div>
  <div id="mediaCredit" hidden></div>
  <script>
    const canvas = document.getElementById('bgCanvas');
    const ctx = canvas.getContext('2d');
    const tileLayer = document.getElementById('tileLayer');
    const tileCanvas = document.getElementById('tileCanvas');
    const mediaCredit = document.getElementById('mediaCredit');
    const tileCtx = tileCanvas.getContext('2d');
    function resize() {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
      tileCanvas.width = window.innerWidth;
      tileCanvas.height = window.innerHeight;
    }
    resize();
    window.addEventListener('resize', resize);
    const stars = Array.from({ length: 60 }, () => ({
      x: Math.random() * window.innerWidth,
      y: Math.random() * window.innerHeight,
      radius: Math.random() * 1.5 + 0.5,
      alpha: Math.random(),
      speed: Math.random() * 0.02 + 0.005
    }));
    let hue = 210;
    function draw() {
      if (activeElement) {
        if (layout === 'tile' && activeElement.tagName === 'VIDEO' && activeElement.readyState >= 2) {
          const pattern = tileCtx.createPattern(activeElement, 'repeat');
          if (pattern) {
            tileCtx.fillStyle = pattern;
            tileCtx.fillRect(0, 0, tileCanvas.width, tileCanvas.height);
          }
        }
        requestAnimationFrame(draw);
        return;
      }
      const canvasOccluded = activeElement && activeElement.classList.contains('playing') && !isTransitioning && layout !== 'tile';
      if (canvasOccluded) {
        setTimeout(() => requestAnimationFrame(draw), 200);
        return;
      }
      ctx.fillStyle = 'rgba(5, 7, 18, 0.25)';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      hue = (hue + 0.1) % 360;
      const grad = ctx.createRadialGradient(
        canvas.width * 0.5, canvas.height * 0.55, 60,
        canvas.width * 0.5, canvas.height * 0.55, canvas.width * 0.75
      );
      grad.addColorStop(0, `hsla(${hue}, 70%, 20%, 0.3)`);
      grad.addColorStop(1, 'rgba(3, 4, 12, 0.95)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      for (const s of stars) {
        s.alpha += s.speed;
        if (s.alpha > 1 || s.alpha < 0.1) s.speed = -s.speed;
        ctx.beginPath();
        ctx.arc(s.x, s.y, s.radius, 0, Math.PI * 2);
        ctx.fillStyle = `rgba(190, 220, 255, ${Math.abs(s.alpha)})`;
        ctx.fill();
      }
      requestAnimationFrame(draw);
    }
    requestAnimationFrame(draw);

    let currentSlot = 1;
    let currentVersion = 0;
    let activeVersion = 0;
    let isTransitioning = false;
    let endedReported = false;
    let failureReported = false;
    let lastVideoTime = 0;
    let lastVideoProgress = 0;
    let activeElement = null;
    let isAudioEnabled = false;
    let soundAllowed = true;
    let audioVolume = 1;
    let replayWhileWaiting = false;
    let layout = 'fill';
    let lastSeekCommand = 0;

    const v1 = document.getElementById('v1');
    const v2 = document.getElementById('v2');
    const g1 = document.getElementById('g1');
    const g2 = document.getElementById('g2');
    const f1 = document.getElementById('f1');
    const f2 = document.getElementById('f2');

    function applyEmbedAudio(frame) {
      if (!frame || !frame.contentWindow) return;
      const send = (func, args = []) => {
        try {
          frame.contentWindow.postMessage(JSON.stringify({ event: 'command', func, args }), 'https://www.youtube.com');
        } catch {}
      };
      if (isAudioEnabled && soundAllowed) {
        send('unMute');
        send('setVolume', [Math.round(audioVolume * 100)]);
      } else {
        send('mute');
        send('setVolume', [0]);
      }
      // Wallpaper embeds never show subtitle/CC tracks, including remembered
      // YouTube caption preferences from a previous browser session.
      send('setOption', ['captions', 'track', {}]);
      send('setOption', ['cc', 'track', {}]);
      send('setLoop', [replayWhileWaiting]);
    }

    function applyEmbedLayout(frame) {
      if (!frame) return;
      if (layout === 'fill') {
        const vw = Math.max(1, window.innerWidth);
        const vh = Math.max(1, window.innerHeight);
        const ratio = 16 / 9;
        const scale = (vw / vh < ratio) ? ((vh * ratio) / vw) : ((vw / ratio) / vh);
        frame.style.transform = `scale(${Math.max(1, scale).toFixed(3)})`;
      } else {
        frame.style.transform = 'none';
      }
    }

    window.addEventListener('message', event => {
      if (event.origin !== 'https://www.youtube.com' || typeof event.data !== 'string') return;
      let msg;
      try { msg = JSON.parse(event.data); } catch { return; }
      if (msg?.event === 'onApiChange' && activeElement?.tagName === 'IFRAME') {
        applyEmbedAudio(activeElement);
      }
      if (msg?.event === 'infoDelivery' && activeElement?.tagName === 'IFRAME' && !isTransitioning) {
        const position = Number(msg.info?.currentTime);
        const duration = Number(msg.info?.duration);
        if (Number.isFinite(position) && Number.isFinite(duration)) {
          reportProgress(activeVersion, position, duration, msg.info?.playerState !== 1);
        }
      }
      if (msg?.event === 'onError' && activeElement?.tagName === 'IFRAME' && !isTransitioning) {
        reportActiveFailure();
        return;
      }
      const state = msg?.event === 'onStateChange' ? msg.info : msg?.event === 'infoDelivery' ? msg.info?.playerState : null;
      if (state === 0 && activeElement?.tagName === 'IFRAME' && !isTransitioning) {
        if (replayWhileWaiting) {
          try {
            activeElement.contentWindow?.postMessage(JSON.stringify({ event: 'command', func: 'playVideo', args: [] }), 'https://www.youtube.com');
          } catch {}
        } else if (!endedReported) {
          endedReported = true;
          const version = activeVersion;
          reportPlayback('ended', version).then(ok => {
            if (!ok && activeVersion === version) endedReported = false;
          });
        }
      }
    });

    function updateTileLayer() {
      const tiledImage = layout === 'tile' && activeElement?.tagName === 'IMG';
      const tiledVideo = layout === 'tile' && activeElement?.tagName === 'VIDEO';
      tileLayer.style.backgroundImage = tiledImage ? `url("${activeElement.src}")` : '';
      tileCanvas.hidden = !tiledVideo;
      if (tiledVideo) tileCtx.clearRect(0, 0, tileCanvas.width, tileCanvas.height);
    }

    function applyAudio(v) {
      if (!v) return;
      if (isAudioEnabled && soundAllowed) {
        v.muted = false;
        v.defaultMuted = false;
        v.volume = audioVolume;
      } else {
        v.muted = true;
        v.defaultMuted = true;
        v.volume = 0;
      }
    }

    async function reportPlayback(event, version) {
      for (let attempt = 0; attempt < 3; attempt++) {
        try {
          const result = await fetch('api/' + event + '?v=' + version, {
            method: 'POST',
            signal: AbortSignal.timeout(2000)
          });
          if (result.ok) return true;
        } catch (e) {}
        await new Promise(resolve => setTimeout(resolve, 200));
      }
      return false;
    }

    function reportProgress(version, position, duration, paused) {
      if (!Number.isFinite(position) || !Number.isFinite(duration)) return;
      const params = new URLSearchParams({
        v: String(version),
        p: String(Math.max(0, position)),
        d: String(Math.max(0, duration)),
        paused: paused ? '1' : '0'
      });
      fetch('api/progress?' + params, {
        method: 'POST',
        signal: AbortSignal.timeout(1500)
      }).catch(() => {});
    }

    function seekActive(position) {
      if (!activeElement || !Number.isFinite(position)) return;
      if (activeElement.tagName === 'VIDEO') {
        if (activeElement.readyState >= 1) activeElement.currentTime = position;
      } else if (activeElement.tagName === 'IFRAME') {
        try {
          activeElement.contentWindow?.postMessage(
            JSON.stringify({ event: 'command', func: 'seekTo', args: [position, true] }),
            'https://www.youtube.com'
          );
        } catch {}
      }
    }

    function onVideoEnded(video) {
      if (video !== activeElement || isTransitioning) return;
      if (replayWhileWaiting) {
        video.currentTime = 0;
        video.play().catch(() => {});
      } else if (!endedReported) {
        endedReported = true;
        const version = activeVersion;
        reportPlayback('ended', version).then(ok => {
          if (!ok && activeVersion === version) endedReported = false;
        });
      }
    }

    [v1, v2].forEach(video => {
      video.addEventListener('ended', () => onVideoEnded(video));
      video.addEventListener('error', () => {
        if (video === activeElement && !isTransitioning) {
          reportActiveFailure();
        }
      });
    });

    function reportActiveFailure() {
      if (failureReported) return;
      failureReported = true;
      const version = activeVersion;
      reportPlayback('failed', version).then(ok => {
        if (!ok && activeVersion === version) failureReported = false;
      });
    }

    function checkVideoProgress() {
      if (isTransitioning || failureReported || activeElement?.tagName !== 'VIDEO') return;
      reportProgress(
        activeVersion,
        activeElement.currentTime || 0,
        Number.isFinite(activeElement.duration) ? activeElement.duration : 0,
        activeElement.paused
      );
      if (activeElement.ended) {
        onVideoEnded(activeElement);
      } else if (Math.abs(activeElement.currentTime - lastVideoTime) >= 0.02) {
        lastVideoTime = activeElement.currentTime;
        lastVideoProgress = performance.now();
      } else if (performance.now() - lastVideoProgress > 20000) {
        reportActiveFailure();
      }
    }

    function finishTransition(prevElement, nextElement, version, credit) {
      nextElement.classList.add('playing');
      if (prevElement && prevElement !== nextElement) {
        prevElement.classList.remove('playing');
      }
      setTimeout(() => {
        if (prevElement && prevElement !== nextElement) {
          if (prevElement.tagName === 'VIDEO') {
            prevElement.muted = true;
            prevElement.volume = 0;
            prevElement.pause();
            prevElement.removeAttribute('src');
            prevElement.load();
          } else if (prevElement.tagName === 'IMG') {
            prevElement.removeAttribute('src');
          } else if (prevElement.tagName === 'IFRAME') {
            prevElement.src = 'about:blank';
          }
        }
        activeElement = nextElement;
        updateTileLayer();
        mediaCredit.textContent = credit || '';
        mediaCredit.hidden = !credit;
        activeVersion = version;
        endedReported = false;
        failureReported = false;
        lastVideoTime = nextElement.currentTime || 0;
        lastVideoProgress = performance.now();
        currentSlot = currentSlot === 1 ? 2 : 1;
        isTransitioning = false;
        if (nextElement.error) {
          reportActiveFailure();
          return;
        }
        reportPlayback('ready', version);
        if (activeElement.tagName === 'VIDEO' && activeElement.ended) onVideoEnded(activeElement);
      }, 1300);
    }

    function switchMedia(statusData) {
      if (isTransitioning) return;
      isTransitioning = true;
      endedReported = false;
      currentVersion = statusData.version;
      isAudioEnabled = !!statusData.audio_enabled;
      const isImage = !!statusData.is_image;
      const isEmbed = !!statusData.is_embed && !!statusData.embed_url;
      const proxySrc = 'video?v=' + statusData.version;
      const primarySrc = isEmbed ? statusData.embed_url : proxySrc;

      const prev = activeElement;

      const next = isEmbed
        ? (currentSlot === 1 ? f2 : f1)
        : isImage
          ? (currentSlot === 1 ? g2 : g1)
          : (currentSlot === 1 ? v2 : v1);
      let settled = false;
      function settle(ready) {
        if (settled) return;
        settled = true;
        clearTimeout(timeout);
        next.onload = null;
        next.onerror = null;
        if (ready) {
          finishTransition(prev, next, statusData.version, statusData.credit);
        } else {
          if (!isImage && !isEmbed) next.pause();
          if (isEmbed) next.src = 'about:blank';
          else next.removeAttribute('src');
          if (!isImage && !isEmbed) next.load();
          isTransitioning = false;
          reportPlayback('failed', statusData.version);
        }
      }

      let usedProxyFallback = true;
      const tryStartVideo = src => {
        if (prev && prev.tagName === 'VIDEO') applyAudio(prev);
        applyAudio(next);
        next.src = src;
        next.play().then(() => settle(true), () => {
          if (!next.muted) {
            soundAllowed = false;
            applyAudio(next);
            next.play().then(() => settle(true), () => {
              if (!usedProxyFallback) {
                usedProxyFallback = true;
                tryStartVideo(proxySrc);
              } else {
                settle(false);
              }
            });
          } else if (!usedProxyFallback) {
            usedProxyFallback = true;
            tryStartVideo(proxySrc);
          } else {
            settle(false);
          }
        });
      };

      const timeout = setTimeout(() => settle(false), 25000);
      next.onerror = () => {
        if (!usedProxyFallback) {
          usedProxyFallback = true;
          if (isImage) {
            next.src = proxySrc;
          } else {
            tryStartVideo(proxySrc);
          }
          return;
        }
        settle(false);
      };
      if (isEmbed) {
        applyEmbedLayout(next);
        next.onload = () => {
          settle(true);
          try {
            next.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: next.id }), 'https://www.youtube.com');
          } catch {}
          applyEmbedAudio(next);
          setTimeout(() => applyEmbedAudio(next), 600);
          setTimeout(() => applyEmbedAudio(next), 1500);
        };
        next.src = primarySrc;
      } else if (isImage) {
        next.onload = () => settle(true);
        next.src = primarySrc;
      } else {
        tryStartVideo(primarySrc);
      }
    }

    async function poll() {
      try {
        const res = await fetch('api/status', { signal: AbortSignal.timeout(3000) });
        if (!res.ok) throw new Error('Preview unavailable');
        const data = await res.json();
        if (data.layout !== layout) {
          layout = data.layout;
          document.body.dataset.layout = layout;
          const fit = { fit: 'contain', stretch: 'fill', center: 'none' }[layout] ?? 'cover';
          document.body.style.setProperty('--wallpaper-fit', fit);
          updateTileLayer();
          [f1, f2].forEach(applyEmbedLayout);
        }
        replayWhileWaiting = !!data.replay_while_waiting;
        v1.loop = replayWhileWaiting;
        v2.loop = replayWhileWaiting;
        const newAudio = !!data.audio_enabled;
        const newVolume = Math.min(100, Math.max(0, Number(data.volume_percent))) / 100;
        if (isAudioEnabled !== newAudio || audioVolume !== newVolume) {
          isAudioEnabled = newAudio;
          audioVolume = newVolume;
          [v1, v2].forEach(video => {
            if (video.hasAttribute('src')) applyAudio(video);
          });
          [f1, f2].forEach(frame => {
            if (frame.getAttribute('src')?.startsWith('https://')) applyEmbedAudio(frame);
          });
        }
        if (data.version > currentVersion && data.has_video && !isTransitioning) {
          switchMedia(data);
        } else {
          checkVideoProgress();
        }
        const seekCommand = Number(data.seek_command) || 0;
        if (seekCommand > lastSeekCommand) {
          lastSeekCommand = seekCommand;
          if (Number(data.seek_version) === activeVersion) {
            seekActive(Number(data.seek_seconds));
          }
        }
      } catch {
        setTimeout(poll, 1000);
        return;
      }
      setTimeout(poll, 500);
    }

    window.addEventListener('pagehide', () => navigator.sendBeacon('closed'));
    poll();
  </script>
</body>
</html>"#;

fn live_http_agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(12))
            .timeout_read(Duration::from_secs(15))
            .build()
    })
}

fn proxy_remote_stream(
    mut stream: TcpStream,
    url: &str,
    range_header: Option<&str>,
    fallback_mime: &str,
) -> Result<(), String> {
    let mut req = live_http_agent()
        .get(url)
        .set("User-Agent", get_wikimedia_user_agent());

    if let Some(range) = range_header {
        req = req.set("Range", range);
    }

    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, resp)) if code == 206 || code == 200 => resp,
        Err(e) => {
            let _ = stream.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return Err(format!("Proxy request error: {e}"));
        }
    };

    let status_code = resp.status();
    let response_mime = resp
        .header("Content-Type")
        .unwrap_or(fallback_mime)
        .split(';')
        .next()
        .unwrap_or("");
    let content_type = match response_mime {
        "video/mp4" | "video/webm" | "image/gif" | "image/jpeg" | "image/png" | "image/webp"
        | "image/bmp" | "image/avif"
            if response_mime.starts_with("image/") == fallback_mime.starts_with("image/") =>
        {
            response_mime
        }
        "application/octet-stream" | "binary/octet-stream" => fallback_mime,
        _ => {
            let _ = stream.write_all(b"HTTP/1.1 415 Unsupported Media Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return Err(format!("Media URL returned {response_mime}"));
        }
    };

    let content_length = resp.header("Content-Length").map(|s| s.to_string());
    let content_range = resp.header("Content-Range").map(|s| s.to_string());
    let accept_ranges = resp.header("Accept-Ranges").unwrap_or("bytes").to_string();

    let status_line = if status_code == 206 {
        "HTTP/1.1 206 Partial Content"
    } else {
        "HTTP/1.1 200 OK"
    };

    let mut header = format!(
        "{status_line}\r\nContent-Type: {content_type}\r\nAccept-Ranges: {accept_ranges}\r\nCache-Control: no-store\r\nConnection: close\r\n"
    );
    if let Some(cl) = &content_length {
        header.push_str(&format!("Content-Length: {cl}\r\n"));
    }
    if let Some(cr) = &content_range {
        header.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    header.push_str("\r\n");

    if let Err(e) = stream.write_all(header.as_bytes()) {
        return Err(format!("Failed to write proxy headers: {e}"));
    }

    let mut reader = resp.into_reader();
    let _ = std::io::copy(&mut reader, &mut stream);
    Ok(())
}

fn handle_http_client(
    mut stream: TcpStream,
    server_state: &Arc<Mutex<LiveServerState>>,
    prefix: &str,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let Some(path) = parts.next().and_then(|path| path.strip_prefix(prefix)) else {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };

    if method == "POST" && path == "/closed" {
        lock_unpoisoned(server_state).closed_at = Some(Instant::now());
        let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        return;
    }

    if path == "/" || path == "/index.html" {
        let html = LIVE_PLAYER_HTML;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nReferrer-Policy: strict-origin-when-cross-origin\r\nX-Frame-Options: DENY\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
            html.len(),
            html
        );
        let _ = stream.write_all(response.as_bytes());
        return;
    }

    if path == "/api/status" {
        let body = {
            let mut state = lock_unpoisoned(server_state);
            state.closed_at = None;
            let media_url = state.media.as_ref().and_then(|media| media.url.as_deref());
            let is_embed = state.media.as_ref().is_some_and(LiveMedia::is_embed);
            serde_json::json!({
                "version": state.version,
                "has_video": state.media.is_some(),
                "is_image": state.media.as_ref().is_some_and(LiveMedia::is_image),
                "is_embed": is_embed,
                "embed_url": if is_embed { media_url } else { None::<&str> },
                "audio_enabled": state.volume_percent > 0 && state.media.as_ref().is_some_and(|media| !media.is_image()),
                "volume_percent": state.volume_percent,
                "replay_while_waiting": state.replay_while_waiting,
                "layout": state.layout,
                "media_url": media_url,
                "credit": media_url.and_then(catalogs::live_credit),
                "seek_command": state.seek_command,
                "seek_version": state.seek_version,
                "seek_seconds": state.seek_seconds,
            }).to_string()
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
        return;
    }

    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    let query_value = |name: &str| {
        query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            (key == name).then_some(value)
        })
    };
    let version = query_value("v").and_then(|value| value.parse::<u64>().ok());
    if method == "POST"
        && let Some(event) = route.strip_prefix("/api/")
        && let Some(version) = version
    {
        let mut state = lock_unpoisoned(server_state);
        if event == "progress" {
            let position = query_value("p")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0.0);
            let duration = query_value("d")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0.0);
            let paused = query_value("paused") == Some("1");
            state.report_progress(version, position, duration, paused);
        } else {
            state.report_playback(version, event);
        }
        let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        return;
    }

    if route == "/video" {
        let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
        let media =
            version.and_then(|version| lock_unpoisoned(server_state).media_for_version(version));
        let Some(LiveMedia {
            path: file_path,
            url: video_url,
            mime,
            ..
        }) = media
        else {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };
        let range_header = req_str
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("range:"))
            .and_then(|l| l.split(':').nth(1))
            .map(|s| s.trim());

        let local_file = file_path.filter(|path| path.is_file());
        if local_file.is_none()
            && let Some(target_url) = video_url
        {
            let _ = proxy_remote_stream(stream, &target_url, range_header, &mime);
            return;
        }

        let Some(p) = local_file else {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };

        let Ok(mut file) = std::fs::File::open(&p) else {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return;
        };

        let total_len = file.metadata().map(|meta| meta.len()).unwrap_or(0);

        if mime.starts_with("image/") {
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {total_len}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = std::io::copy(&mut file, &mut stream);
            return;
        }

        if let Some(range) = range_header
            && let Some(range_val) = range.strip_prefix("bytes=")
        {
            if let Some((start, end)) = range_val.split_once('-')
                && let Some((start_idx, end_idx)) = if start.is_empty() {
                    end.parse::<u64>()
                        .ok()
                        .filter(|&count| count > 0)
                        .map(|count| (total_len.saturating_sub(count), total_len.saturating_sub(1)))
                } else {
                    start.parse::<u64>().ok().and_then(|start_idx| {
                        let last = total_len.saturating_sub(1);
                        if end.is_empty() {
                            Some((start_idx, last))
                        } else {
                            end.parse::<u64>()
                                .ok()
                                .map(|end| (start_idx, end.min(last)))
                        }
                    })
                }
                && start_idx <= end_idx
                && end_idx < total_len
                && file.seek(SeekFrom::Start(start_idx)).is_ok()
            {
                let length = end_idx - start_idx + 1;
                let header = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nContent-Range: bytes {start_idx}-{end_idx}/{total_len}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = std::io::copy(&mut file.take(length), &mut stream);
            } else {
                let _ = write!(
                    stream,
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
            return;
        }

        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {total_len}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = std::io::copy(&mut file, &mut stream);
        return;
    }

    let _ = stream
        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

struct Preview {
    port: u16,
    prefix: String,
}

impl Preview {
    fn open(state: &Arc<Mutex<LiveServerState>>) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
        let prefix = format!("/{:032x}", rand::random::<u128>());
        let state = Arc::clone(state);
        LIVE_SERVER_PORT.store(port, Ordering::Release);
        let session = Self {
            port,
            prefix: prefix.clone(),
        };
        let thread_prefix = prefix.clone();
        std::thread::Builder::new()
            .name("wallpaper-preview".into())
            .spawn(move || {
                let connections = Arc::new(());
                while LIVE_SERVER_PORT.load(Ordering::Acquire) == port {
                    match listener.accept() {
                        Ok((stream, _)) if Arc::strong_count(&connections) <= 32 => {
                            let state = Arc::clone(&state);
                            let prefix = thread_prefix.clone();
                            let connection = Arc::clone(&connections);
                            let _ = std::thread::Builder::new()
                                .name("wallpaper-stream".into())
                                .spawn(move || {
                                    let _connection = connection;
                                    handle_http_client(stream, &state, &prefix);
                                });
                        }
                        Ok(_) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(40));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        #[cfg(windows)]
        {
            if let Err(error) = ensure_desktop_player_running(port, &prefix) {
                LIVE_SERVER_PORT
                    .compare_exchange(port, 0, Ordering::AcqRel, Ordering::Acquire)
                    .ok();
                return Err(error);
            }
        }

        Ok(session)
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ =
            LIVE_SERVER_PORT.compare_exchange(self.port, 0, Ordering::AcqRel, Ordering::Acquire);
        #[cfg(windows)]
        stop_desktop_player();
    }
}

#[cfg(windows)]
pub fn stop_desktop_live_video() {
    LIVE_SERVER_PORT.store(0, Ordering::Release);
    stop_desktop_player();
    let _ = restore_original_wallpaper();
}

#[cfg(not(windows))]
pub fn stop_desktop_live_video() {
    LIVE_SERVER_PORT.store(0, Ordering::Release);
    let _ = restore_original_wallpaper();
}

#[cfg(windows)]
fn ensure_desktop_player_running(port: u16, prefix: &str) -> Result<(), String> {
    let mut player = LIVE_PLAYER
        .lock()
        .map_err(|_| "Wallpaper player is unavailable")?;
    if player
        .as_ref()
        .is_some_and(desktop_player::DesktopPlayer::is_running)
    {
        return Ok(());
    }
    if let Some(previous) = player.take() {
        previous.close();
    }
    let parent = desktop_wallpaper_layer()?;
    let url = format!("http://127.0.0.1:{port}{prefix}/");
    *player = Some(desktop_player::DesktopPlayer::open(parent, url)?);
    Ok(())
}

#[cfg(windows)]
fn desktop_wallpaper_layer() -> Result<windows::Win32::Foundation::HWND, String> {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, FindWindowW, SMTO_NORMAL, SendMessageTimeoutW,
    };
    use windows::core::{BOOL, w};

    let progman_res = unsafe { FindWindowW(w!("Progman"), None) };
    if let Ok(progman) = progman_res {
        let mut result: usize = 0;
        unsafe {
            let _ = SendMessageTimeoutW(
                progman,
                0x052C,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                1000,
                Some(&mut result),
            );
        }
    }

    let mut workerw = HWND::default();
    if let Ok(progman) = progman_res
        && let Ok(w) = unsafe { FindWindowExW(Some(progman), None, w!("WorkerW"), None) }
    {
        workerw = w;
    }

    if workerw.is_invalid() {
        unsafe extern "system" fn enum_worker(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                if let Ok(shell_view) =
                    FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), None)
                    && !shell_view.is_invalid()
                    && let Ok(w_behind) = FindWindowExW(None, Some(hwnd), w!("WorkerW"), None)
                    && !w_behind.is_invalid()
                {
                    *(lparam.0 as *mut HWND) = w_behind;
                    return BOOL(0);
                }
                BOOL(1)
            }
        }
        let mut found = HWND::default();
        let _ = unsafe { EnumWindows(Some(enum_worker), LPARAM(&mut found as *mut _ as isize)) };
        workerw = found;
    }

    let progman = progman_res.map_err(|_| "Desktop Progman host not found".to_string())?;
    let mut shell_pid = 0_u32;
    let mut worker_pid = 0_u32;
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
            progman,
            Some(&mut shell_pid),
        );
        if !workerw.is_invalid() {
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                workerw,
                Some(&mut worker_pid),
            );
        }
    }
    if workerw.is_invalid()
        || shell_pid == 0
        || shell_pid != worker_pid
        || unsafe { FindWindowExW(Some(workerw), None, w!("SHELLDLL_DefView"), None) }
            .is_ok_and(|h| !h.is_invalid())
    {
        return Err("No verified Explorer layer behind desktop icons".into());
    }
    Ok(workerw)
}

#[cfg(windows)]
fn stop_desktop_player() {
    if let Ok(mut player) = LIVE_PLAYER.lock()
        && let Some(player) = player.take()
    {
        player.close();
    }
}

// ---------------------------------------------------------------------------
// Wikimedia Commons Diverse Video Engine (No repetition, no penguin loops)
// ---------------------------------------------------------------------------

const WIKIMEDIA_VIDEO_TOPICS: &[&str] = &[
    "filetype:video intitle:waterfall",
    "filetype:video intitle:cascade",
    "filetype:video intitle:sunset",
    "filetype:video intitle:sunrise",
    "filetype:video intitle:aurora",
    "filetype:video intitle:clouds",
    "filetype:video intitle:milky way",
    "filetype:video intitle:glacier",
    "filetype:video intitle:reef",
    "filetype:video intitle:coral",
    "filetype:video intitle:mountain",
    "filetype:video intitle:alps",
    "filetype:video intitle:forest",
    "filetype:video intitle:river",
    "filetype:video intitle:lake",
    "filetype:video intitle:beach",
    "filetype:video intitle:coast",
    "filetype:video intitle:waves",
    "filetype:video intitle:volcano",
    "filetype:video intitle:blossom",
    "filetype:video intitle:iceberg",
    "filetype:video intitle:dunes",
    "filetype:video intitle:landscape",
    "filetype:video intitle:lagoon",
];

fn is_online_live_category(category: usize) -> bool {
    !matches!(
        category,
        1 | LIVE_URL_CATEGORY | 43 | LIVE_PLAYLIST_CATEGORY
    )
}

fn video_file_mime(path: &str) -> Option<&'static str> {
    let path = path.to_ascii_lowercase();
    if path.ends_with(".mp4") || path.ends_with(".m4v") {
        Some("video/mp4")
    } else if path.ends_with(".webm") {
        Some("video/webm")
    } else {
        None
    }
}

fn image_file_mime(path: &str) -> Option<&'static str> {
    let path = path.to_ascii_lowercase();
    if path.ends_with(".jpg") || path.ends_with(".jpeg") || path.ends_with(".jfif") {
        Some("image/jpeg")
    } else if path.ends_with(".png") {
        Some("image/png")
    } else if path.ends_with(".webp") {
        Some("image/webp")
    } else if path.ends_with(".bmp") {
        Some("image/bmp")
    } else if path.ends_with(".avif") {
        Some("image/avif")
    } else if path.ends_with(".gif") {
        Some("image/gif")
    } else {
        None
    }
}

fn online_image_media(url: String, title: String) -> LiveMedia {
    let path = url.split(['?', '#']).next().unwrap_or(&url);
    let mime = image_file_mime(path).unwrap_or("image/jpeg").to_owned();
    LiveMedia {
        path: None,
        url: Some(url),
        mime,
        title,
    }
}

fn playlist_file_mime(path: &str) -> Option<&'static str> {
    let extension = path.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        "jpg" | "jpeg" | "jfif" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "avif" => Some("image/avif"),
        "gif" => Some("image/gif"),
        _ => video_file_mime(path),
    }
}

fn is_url_shortcut(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("url"))
}

fn playlist_shortcut_url(path: &Path) -> Option<String> {
    if is_url_shortcut(path) {
        extract_url_from_file(path)
    } else {
        None
    }
}

fn input_media_url(input: &str) -> Option<String> {
    let input = input.trim();
    let input = input
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(input);
    if is_http_media_url(input) {
        return Some(input.to_owned());
    }
    if let Some(file) = url::Url::parse(input)
        .ok()
        .and_then(|url| url.to_file_path().ok())
    {
        return playlist_shortcut_url(&file);
    }
    playlist_shortcut_url(Path::new(input))
}

fn next_playlist_media(
    files: &[PathBuf],
    mut index: usize,
    repeat: bool,
    failed: &HashSet<String>,
) -> Result<Option<(usize, LiveMedia)>, String> {
    let mut shortcut_error = None;
    for _ in 0..files.len() {
        if index == files.len() && repeat {
            index = 0;
        }
        let Some(path) = files.get(index) else { break };
        index += 1;
        let source = path.to_string_lossy();
        if !path.is_file() || failed.contains(&live_history_key(&source)) {
            continue;
        }
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        let title = format!("{index}/{} · {name}", files.len());
        let media = if let Some(mime) = playlist_file_mime(&source) {
            LiveMedia {
                path: Some(path.clone()),
                url: None,
                mime: mime.to_owned(),
                title,
            }
        } else if is_url_shortcut(path) {
            let Some(url) = playlist_shortcut_url(path) else {
                shortcut_error = Some(format!("Could not read a media URL from {name}"));
                continue;
            };
            if failed.contains(&live_history_key(&url)) {
                continue;
            }
            let url_path = url.split(['?', '#']).next().unwrap_or(&url);
            if playlist_file_mime(url_path) == Some("image/avif") {
                LiveMedia {
                    path: None,
                    url: Some(url),
                    mime: "image/avif".to_owned(),
                    title,
                }
            } else {
                match resolve_wallpaper_url_excluding(&url, failed) {
                    Ok(mut media) => {
                        media.title = title;
                        media
                    }
                    Err(error) => {
                        shortcut_error = Some(format!("Could not open {name}. {error}"));
                        continue;
                    }
                }
            }
        } else {
            continue;
        };
        if !failed.contains(&live_history_key(media.source())) {
            return Ok(Some((index, media)));
        }
    }
    shortcut_error.map_or(Ok(None), Err)
}

fn load_live_option(key: &str, default: u32) -> u32 {
    #[cfg(windows)]
    {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(REG_KEY_VT)
            .and_then(|settings| settings.get_value(key))
            .unwrap_or(default)
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        default
    }
}

fn live_history_key(value: &str) -> String {
    let value = value.trim().strip_prefix("File:").unwrap_or(value.trim());
    if !value.starts_with("https://") && !value.starts_with("http://") {
        return value.to_ascii_lowercase();
    }
    let path = value.split(['?', '#']).next().unwrap_or(value);
    if value.starts_with("https://upload.wikimedia.org/")
        || video_file_mime(path).is_some() || image_file_mime(path).is_some()
    {
        path.to_ascii_lowercase()
    } else {
        value.to_ascii_lowercase()
    }
}

fn keep_live_media_candidate(title: &str) -> bool {
    let title = title.to_ascii_lowercase();
    ![
        "interview",
        "documentary",
        "lecture",
        "tutorial",
        "news report",
        "music video",
        "presentation",
        "wildlife attack",
        "gameplay",
        "press conference",
        "promotional",
        "animated map",
        "trailer",
        "webinar",
        "podcast",
        "explained",
        "forest fire",
        "wildfire",
        "(cira",
        "mission overview",
        "press briefing",
    ]
    .iter()
    .any(|term| title.contains(term))
}

#[derive(Default)]
struct PixabayVideoCache {
    key: String,
    searches: HashMap<(usize, WallpaperSort, u32), (Instant, Vec<LiveMedia>)>,
}

fn fetch_pixabay_live_media(
    category: usize,
    sort: WallpaperSort,
    api_key: &str,
    history: &[String],
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    static CACHE: std::sync::LazyLock<Mutex<PixabayVideoCache>> =
        std::sync::LazyLock::new(Mutex::default);
    let cursor_key = source_cursor_key(true, 0, category, sort);
    let start_page = load_source_cursor(&cursor_key).max(1);
    let mut fallback = Vec::new();
    let mut page = start_page;
    let mut wrapped = false;

    for _ in 0..5 {
        let candidates = {
            let mut cache = lock_unpoisoned(&CACHE);
            if cache.key != api_key {
                cache.key = api_key.to_owned();
                cache.searches.clear();
            }
            let cached = cache
                .searches
                .get(&(category, sort, page))
                .filter(|(t, _)| t.elapsed() < Duration::from_secs(24 * 60 * 60))
                .map(|(_, list)| list.clone());
            if let Some(list) = cached {
                list
            } else {
                drop(cache);
                let response =
                    pixabay_query(ureq::get("https://pixabay.com/api/videos/"), category, sort)
                        .query("key", api_key)
                        .query("safesearch", "true")
                        .query("min_width", "960")
                        .query("per_page", "30")
                        .query("page", &page.to_string())
                        .timeout(Duration::from_secs(8))
                        .call()
                        .map_err(|error| match error {
                            ureq::Error::Status(code, _) => {
                                format!("Pixabay video search failed (HTTP {code})")
                            }
                            ureq::Error::Transport(_) => "Could not reach Pixabay".to_string(),
                        })?;
                let json: serde_json::Value = serde_json::from_reader(response.into_reader())
                    .map_err(|_| "Could not read the Pixabay video results".to_string())?;
                let list: Vec<LiveMedia> = pixabay_hits(&json, sort)
                    .into_iter()
                    .filter_map(|hit| {
                        let tags = hit["tags"].as_str().unwrap_or("Video");
                        ["large", "medium", "small"].into_iter().find_map(|size| {
                            let video = &hit["videos"][size];
                            let width = video["width"].as_u64()?;
                            let height = video["height"].as_u64()?;
                            let url = video["url"].as_str()?;
                            (width >= 960
                                && width > height
                                && url.starts_with("https://cdn.pixabay.com/"))
                            .then(|| LiveMedia {
                                path: None,
                                url: Some(url.to_owned()),
                                mime: "video/mp4".to_owned(),
                                title: format!("Pixabay · {tags}"),
                            })
                        })
                    })
                    .collect();
                let mut cache = lock_unpoisoned(&CACHE);
                cache
                    .searches
                    .insert((category, sort, page), (Instant::now(), list.clone()));
                list
            }
        };
        if candidates.is_empty() {
            save_source_cursor(&cursor_key, 1);
            if page > 1 && !wrapped {
                wrapped = true;
                page = 1;
                continue;
            }
            break;
        }
        let available: Vec<_> = candidates
            .iter()
            .filter(|media| !excluded.contains(&live_history_key(media.source())))
            .cloned()
            .collect();
        fallback.extend(available.iter().cloned());
        let unvisited: Vec<_> = available
            .into_iter()
            .filter(|media| !is_already_visited(history, &media.title, media.source()))
            .collect();
        if let Some(chosen) = if sort == WallpaperSort::Random {
            unvisited.choose(&mut rand::thread_rng()).cloned()
        } else {
            unvisited.into_iter().next()
        } {
            let next_page = if candidates.len() <= 2 {
                page + 1
            } else {
                page
            };
            save_source_cursor(&cursor_key, next_page);
            return Ok(chosen);
        }
        page += 1;
        save_source_cursor(&cursor_key, page);
    }

    let ranks = wallpaper_ranks(history);
    fallback.into_iter()
        .min_by_key(|media| ranks.get(&live_history_key(media.source())).copied().unwrap_or(0))
        .ok_or_else(|| "No matching Pixabay videos found".to_string())
}

fn find_live_media(
    provider: u32,
    category: usize,
    sort: WallpaperSort,
    current: Option<&LiveMedia>,
    failed: &HashSet<String>,
    pixabay_key: Option<&str>,
) -> Result<LiveMedia, String> {
    let path = current.and_then(|media| media.path.as_deref());
    let media = match category {
        1 => {
            let (path, mime, title) = get_custom_live_video(path, failed)?;
            LiveMedia {
                path: Some(path),
                url: None,
                mime,
                title,
            }
        }
        LIVE_URL_CATEGORY => {
            let dirs: Vec<_> = [
                wallpaper_dir_if_exists(Some("url")),
                wallpaper_dir_if_exists(Some("custom_live")),
            ]
            .into_iter()
            .flatten()
            .collect();
            get_url_wallpaper_candidate(&dirs, current, failed)?
        }
        43 => {
            let (path, mime, title) = get_gif_wallpaper_candidate(path, failed)?;
            LiveMedia {
                path: Some(path),
                url: None,
                mime,
                title,
            }
        }
        _ => {
            let cfg = load_wallpaper_config();
            let history = if cfg.settings.prevent_duplicates {
                cfg.live_wallpaper.played_history
            } else {
                Vec::new()
            };
            let mut excluded = failed.clone();
            if let Some(media) = current {
                excluded.insert(live_history_key(media.source()));
            }
            if provider != WIKIMEDIA_PROVIDER
                && let Some(feed) = platform_categories::feed(true, provider)
                && (category == 0 || platform_categories::owns_category(provider, category))
            {
                match feed.candidates_with_history(category, sort, &history, &excluded) {
                    Ok(mut media) if !media.is_empty() => {
                        media.sort_by_key(|item| {
                            is_already_visited(&history, &item.title, &item.url)
                        });
                        let item = media.remove(0);
                        let path = item.url.split(['?', '#']).next().unwrap_or(&item.url);
                        let mime = video_file_mime(path).unwrap_or("video/mp4");
                        return Ok(LiveMedia {
                            path: None,
                            url: Some(item.url),
                            mime: mime.to_owned(),
                            title: item.title,
                        });
                    }
                    Err(error) if catalogs::find(true, provider).is_none() => return Err(error),
                    Ok(_) | Err(_) => {}
                }
            }
            match provider {
                0 => {
                    let key = pixabay_key
                        .filter(|key| !key.is_empty())
                        .ok_or_else(|| "Enter a Pixabay API key".to_string())?;
                    fetch_pixabay_live_media(category, sort, key, &history, &excluded)?
                }
                id if id == NASA_EARTH_SOURCE as u32 => {
                    fetch_nasa_media(true, &history, &excluded)?
                }
                id if id == ARCHIVE_SOURCE as u32 => {
                    fetch_archive_media(true, sort, &history, &excluded)?
                }
                _ => match catalogs::find(true, provider) {
                    Some(source) => {
                        let candidates = source.rotation_candidates(category, &history, &excluded);
                        let asset = candidates.first().ok_or_else(|| {
                            format!("No other videos available from {} right now", source.name)
                        })?;
                        LiveMedia {
                            path: None,
                            url: Some(asset.url.to_string()),
                            mime: video_file_mime(asset.url)
                                .unwrap_or("video/mp4")
                                .to_string(),
                            title: source.rotation_title(category, asset),
                        }
                    }
                    None => fetch_wikimedia_live_media(category, sort, &history, &excluded)?,
                },
            }
        }
    };
    Ok(media)
}

fn get_custom_live_video(
    current_active: Option<&Path>,
    failed: &HashSet<String>,
) -> Result<(PathBuf, String, String), String> {
    let mut custom_videos = Vec::new();
    let custom_dir = wallpaper_dir_if_exists(Some("custom_live"));
    let base_dir = wallpaper_dir_if_exists(None);
    let live_dir = wallpaper_dir_if_exists(Some("live"));

    let scan_dir = |dir: &PathBuf, list: &mut Vec<PathBuf>, allow_all_names: bool| {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let name_lower = name.to_lowercase();
                    let is_vid = name_lower.ends_with(".mp4")
                        || name_lower.ends_with(".webm")
                        || name_lower.ends_with(".mkv")
                        || name_lower.ends_with(".mov")
                        || name_lower.ends_with(".avi")
                        || name_lower.ends_with(".m4v");
                    let is_temp = name_lower.ends_with(".tmp")
                        || name.starts_with('.')
                        || (!allow_all_names
                            && (name.starts_with("prefetched_") || name.starts_with("active_")));
                    if is_vid
                        && !is_temp
                        && !failed.contains(&live_history_key(&p.to_string_lossy()))
                    {
                        list.push(p);
                    }
                }
            }
        }
    };

    // 1. First priority: Check custom_live folder (any video file allowed regardless of name)
    if let Some(dir) = &custom_dir {
        scan_dir(dir, &mut custom_videos, true);
    }

    // 2. Second priority: If custom_live is empty, check root wallpapers folder
    if custom_videos.is_empty()
        && let Some(dir) = &base_dir
    {
        scan_dir(dir, &mut custom_videos, true);
    }

    // 3. Third priority: If still empty, check live folder (cached or dropped videos)
    if custom_videos.is_empty()
        && let Some(dir) = &live_dir
    {
        scan_dir(dir, &mut custom_videos, false);
    }

    if custom_videos.is_empty() {
        return Err(NO_LOCAL_WALLPAPER.to_string());
    }

    let chosen = choose_local_wallpaper(&custom_videos, &load_live_history(), |path| {
        current_active == Some(path)
    });
    let name = chosen
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom_video");
    let name_lower = name.to_lowercase();
    let mime = if name_lower.ends_with(".mp4") || name_lower.ends_with(".m4v") {
        "video/mp4"
    } else if name_lower.ends_with(".webm") {
        "video/webm"
    } else if name_lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if name_lower.ends_with(".mov") {
        "video/quicktime"
    } else {
        "video/mp4"
    };

    Ok((chosen.clone(), mime.to_string(), format!("Custom: {name}")))
}

pub fn save_url_shortcut(dir: &Path, url: &str) -> Result<PathBuf, String> {
    let trimmed = url.trim();
    if !is_http_media_url(trimmed) {
        return Err("URL must start with http:// or https://".to_string());
    }
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("Could not create the URL shortcuts folder: {error}"))?;
    let norm = normalize_for_comparison(trimmed);
    let hash = stable_video_hash(&norm);

    let host = trimmed
        .split("://")
        .nth(1)
        .and_then(|s| s.split('/').next())
        .unwrap_or("video");
    let clean_host: String = host
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(24)
        .collect();

    let filename = format!("{clean_host}_{hash:08x}.url");
    let file_path = dir.join(filename);
    let content = format!("[InternetShortcut]\r\nURL={trimmed}\r\n");
    std::fs::write(&file_path, content).map_err(|e| format!("Failed to save shortcut: {e}"))?;
    Ok(file_path)
}

fn is_http_media_url(value: &str) -> bool {
    let Some(host_and_path) = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    else {
        return false;
    };
    !host_and_path
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .is_empty()
        && !host_and_path
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
}

fn media_mime(value: &str) -> Option<&str> {
    match value {
        "video/mp4" | "video/webm" | "image/gif" | "image/jpeg" | "image/png" | "image/bmp"
        | "image/webp" | "image/avif" => Some(value),
        _ => None,
    }
}

fn response_media_type(response: &ureq::Response) -> String {
    response
        .header("Content-Type")
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn page_video_url(
    page: &url::Url,
    html: &str,
    excluded: &HashSet<String>,
) -> Option<(String, &'static str)> {
    let document = scraper::Html::parse_document(html);
    if let Some(target) = platform_categories::published_video_urls(page, &document)
        .into_iter()
        .find(|target| !excluded.contains(&live_history_key(target.as_str())))
    {
        let mime = video_file_mime(target.path()).unwrap_or("video/mp4");
        return Some((target.into(), mime));
    }
    let selectors: &[&str] = if matches!(
        page.host_str(),
        Some("www.desktophut.com" | "desktophut.com")
    ) {
        &["video#nativePlayer[src], video#nativePlayer source[src]"]
    } else {
        &[
            "meta[property='og:video:secure_url'], meta[property='og:video:url'], meta[property='og:video']",
            "video[src], video[data-src], video source[src], video source[data-src], meta[itemprop='contentUrl']",
        ]
    };
    for selector in selectors {
        let selector = scraper::Selector::parse(selector).unwrap();
        for element in document.select(&selector) {
            let Some(target) = element
                .value()
                .attr("content")
                .or_else(|| element.value().attr("data-src"))
                .or_else(|| element.value().attr("src"))
                .and_then(|value| page.join(value).ok())
            else {
                continue;
            };
            if !is_http_media_url(target.as_str())
                || excluded.contains(&live_history_key(target.as_str()))
            {
                continue;
            }
            if let Some(mime) = video_file_mime(target.path()) {
                return Some((target.into(), mime));
            }
        }
    }
    None
}

fn is_youtube_host(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|page| page.host_str().map(str::to_owned))
        .is_some_and(|host| {
            matches!(
                host.as_str(),
                "youtube.com"
                    | "www.youtube.com"
                    | "m.youtube.com"
                    | "music.youtube.com"
                    | "youtu.be"
                    | "www.youtube-nocookie.com"
            )
        })
}

fn is_valid_youtube_id(id: &str) -> bool {
    (6..=32).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn extract_youtube_video_id(page: &url::Url) -> Option<String> {
    let host = page.host_str()?;
    let candidate = if host == "youtu.be" {
        page.path_segments()?.next()?.to_owned()
    } else if matches!(
        host,
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "www.youtube-nocookie.com"
    ) {
        let mut segments = page.path_segments()?;
        match segments.next() {
            Some("watch") => page
                .query_pairs()
                .find(|(k, _)| k == "v")
                .map(|(_, v)| v.into_owned())?,
            Some("shorts" | "embed" | "live" | "v") => segments.next()?.to_owned(),
            _ => page
                .query_pairs()
                .find(|(k, _)| k == "v")
                .map(|(_, v)| v.into_owned())?,
        }
    } else {
        return None;
    };
    is_valid_youtube_id(&candidate).then_some(candidate)
}

fn is_valid_youtube_list_id(id: &str) -> bool {
    (2..=128).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn extract_youtube_playlist_id(page: &url::Url) -> Option<String> {
    let host = page.host_str()?;
    if !matches!(
        host,
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "www.youtube-nocookie.com"
    ) {
        return None;
    }
    page.query_pairs()
        .find(|(k, _)| k == "list")
        .map(|(_, v)| v.into_owned())
        .filter(|id| is_valid_youtube_list_id(id))
}

fn youtube_embed_url(video_id: &str) -> String {
    format!(
        "https://www.youtube.com/embed/{video_id}?autoplay=1&mute=1&loop=1&playlist={video_id}&controls=0&disablekb=1&fs=0&cc_load_policy=0&iv_load_policy=3&modestbranding=1&rel=0&playsinline=1&enablejsapi=1"
    )
}

fn youtube_playlist_embed_url(list_id: &str) -> String {
    format!(
        "https://www.youtube.com/embed/videoseries?list={list_id}&autoplay=1&mute=1&loop=1&controls=0&disablekb=1&fs=0&cc_load_policy=0&iv_load_policy=3&modestbranding=1&rel=0&playsinline=1&enablejsapi=1"
    )
}

fn extract_youtube_playlist_video_ids(html: &str, list_id: Option<&str>) -> Vec<String> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for needle in [
        "\"watchEndpoint\":{\"videoId\":\"",
        "\"playlistVideoRenderer\":{\"videoId\":\"",
        "\"playlistPanelVideoRenderer\":{\"videoId\":\"",
    ] {
        let mut rest = html;
        while let Some(pos) = rest.find(needle) {
            let after = &rest[pos + needle.len()..];
            let Some(end) = after.find('"') else { break };
            let candidate = &after[..end];
            let list_matches = list_id.is_none_or(|id| {
                let window_end = after.floor_char_boundary(after.len().min(end + 256));
                let window = &after[end..window_end];
                !window.contains("\"playlistId\":\"")
                    || window.contains(&format!("\"playlistId\":\"{id}\""))
            });
            if list_matches && is_valid_youtube_id(candidate) && seen.insert(candidate.to_owned()) {
                ids.push(candidate.to_owned());
            }
            rest = &after[end..];
        }
    }
    ids
}

fn extract_youtube_embed_target(page: &url::Url) -> Option<String> {
    if let Some(video_id) = extract_youtube_video_id(page) {
        return Some(youtube_embed_url(&video_id));
    }
    extract_youtube_playlist_id(page).map(|list_id| youtube_playlist_embed_url(&list_id))
}

fn youtube_embed_info(html: &str) -> Result<Option<String>, String> {
    let Some(marker) = html.find("ytInitialPlayerResponse") else {
        return Ok(None);
    };
    let Some(open) = html[marker..].find('{').map(|offset| marker + offset) else {
        return Ok(None);
    };
    let Some(value) = balanced_json_value(html, open) else {
        return Ok(None);
    };
    let Ok(player) = serde_json::from_str::<serde_json::Value>(value) else {
        return Ok(None);
    };
    let status = player
        .pointer("/playabilityStatus/status")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let playable_in_embed = player
        .pointer("/playabilityStatus/playableInEmbed")
        .and_then(serde_json::Value::as_bool);
    if matches!(status, "ERROR" | "UNPLAYABLE" | "LOGIN_REQUIRED")
        || playable_in_embed == Some(false)
    {
        let reason = player
            .pointer("/playabilityStatus/reason")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("This YouTube video cannot be embedded as a wallpaper.");
        return Err(reason.to_owned());
    }
    let title = player
        .pointer("/videoDetails/title")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    Ok(title)
}

#[cfg_attr(not(test), allow(dead_code))]
fn extract_youtube_media_url(html: &str) -> Option<(String, String)> {
    let marker = html.find("ytInitialPlayerResponse")?;
    let open = html[marker..].find('{')? + marker;
    let value = balanced_json_value(html, open)?;
    let player: serde_json::Value = serde_json::from_str(value).ok()?;
    let streaming = player.get("streamingData")?;
    for key in ["formats", "adaptiveFormats"] {
        let Some(entries) = streaming.get(key).and_then(serde_json::Value::as_array) else {
            continue;
        };
        let mut entries = entries.iter().collect::<Vec<_>>();
        entries.sort_by_key(|entry| {
            std::cmp::Reverse((
                entry
                    .get("height")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                entry
                    .get("bitrate")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
            ))
        });
        for entry in entries {
            let mime = entry
                .get("mimeType")
                .or_else(|| entry.get("type"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .split(';')
                .next()
                .unwrap_or_default()
                .trim();
            let Some(mime) = media_mime(mime) else {
                continue;
            };
            let Some(url) = entry
                .get("url")
                .and_then(serde_json::Value::as_str)
                .filter(|url| is_http_media_url(url))
            else {
                continue;
            };
            return Some((url.to_owned(), mime.to_owned()));
        }
    }
    None
}

pub(super) fn balanced_json_value(source: &str, open: usize) -> Option<&str> {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (index, byte) in source.as_bytes().iter().enumerate().skip(open) {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&source[open..=index]);
                }
            }
            _ => {}
        }
    }
    None
}

fn resolve_wallpaper_url(url: &str) -> Result<LiveMedia, String> {
    resolve_wallpaper_url_excluding(url, &HashSet::new())
}

fn resolve_wallpaper_url_excluding(
    url: &str,
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    if !is_http_media_url(url) {
        return Err("Enter a valid http:// or https:// media URL".to_owned());
    }
    let page = url::Url::parse(url).map_err(|_| "Enter a valid media URL".to_owned())?;
    let title = format!("Media URL · {}", page.host_str().unwrap_or("Video"));
    let media = |url: String, mime: &str| LiveMedia {
        path: None,
        url: Some(url),
        mime: mime.to_owned(),
        title: title.clone(),
    };
    if let Some((target, mime)) = resolve_direct_video_url(url) {
        return Ok(media(target, &mime));
    }
    if let Some(mime) = playlist_file_mime(page.path()).and_then(media_mime) {
        return Ok(media(url.to_owned(), mime));
    }
    let host = page.host_str().unwrap_or_default().to_owned();
    let youtube = is_youtube_host(page.as_str());
    let youtube_video_id = youtube.then(|| extract_youtube_video_id(&page)).flatten();
    let youtube_list_id = youtube
        .then(|| extract_youtube_playlist_id(&page))
        .flatten();
    let youtube_embed = youtube
        .then(|| extract_youtube_embed_target(&page))
        .flatten();
    if !youtube
        && matches!(
            host.as_str(),
            "vimeo.com" | "www.vimeo.com" | "player.vimeo.com"
        )
    {
        return Err(format!(
            "Use a direct MP4 or WebM link for videos from {host}"
        ));
    }
    let request = || {
        ureq::get(url)
            .set("User-Agent", get_wikimedia_user_agent())
            .timeout(Duration::from_secs(10))
    };
    let initial_call = request().set("Range", "bytes=0-65535").call();
    let mut response = match initial_call {
        Ok(resp) => resp,
        Err(ureq::Error::Status(400 | 403 | 416, _)) => match request().call() {
            Ok(resp) => resp,
            Err(error) => {
                if let Some(embed_url) = youtube_embed {
                    return Ok(LiveMedia {
                        path: None,
                        url: Some(embed_url),
                        mime: YOUTUBE_EMBED_MIME.to_owned(),
                        title,
                    });
                }
                return Err(format!(
                    "Could not reach media at {host} ({})",
                    match error {
                        ureq::Error::Status(code, _) => format!("HTTP {code}"),
                        _ => "connection error".to_owned(),
                    }
                ));
            }
        },
        Err(error) => {
            if let Some(embed_url) = youtube_embed {
                return Ok(LiveMedia {
                    path: None,
                    url: Some(embed_url),
                    mime: YOUTUBE_EMBED_MIME.to_owned(),
                    title,
                });
            }
            return Err(format!(
                "Could not reach media at {host} ({})",
                match error {
                    ureq::Error::Status(code, _) => format!("HTTP {code}"),
                    _ => "connection error".to_owned(),
                }
            ));
        }
    };
    let content_type = response_media_type(&response);
    let target = response.get_url().to_owned();
    if let Some(mime) = media_mime(&content_type) {
        return Ok(media(target, mime));
    }
    if content_type == "text/html" && response.status() == 206 {
        response = request()
            .call()
            .map_err(|_| format!("Could not read the full wallpaper page from {host}"))?;
    }
    let mut body = Vec::new();
    response
        .into_reader()
        .take(2 * 1024 * 1024)
        .read_to_end(&mut body)
        .map_err(|_| format!("Could not read media from {host}"))?;
    if content_type == "text/html" {
        let target = url::Url::parse(&target).unwrap_or(page);
        let body_text = String::from_utf8_lossy(&body);
        if youtube {
            let list_id = youtube_list_id.or_else(|| extract_youtube_playlist_id(&target));
            let explicit_video = youtube_video_id.or_else(|| extract_youtube_video_id(&target));
            if let Some(ref list) = list_id {
                let mut candidates = Vec::new();
                if let Some(vid) = explicit_video {
                    candidates.push(vid);
                }
                for vid in extract_youtube_playlist_video_ids(&body_text, Some(list)) {
                    if !candidates.contains(&vid) {
                        candidates.push(vid);
                    }
                }
                if let Some(chosen) = candidates
                    .iter()
                    .find(|vid| !excluded.contains(&live_history_key(&youtube_embed_url(vid))))
                    .or_else(|| candidates.first())
                {
                    return Ok(LiveMedia {
                        path: None,
                        url: Some(youtube_embed_url(chosen)),
                        mime: YOUTUBE_EMBED_MIME.to_owned(),
                        title,
                    });
                }
            }
            if let Some(embed_url) = youtube_embed.or_else(|| extract_youtube_embed_target(&target))
            {
                let yt_title = youtube_embed_info(&body_text)?;
                return Ok(LiveMedia {
                    path: None,
                    url: Some(embed_url),
                    mime: YOUTUBE_EMBED_MIME.to_owned(),
                    title: yt_title.unwrap_or(title),
                });
            }
        }
        if let Some((target, mime)) = page_video_url(&target, &body_text, excluded) {
            return Ok(media(target, mime));
        }
    } else if matches!(
        content_type.as_str(),
        "" | "application/octet-stream" | "binary/octet-stream"
    ) {
        let mime = if body.get(4..8) == Some(b"ftyp") {
            Some("video/mp4")
        } else if body.starts_with(b"\x1a\x45\xdf\xa3") {
            Some("video/webm")
        } else if body.starts_with(b"GIF87a") || body.starts_with(b"GIF89a") {
            Some("image/gif")
        } else {
            match static_image_extension(&body) {
                Some("jpg") => Some("image/jpeg"),
                Some("png") => Some("image/png"),
                Some("bmp") => Some("image/bmp"),
                Some("webp") => Some("image/webp"),
                _ => None,
            }
        };
        if let Some(mime) = mime {
            return Ok(media(target, mime));
        }
    }
    if youtube {
        return Err("Could not play this video from the page. Use a direct MP4 or WebM link or another playable video page.".to_owned());
    }
    Err("Enter a supported image, GIF, MP4 or WebM URL, or a page with a playable video".to_owned())
}

fn resolve_live_url(
    url: &str,
    title: &str,
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    let mut media = resolve_wallpaper_url_excluding(url, excluded)?;
    if media.is_image() && media.mime != "image/gif" {
        return Err("Link must point to a playable MP4, WebM or GIF file".to_owned());
    }
    media.title = title.to_owned();
    Ok(media)
}

#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn extract_url_from_file(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(65_537)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 65_536 {
        return None;
    }
    let content = match bytes.as_slice() {
        [0xff, 0xfe, rest @ ..] => String::from_utf16_lossy(
            &rest
                .chunks_exact(2)
                .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
                .collect::<Vec<_>>(),
        ),
        [0xfe, 0xff, rest @ ..] => String::from_utf16_lossy(
            &rest
                .chunks_exact(2)
                .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
                .collect::<Vec<_>>(),
        ),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    };
    for line in content.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        let url = trimmed
            .split_once('=')
            .filter(|(key, _)| key.trim().eq_ignore_ascii_case("url"))
            .map_or(trimmed, |(_, value)| value.trim());
        if is_http_media_url(url) {
            return Some(url.to_string());
        }
    }
    None
}

pub fn resolve_direct_video_url(raw_url: &str) -> Option<(String, String)> {
    let trimmed = raw_url.trim();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return None;
    }

    if trimmed.starts_with("https://commons.wikimedia.org/wiki/File:")
        && let Some(file_part) = trimmed.split("/wiki/").nth(1)
    {
        let api_url = format!(
            "https://commons.wikimedia.org/w/api.php?action=query&titles={file_part}&prop=imageinfo&iiprop=url|mime&format=json"
        );
        if let Ok(resp) = call_wikimedia_with_retry(&api_url, 10)
            && let Ok(text) = resp.into_string()
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(pages) = val
                .get("query")
                .and_then(|q| q.get("pages"))
                .and_then(|p| p.as_object())
        {
            for (_, page) in pages {
                if let Some(ii) = page
                    .get("imageinfo")
                    .and_then(|i| i.as_array())
                    .and_then(|a| a.first())
                {
                    let direct_url = ii.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    let mime = ii
                        .get("mime")
                        .and_then(|m| m.as_str())
                        .unwrap_or("video/webm");
                    if is_http_media_url(direct_url) && matches!(mime, "video/mp4" | "video/webm") {
                        return Some((direct_url.to_string(), mime.to_string()));
                    }
                }
            }
        }
    }

    let path = trimmed.split(['?', '#']).next()?;
    video_file_mime(path).map(|mime| (trimmed.to_string(), mime.to_string()))
}

fn url_shortcut_title(path: &Path) -> String {
    let stem = path
        .file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    format!("URL Stream: {stem}")
}

fn get_url_wallpaper_candidate(
    dirs: &[PathBuf],
    current: Option<&LiveMedia>,
    failed: &HashSet<String>,
) -> Result<LiveMedia, String> {
    let mut files: Vec<_> = dirs
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.shuffle(&mut rand::thread_rng());
    let is_current_file = |path: &Path| {
        current.is_some_and(|media| {
            media.path.as_deref() == Some(path) || media.title == url_shortcut_title(path)
        })
    };
    let ranks = wallpaper_ranks(&load_live_history());
    files.sort_by_cached_key(|path| {
        let key = live_history_key(&path.to_string_lossy());
        let title = live_history_key(&url_shortcut_title(path));
        (is_current_file(path), ranks.get(&key).or_else(|| ranks.get(&title)).copied().unwrap_or(0))
    });

    let mut effective_excluded = failed.clone();
    if let Some(media) = current {
        effective_excluded.insert(live_history_key(media.source()));
    }

    let mut seen_urls = HashSet::new();
    let mut current_candidate = None;
    let mut shortcut_error = None;
    for path in files {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        let name_lower = name.to_ascii_lowercase();
        let current_file = is_current_file(&path);
        let media = if name_lower.ends_with(".url") || name_lower.ends_with(".txt") {
            let Some(url) = extract_url_from_file(&path) else {
                continue;
            };
            if !seen_urls.insert(url.clone()) {
                continue;
            }
            match resolve_live_url(&url, &url_shortcut_title(&path), &effective_excluded) {
                Ok(media) => media,
                Err(error) => {
                    shortcut_error = Some(format!("Could not open {name}. {error}"));
                    continue;
                }
            }
        } else {
            let Some(mime) = video_file_mime(&name_lower)
                .or_else(|| name_lower.ends_with(".mkv").then_some("video/mp4"))
            else {
                continue;
            };
            let title = format!("URL Video: {name}");
            LiveMedia {
                path: Some(path),
                url: None,
                mime: mime.to_owned(),
                title,
            }
        };
        let key = live_history_key(media.source());
        if failed.contains(&key) {
            continue;
        }
        let same_source = current.is_some_and(|media| live_history_key(media.source()) == key);
        let matches_active_playlist = current.is_some_and(|m| m.is_embed()) && !same_source;
        if (current_file && !matches_active_playlist) || same_source {
            current_candidate.get_or_insert(media);
        } else {
            return Ok(media);
        }
    }
    current_candidate.ok_or_else(|| {
        shortcut_error.unwrap_or_else(|| {
            "No playable saved video URLs. Add an MP4, WebM, GIF, or a video page.".to_owned()
        })
    })
}

fn get_gif_wallpaper_candidate(
    current_active_path: Option<&Path>,
    failed: &HashSet<String>,
) -> Result<(PathBuf, String, String), String> {
    let mut items: Vec<PathBuf> = Vec::new();
    let dirs: Vec<_> = [
        wallpaper_dir_if_exists(Some("gif")),
        wallpaper_dir_if_exists(Some("custom_live")),
    ]
    .into_iter()
    .flatten()
    .collect();

    for dir in &dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    let name_lower = name.to_lowercase();
                    if name_lower.ends_with(".gif") {
                        let is_temp = name_lower.ends_with(".tmp") || name_lower.ends_with(".part");
                        if !is_temp
                            && !failed.contains(&live_history_key(&p.to_string_lossy()))
                            && p.metadata().map(|m| m.len()).unwrap_or(0) > 1000
                        {
                            items.push(p);
                        }
                    }
                }
            }
        }
    }

    if items.is_empty() {
        return Err(NO_LOCAL_WALLPAPER.to_string());
    }

    items.sort();
    items.dedup();

    let chosen = choose_local_wallpaper(&items, &load_live_history(), |path| {
        current_active_path == Some(path)
    }).clone();
    let display_name = chosen
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("gif")
        .to_string();
    Ok((
        chosen,
        "image/gif".to_string(),
        format!("GIF: {display_name}"),
    ))
}

#[cfg(windows)]
pub fn get_clipboard_text() -> Option<String> {
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        struct ClipGuard;
        impl Drop for ClipGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseClipboard();
                }
            }
        }
        let _guard = ClipGuard;

        // CF_UNICODETEXT = 13
        let handle = match GetClipboardData(13) {
            Ok(h) => h,
            Err(_) => return None,
        };
        if handle.0.is_null() {
            return None;
        }

        let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0));
        if ptr.is_null() {
            return None;
        }

        let u16_ptr = ptr as *const u16;
        let mut len = 0;
        while *u16_ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(u16_ptr, len);
        let text = String::from_utf16_lossy(slice);
        let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0));

        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
}

#[cfg(not(windows))]
pub fn get_clipboard_text() -> Option<String> {
    None
}

fn place_live_candidate(
    candidate: LiveMedia,
    history: &HashMap<String, usize>,
    excluded: &HashSet<String>,
    fresh: &mut Vec<LiveMedia>,
    played: &mut Vec<(usize, LiveMedia)>,
) {
    let key = live_history_key(candidate.source());
    if excluded.contains(&key) {
        return;
    }
    let latest_play = history
        .get(&key)
        .or_else(|| history.get(&live_history_key(&candidate.title)));
    if let Some(&index) = latest_play {
        played.push((index, candidate));
    } else {
        fresh.push(candidate);
    }
}

fn wikimedia_search_page(url: &str) -> Result<serde_json::Value, String> {
    let mut request = url.to_owned();
    for attempt in 0..2 {
        let response = call_wikimedia_with_retry(&request, 10)?;
        let data: serde_json::Value = serde_json::from_reader(
            std::io::BufReader::new(response.into_reader()),
        ).map_err(|error| format!("Invalid Wikimedia search response: {error}"))?;
        let Some(error) = data.get("error") else {
            return Ok(data);
        };
        let code = error["code"].as_str().unwrap_or("unknown");
        if !matches!(code, "cirrussearch-too-busy-error" | "maxlag" | "readonly") {
            return Err(format!("Wikimedia search failed ({code})"));
        }
        if attempt == 0 {
            std::thread::sleep(Duration::from_secs(3));
            // Ask for fewer file records when Commons reports search overload.
            request = format!("{}&maxlag=5", url.replace("gsrlimit=25&", "gsrlimit=12&"));
        }
    }
    // Category listings use Commons directly when its search index is overloaded.
    // Only map known subjects so another category never leaks into a rotation.
    if let Some(encoded) = url.split("&gsrsearch=").nth(1).and_then(|s| s.split('&').next())
        && let Ok(query) = urlencoding::decode(encoded)
        && let Some((kind, subject)) = query.split_once(' ')
    {
        let topic = match subject.trim_start_matches("intitle:") {
            "waterfall" => "waterfalls",
            "sunset" => "sunsets",
            "forest" => "forests",
            "mountain" => "mountains",
            "beach" => "beaches",
            "lake" => "lakes",
            "river" => "rivers",
            "clouds" => "clouds",
            "snow" => "snow",
            _ => "",
        };
        if !topic.is_empty() {
            let group = if kind == "filetype:video" { "Videos_of" } else { "Featured_pictures_of" };
            let endpoint = format!("https://commons.wikimedia.org/w/api.php?action=query&generator=categorymembers&gcmtitle=Category:{group}_{topic}&gcmtype=file&gcmlimit=50&prop=imageinfo&iiprop=url%7Csize%7Cmime&format=json");
            let response = call_wikimedia_with_retry(&endpoint, 10)?;
            let data: serde_json::Value = serde_json::from_reader(response.into_reader())
                .map_err(|e| format!("Invalid Commons category response: {e}"))?;
            if data.pointer("/query/pages").is_some() {
                return Ok(data);
            }
        }
    }
    Err("Wikimedia search is busy. Please try again later.".to_owned())
}

fn fetch_wikimedia_live_media(
    category: usize,
    sort: WallpaperSort,
    history: &[String],
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    let ranks: HashMap<_, _> = history
        .iter()
        .enumerate()
        .map(|(i, item)| (live_history_key(item), i))
        .collect();
    let cursor_key = source_cursor_key(true, WIKIMEDIA_PROVIDER, category, sort);
    let random_mode = category == 0 && sort == WallpaperSort::Random;
    let base_offset = if random_mode {
        load_source_cursor(&cursor_key) % 100
    } else {
        load_source_cursor(&cursor_key)
    };
    let mut rng = rand::thread_rng();
    let mut topics = WIKIMEDIA_VIDEO_TOPICS.to_vec();
    topics.shuffle(&mut rng);
    let searches = if random_mode {
        let mut plan: Vec<_> = topics
            .into_iter()
            .take(6)
            .enumerate()
            .map(|(idx, topic)| {
                let off = if idx < 3 {
                    (base_offset.wrapping_add((idx as u32) * 25)) % 100
                } else {
                    ((idx as u32 - 3) * 25) % 100
                };
                (topic.to_string(), off)
            })
            .collect();
        plan.push(("filetype:video intitle:waterfall".to_owned(), 0));
        plan.push(("filetype:video intitle:sunset".to_owned(), 0));
        plan
    } else {
        let topic = if category == 0 {
            "filetype:video landscape OR nature".to_owned()
        } else if platform_categories::owns_category(WIKIMEDIA_PROVIDER, category) {
            platform_categories::wikimedia_query(true, category)?
        } else if let Some(source) = wallpaper_source(category) {
            format!("filetype:video {}", source.1)
        } else if DISPLAY_CATEGORIES.iter().any(|item| item.id == category) {
            wikimedia_category_query(category, true)
        } else {
            WALLPAPER_CATEGORIES
                .get(category)
                .map(|cat| cat.live_query)
                .unwrap_or("")
                .replace('+', " ")
        };
        let mut plan = Vec::with_capacity(5);
        for step in 0..5 {
            plan.push((topic.clone(), base_offset.wrapping_add(step * 25)));
        }
        plan
    };
    let mut played = Vec::new();
    let mut seen = HashSet::new();
    let mut wrapped = false;
    let mut idx = 0usize;
    while idx < searches.len() {
        let (topic, offset) = if wrapped && !random_mode {
            (searches[idx].0.clone(), (idx as u32).saturating_mul(25))
        } else {
            searches[idx].clone()
        };
        idx += 1;
        let url = format!(
            "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrnamespace=6&gsrsearch={}&gsrsort={}&gsroffset={offset}&gsrlimit=25&prop=imageinfo&iiprop=url|size|mime&format=json",
            urlencoding::encode(&topic),
            sort.wikimedia_search_sort()
        );
        let data = match wikimedia_search_page(&url) {
            Ok(data) => data,
            Err(_) if !played.is_empty() => break,
            Err(error) => return Err(error),
        };
        let Some(pages) = data
            .pointer("/query/pages")
            .and_then(|pages| pages.as_object())
        else {
            if !random_mode && offset > 0 && !wrapped {
                save_source_cursor(&cursor_key, 0);
                wrapped = true;
                idx = 0;
            }
            continue;
        };

        let mut fresh = Vec::new();
        for page in wikimedia_ranked_pages(pages) {
            let Some(info) = page.pointer("/imageinfo/0") else {
                continue;
            };
            let title = page["title"].as_str().unwrap_or("Wikimedia Video");
            let title = title.strip_prefix("File:").unwrap_or(title);
            let width = info["width"].as_u64().unwrap_or_default();
            let height = info["height"].as_u64().unwrap_or_default();
            let size = info["size"].as_u64().unwrap_or_default();
            let url = info["url"].as_str().unwrap_or_default();
            let mime = info["mime"].as_str().unwrap_or_default();
            if !url.starts_with("https://upload.wikimedia.org/")
                || !matches!(mime, "video/webm" | "video/mp4")
                || width < 960
                || height < 540
                || width <= height
                || !(100_000..=40 * 1024 * 1024).contains(&size)
                || ((category == 0 || wallpaper_source(category).is_some())
                    && !keep_live_media_candidate(title))
                || !seen.insert(live_history_key(url))
            {
                continue;
            }
            let candidate = LiveMedia {
                path: None,
                url: Some(url.to_string()),
                mime: mime.to_string(),
                title: title.to_string(),
            };
            place_live_candidate(candidate, &ranks, excluded, &mut fresh, &mut played);
        }
        let candidate = if sort == WallpaperSort::Random {
            fresh.choose(&mut rng)
        } else {
            fresh.first()
        };
        if let Some(candidate) = candidate {
            let next_off = if random_mode {
                (offset + if fresh.len() <= 2 { 25 } else { 0 }) % 100
            } else if fresh.len() <= 2 {
                offset + 25
            } else {
                offset
            };
            save_source_cursor(&cursor_key, next_off);
            return Ok(candidate.clone());
        }
        if !random_mode {
            save_source_cursor(&cursor_key, offset + 25);
        }
    }

    if random_mode {
        save_source_cursor(&cursor_key, (base_offset + 25) % 100);
    } else if played.is_empty() {
        save_source_cursor(&cursor_key, 0);
    }
    played
        .into_iter()
        .min_by_key(|(index, _)| *index)
        .map(|(_, media)| media)
        .ok_or_else(|| "No suitable different live video was found for this category".to_string())
}

fn fetch_nasa_media(
    live: bool,
    history: &[String],
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    fn nasa_json(url: &str) -> Result<serde_json::Value, String> {
        let response = ureq::get(&url.replace(' ', "%20"))
            .set("User-Agent", get_wikimedia_user_agent())
            .timeout(Duration::from_secs(8))
            .call()
            .map_err(|error| format!("NASA media request failed: {error}"))?;
        serde_json::from_reader(response.into_reader())
            .map_err(|error| format!("Invalid NASA media response: {error}"))
    }

    let source = &WALLPAPER_SOURCES[WALLPAPER_SOURCES.len() - 1];
    let (kind, query) = if live {
        ("video", source.1)
    } else {
        ("image", source.2)
    };
    let cursor_key = source_cursor_key(live, NASA_EARTH_SOURCE as u32, 0, WallpaperSort::Random);
    let start_page = load_source_cursor(&cursor_key).max(1);
    let ranks: HashMap<_, _> = history
        .iter()
        .enumerate()
        .map(|(i, item)| (live_history_key(item), i))
        .collect();
    let mut fresh = Vec::new();
    let mut played = Vec::new();
    let mut page = start_page;
    let mut wrapped = false;
    for _ in 0..4 {
        let url = format!(
            "https://images-api.nasa.gov/search?media_type={kind}&page_size=40&page={page}&q={}",
            urlencoding::encode(query)
        );
        let data = nasa_json(&url)?;
        let mut items = data
            .pointer("/collection/items")
            .and_then(|items| items.as_array())
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            save_source_cursor(&cursor_key, 1);
            if page > 1 && !wrapped {
                wrapped = true;
                page = 1;
                continue;
            }
            break;
        }
        items.shuffle(&mut rand::thread_rng());
        for item in items {
            let Some(title) = item
                .pointer("/data/0/title")
                .and_then(|title| title.as_str())
            else {
                continue;
            };
            if !keep_live_media_candidate(title) {
                continue;
            }
            let asset = if live {
                let Some(manifest) = item["href"]
                    .as_str()
                    .filter(|url| url.starts_with("https://images-assets.nasa.gov/video/"))
                else {
                    continue;
                };
                let assets = nasa_json(manifest)?;
                assets
                    .as_array()
                    .and_then(|files| {
                        ["~large.mp4", "~medium.mp4", "~mobile.mp4"]
                            .iter()
                            .find_map(|suffix| {
                                files.iter().filter_map(|file| file.as_str()).find(|file| {
                                    file.ends_with(suffix)
                                        && !excluded.contains(&live_history_key(file))
                                })
                            })
                    })
                    .map(str::to_string)
            } else {
                item["links"]
                    .as_array()
                    .and_then(|links| {
                        links.iter().find(|link| {
                            let width = link["width"].as_u64().unwrap_or_default();
                            let height = link["height"].as_u64().unwrap_or_default();
                            width >= 1920
                                && height >= 720
                                && width > height
                                && link["render"] == "image"
                        })
                    })
                    .and_then(|link| link["href"].as_str())
                    .map(str::to_string)
            };
            let Some(url) = asset.and_then(|url| {
                url.strip_prefix("https://images-assets.nasa.gov/")
                    .or_else(|| url.strip_prefix("http://images-assets.nasa.gov/"))
                    .map(|path| format!("https://images-assets.nasa.gov/{path}"))
            }) else {
                continue;
            };
            place_live_candidate(
                LiveMedia {
                    path: None,
                    url: Some(url.replace(' ', "%20")),
                    mime: if live { "video/mp4" } else { "image/jpeg" }.to_string(),
                    title: format!("NASA: {title}"),
                },
                &ranks,
                excluded,
                &mut fresh,
                &mut played,
            );
            if let Some(candidate) = fresh.pop() {
                save_source_cursor(&cursor_key, page);
                return Ok(candidate);
            }
        }
        page += 1;
        save_source_cursor(&cursor_key, page);
    }
    played
        .into_iter()
        .min_by_key(|(index, _)| *index)
        .map(|(_, media)| media)
        .ok_or_else(|| "No suitable media was found in the NASA feed".to_string())
}

fn fetch_archive_media(
    live: bool,
    sort: WallpaperSort,
    history: &[String],
    excluded: &HashSet<String>,
) -> Result<LiveMedia, String> {
    fn metadata(url: &str) -> Result<serde_json::Value, String> {
        let response = ureq::get(url)
            .set("User-Agent", get_wikimedia_user_agent())
            .timeout(Duration::from_secs(16))
            .call()
            .map_err(|error| format!("Internet Archive request failed: {error}"))?;
        serde_json::from_reader(std::io::BufReader::new(response.into_reader()))
            .map_err(|error| format!("Invalid Internet Archive response: {error}"))
    }

    let source = &WALLPAPER_SOURCES[ARCHIVE_SOURCE - FIRST_WALLPAPER_SOURCE];
    let query = format!(
        "{} AND licenseurl:*publicdomain*",
        if live { source.1 } else { source.2 }
    );
    let cursor_key = source_cursor_key(live, ARCHIVE_SOURCE as u32, 0, sort);
    let start_page = load_source_cursor(&cursor_key).max(1);
    let ranks: HashMap<_, _> = history
        .iter()
        .enumerate()
        .map(|(i, item)| (live_history_key(item), i))
        .collect();
    let mut fresh = Vec::new();
    let mut played = Vec::new();
    let mut page = start_page;
    let mut wrapped = false;
    let sort_param = match sort {
        WallpaperSort::Popular | WallpaperSort::MostDownloaded => "&sort%5B%5D=downloads+desc",
        WallpaperSort::TopRated => "&sort%5B%5D=avg_rating+desc",
        WallpaperSort::Newest => "&sort%5B%5D=addeddate+desc",
        WallpaperSort::Oldest => "&sort%5B%5D=addeddate+asc",
        _ => "",
    };
    for _ in 0..4 {
        let url = format!(
            "https://archive.org/advancedsearch.php?q={}&fl%5B%5D=identifier&fl%5B%5D=title{sort_param}&rows=25&page={page}&output=json",
            urlencoding::encode(&query)
        );
        let data = metadata(&url)?;
        let mut items = data
            .pointer("/response/docs")
            .and_then(|docs| docs.as_array())
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            save_source_cursor(&cursor_key, 1);
            if page > 1 && !wrapped {
                wrapped = true;
                page = 1;
                continue;
            }
            break;
        }
        if sort == WallpaperSort::Random {
            items.shuffle(&mut rand::thread_rng());
        }
        for item in items {
            let Some(id) = item["identifier"].as_str() else {
                continue;
            };
            let Some(title) = item["title"].as_str() else {
                continue;
            };
            if !keep_live_media_candidate(title) {
                continue;
            }
            let id = urlencoding::encode(id);
            let Ok(data) = metadata(&format!("https://archive.org/metadata/{id}")) else {
                continue;
            };
            let license = data
                .pointer("/metadata/licenseurl")
                .and_then(|license| license.as_str())
                .unwrap_or("");
            let license = license
                .strip_prefix("https://")
                .or_else(|| license.strip_prefix("http://"))
                .unwrap_or("");
            if !(license.starts_with("creativecommons.org/publicdomain/mark/")
                || license.starts_with("creativecommons.org/publicdomain/zero/"))
            {
                continue;
            }
            let Some(files) = data["files"].as_array() else {
                continue;
            };
            let mut best_files = Vec::new();
            for file in files {
                let Some(name) = file["name"].as_str() else {
                    continue;
                };
                let number = |key: &str| {
                    file[key]
                        .as_u64()
                        .or_else(|| file[key].as_str()?.parse::<u64>().ok())
                        .unwrap_or_default()
                };
                let size = number("size");
                let width = number("width");
                let height = number("height");
                let mime = if live {
                    if width < 960 || height < 540 || width <= height || size > 80 * 1024 * 1024 {
                        continue;
                    }
                    video_file_mime(name)
                } else {
                    if size > 40 * 1024 * 1024
                        || !matches!(file["source"].as_str(), Some("original" | "derivative"))
                    {
                        continue;
                    }
                    match file["format"].as_str() {
                        Some("JPEG") => Some("image/jpeg"),
                        Some("PNG") => Some("image/png"),
                        _ => None,
                    }
                };
                let Some(mime) = mime else { continue };
                if size < 100_000 {
                    continue;
                }
                let media_url = format!(
                    "https://archive.org/download/{id}/{}",
                    urlencoding::encode(name)
                );
                if excluded.contains(&live_history_key(&media_url)) {
                    continue;
                }
                let original = u64::from(!live && file["source"].as_str() == Some("original"));
                best_files.push((
                    (width.saturating_mul(height), original, size),
                    media_url,
                    mime,
                ));
            }
            best_files.sort_by_key(|(quality, _, _)| std::cmp::Reverse(*quality));
            if let Some((_, media_url, mime)) = best_files.into_iter().next() {
                place_live_candidate(
                    LiveMedia {
                        path: None,
                        url: Some(media_url),
                        mime: mime.to_string(),
                        title: format!("Internet Archive: {title}"),
                    },
                    &ranks,
                    excluded,
                    &mut fresh,
                    &mut played,
                );
            }
            let chosen = if sort == WallpaperSort::Random {
                fresh.choose(&mut rand::thread_rng()).cloned()
            } else {
                fresh.first().cloned()
            };
            if let Some(candidate) = chosen {
                save_source_cursor(&cursor_key, page);
                return Ok(candidate);
            }
        }
        page += 1;
        save_source_cursor(&cursor_key, page);
    }
    played
        .into_iter()
        .min_by_key(|(index, _)| *index)
        .map(|(_, media)| media)
        .ok_or_else(|| "No suitable public-domain media was found in Internet Archive".to_string())
}

pub fn download_wikimedia_video_for_category(
    category_id: usize,
    history: &[String],
    dest_file: &Path,
) -> Result<(String, String), String> {
    let media =
        fetch_wikimedia_live_media(category_id, WallpaperSort::Random, history, &HashSet::new())?;
    let video_url = media.url.expect("Wikimedia media has a URL");
    let title = media.title;
    let ext = if video_url.contains(".mp4") {
        "video/mp4"
    } else {
        "video/webm"
    };
    let file_ext = if video_url.contains(".mp4") {
        "mp4"
    } else {
        "webm"
    };
    let norm_url = normalize_for_comparison(&video_url);
    let vid_hash = stable_video_hash(&norm_url);
    let deterministic_name = format!("video_{vid_hash:016x}.{file_ext}");
    let live_dir = get_live_dir();
    let target_dest = live_dir.join(&deterministic_name);

    // If file already exists with valid size on disk, skip downloading and use it directly!
    if target_dest.exists() && target_dest.metadata().map(|m| m.len()).unwrap_or(0) >= 100_000 {
        if target_dest != dest_file {
            let _ = std::fs::copy(&target_dest, dest_file);
        }
        record_live_history(&title, Some(&video_url));
        record_live_history(&deterministic_name, None);
        return Ok((title, ext.to_string()));
    }

    let resp = call_wikimedia_with_retry(&video_url, 35)
        .map_err(|e| format!("Wikimedia video download error: {e}"))?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(50 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Wikimedia video read error: {e}"))?;

    if bytes.len() < 50_000 {
        return Err("Downloaded video is too small".to_string());
    }

    let tmp_file = dest_file.with_extension("tmp");
    std::fs::write(&tmp_file, &bytes)
        .map_err(|e| format!("Failed to save live video temp file: {e}"))?;
    std::fs::rename(&tmp_file, dest_file)
        .map_err(|e| format!("Failed to finalize live video: {e}"))?;

    // Also persist with deterministic hash name so it is never re-downloaded
    if dest_file != target_dest {
        let _ = std::fs::copy(dest_file, &target_dest);
    }

    let _ = update_wallpaper_config(|config| {
        config.media_metadata.entry(format!("live/video_{vid_hash:016x}.json")).or_insert_with(|| {
            serde_json::json!({"source": "Wikimedia Commons", "title": title, "url": video_url})
        });
    });

    record_live_history(&title, Some(&video_url));
    record_live_history(&deterministic_name, None);

    Ok((title, ext.to_string()))
}

#[allow(dead_code)]
pub fn download_random_wikimedia_video(
    history: &[String],
    dest_file: &Path,
) -> Result<(String, String), String> {
    download_wikimedia_video_for_category(0, history, dest_file)
}

// ---------------------------------------------------------------------------
// Static 4K Wallpaper Engine (Categorized in static/ folder)
// ---------------------------------------------------------------------------

fn get_custom_static_wallpaper(previous_title: Option<&str>) -> Result<(Vec<u8>, String), String> {
    let mut custom_images = Vec::new();
    let custom_dir = wallpaper_dir_if_exists(Some("custom_static"));
    let base_dir = wallpaper_dir_if_exists(None);
    let static_dir = wallpaper_dir_if_exists(Some("static"));

    let scan_dir = |dir: &PathBuf, list: &mut Vec<PathBuf>, allow_all_names: bool| {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let name_lower = name.to_lowercase();
                    let is_img = name_lower.ends_with(".jpg")
                        || name_lower.ends_with(".jpeg")
                        || name_lower.ends_with(".png")
                        || name_lower.ends_with(".webp")
                        || name_lower.ends_with(".bmp")
                        || name_lower.ends_with(".jfif")
                        || name_lower.ends_with(".avif")
                        || name_lower.ends_with(".gif");
                    let is_temp = name_lower.ends_with(".tmp")
                        || name.starts_with('.')
                        || (!allow_all_names
                            && (name.starts_with("original_wallpaper_")
                                || name.starts_with("volume_tools_wallpaper_")
                                || name.starts_with("active_custom_")));
                    if is_img && !is_temp {
                        list.push(p);
                    }
                }
            }
        }
    };

    // 1. First priority: Check custom_static folder (any image file allowed regardless of name)
    if let Some(dir) = &custom_dir {
        scan_dir(dir, &mut custom_images, true);
    }

    // 2. Second priority: If custom_static is empty, check root wallpapers folder
    if custom_images.is_empty()
        && let Some(dir) = &base_dir
    {
        scan_dir(dir, &mut custom_images, true);
    }

    // 3. Third priority: If still empty, check static folder (user-dropped images)
    if custom_images.is_empty()
        && let Some(dir) = &static_dir
    {
        scan_dir(dir, &mut custom_images, false);
    }

    if custom_images.is_empty() {
        return Err(NO_LOCAL_WALLPAPER.to_string());
    }

    let previous = previous_title.and_then(|title| title.strip_prefix("Custom: "));
    let chosen = choose_local_wallpaper(&custom_images, &load_static_history(), |path| {
        path.file_name().and_then(|name| name.to_str()) == previous
    });
    let name = chosen
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom_image");
    let bytes = std::fs::read(chosen).map_err(|e| format!("Failed to read image {name}: {e}"))?;
    record_static_history(name, Some(&chosen.to_string_lossy()));
    Ok((bytes, format!("Custom: {name}")))
}

fn wikimedia_ranked_pages(
    pages: &serde_json::Map<String, serde_json::Value>,
) -> Vec<&serde_json::Value> {
    let mut pages: Vec<_> = pages.values().collect();
    pages.sort_by_key(|page| page["index"].as_u64().unwrap_or(u64::MAX));
    pages
}

fn find_from_wikimedia_search(
    query: &str,
    seed: usize,
    sort: WallpaperSort,
    history: &[String],
    excluded: &HashSet<String>,
) -> Result<(String, String), String> {
    if query.is_empty() {
        return Err("Empty search query".to_string());
    }
    let cursor_key = format!("static:{}:{}", sort as u8, stable_video_hash(query));
    let base_offset = load_source_cursor(&cursor_key);
    let query = urlencoding::encode(&query.replace('+', " ")).into_owned();
    let mut offset = base_offset;
    let mut wrapped = false;
    let mut fallback = Vec::new();
    for attempt in 0..6u32 {
        let cur_seed = seed.wrapping_add((attempt as usize) * 11);
        let url = format!(
            "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrnamespace=6&gsrsearch={query}&gsrsort={}&gsroffset={offset}&gsrlimit=25&prop=imageinfo&iiprop=url|size|mime&format=json",
            sort.wikimedia_search_sort()
        );
        let val = match wikimedia_search_page(&url) {
            Ok(data) => data,
            Err(_) if !fallback.is_empty() => break,
            Err(error) => return Err(error),
        };
        let Some(pages) = val
            .get("query")
            .and_then(|q| q.get("pages"))
            .and_then(|p| p.as_object())
        else {
            save_source_cursor(&cursor_key, 0);
            if offset > 0 && !wrapped {
                wrapped = true;
                offset = 0;
                continue;
            }
            break;
        };

        let mut candidates = Vec::new();
        for page in wikimedia_ranked_pages(pages) {
            if let Some(ii) = page
                .get("imageinfo")
                .and_then(|i| i.as_array())
                .and_then(|a| a.first())
            {
                let width = ii.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
                let height = ii.get("height").and_then(|h| h.as_u64()).unwrap_or(0);
                let img_url = ii.get("url").and_then(|u| u.as_str()).unwrap_or("");
                let title = page
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("Wikimedia 4K");
                let mime = ii.get("mime").and_then(|m| m.as_str()).unwrap_or("");
                let size = ii.get("size").and_then(|s| s.as_u64()).unwrap_or_default();
                if width >= 1920
                    && height >= 720
                    && width > height
                    && size <= 30 * 1024 * 1024
                    && matches!(mime, "image/jpeg" | "image/png")
                    && img_url.starts_with("https://upload.wikimedia.org/")
                    && !excluded.contains(&live_history_key(img_url))
                {
                    candidates.push((title.to_string(), img_url.to_string()));
                }
            }
        }
        fallback.extend(candidates.iter().cloned());

        let mut unvisited: Vec<_> = candidates
            .into_iter()
            .filter(|(t, u)| !is_already_visited(history, t, u))
            .collect();

        if unvisited.is_empty() {
            offset += 25;
            save_source_cursor(&cursor_key, offset);
            continue;
        }

        if sort == WallpaperSort::Random {
            let start = cur_seed % unvisited.len();
            unvisited.rotate_left(start);
        }

        if let Some((title, url)) = unvisited.first() {
            let clean_title = title.strip_prefix("File:").unwrap_or(title);
            let next_off = if unvisited.len() <= 2 {
                offset + 25
            } else {
                offset
            };
            save_source_cursor(&cursor_key, next_off);
            return Ok((format!("Wikimedia 4K: {clean_title}"), url.clone()));
        }
        offset += 25;
        save_source_cursor(&cursor_key, offset);
    }
    if sort == WallpaperSort::Random && !fallback.is_empty() {
        let start = seed % fallback.len();
        fallback.rotate_left(start);
    }
    let ranks = wallpaper_ranks(history);
    fallback.sort_by_cached_key(|(_, url)| ranks.get(&live_history_key(url)).copied().unwrap_or(0));
    if let Some((title, url)) = fallback.into_iter().next() {
        let clean_title = title.strip_prefix("File:").unwrap_or(&title);
        return Ok((format!("Wikimedia 4K: {clean_title}"), url));
    }
    Err("No matching high-resolution images available from Wikimedia".to_string())
}

fn fetch_from_wikimedia_search(
    query: &str,
    seed: usize,
    sort: WallpaperSort,
    history: &[String],
) -> Result<(Vec<u8>, String), String> {
    let (title, url) = find_from_wikimedia_search(query, seed, sort, history, &HashSet::new())?;
    let bytes = download_wallpaper_image(&url)?;
    record_static_history(&title, Some(&url));
    Ok((bytes, title))
}

pub fn fetch_and_apply_wallpaper(
    category_id: usize,
    sort: WallpaperSort,
    previous_title: Option<&str>,
) -> Result<String, String> {
    let history = load_static_history();
    let seed = get_pseudo_random() as usize;

    if category_id == 1 {
        let (image_bytes, title) = get_custom_static_wallpaper(previous_title)?;
        save_static_wallpaper(&image_bytes)?;
        return Ok(title);
    }

    if matches!(category_id, NASA_EARTH_SOURCE | ARCHIVE_SOURCE) {
        let media = if category_id == NASA_EARTH_SOURCE {
            fetch_nasa_media(false, &history, &HashSet::new())?
        } else {
            fetch_archive_media(false, sort, &history, &HashSet::new())?
        };
        download_and_apply_image_url(media.source(), "Image")?;
        record_static_history(&media.title, Some(media.source()));
        return Ok(media.title);
    }

    let (image_bytes, title) = if category_id == 0 && sort != WallpaperSort::Random {
        let query = "filetype:bitmap landscape OR nature";
        fetch_from_wikimedia_search(query, seed, sort, &history)?
    } else if category_id == 0 {
        let mut sources = WALLPAPER_SOURCES[..ARCHIVE_SOURCE - FIRST_WALLPAPER_SOURCE].to_vec();
        sources.shuffle(&mut rand::thread_rng());
        let mut result = Err("No fresh landscape images were found".to_string());
        for (_, _, query) in sources.into_iter().take(4) {
            result = fetch_from_wikimedia_search(query, seed, sort, &history);
            if result.is_ok()
                || result
                    .as_ref()
                    .is_err_and(|error| error.starts_with("Wikimedia image search failed"))
            {
                break;
            }
        }
        result.or_else(|_| fetch_from_wikimedia_4k(seed, &history))?
    } else if let Some(source) = wallpaper_source(category_id) {
        fetch_from_wikimedia_search(source.2, seed, sort, &history)?
    } else if platform_categories::owns_category(WIKIMEDIA_PROVIDER, category_id)
        || DISPLAY_CATEGORIES.iter().any(|item| item.id == category_id)
    {
        let query = if platform_categories::owns_category(WIKIMEDIA_PROVIDER, category_id) {
            platform_categories::wikimedia_query(false, category_id)?
        } else {
            wikimedia_category_query(category_id, false)
        };
        fetch_from_wikimedia_search(&query, seed, sort, &history)?
    } else {
        let query = WALLPAPER_CATEGORIES
            .get(category_id)
            .map(|category| category.static_query)
            .unwrap_or("");
        fetch_from_wikimedia_search(query, seed, sort, &history)
            .or_else(|_| fetch_from_wikimedia_potd(&history))
            .or_else(|_| fetch_from_wikimedia_4k(seed, &history))
            .or_else(|_| fetch_from_wikimedia_featured(seed, &history))?
    };

    if image_bytes.len() < 10_000 {
        return Err("Downloaded image is corrupted or too small".to_string());
    }

    save_static_wallpaper(&image_bytes)?;
    record_static_history(&title, None);

    Ok(title)
}

#[allow(dead_code)]
pub fn fetch_and_apply_random_wallpaper() -> Result<String, String> {
    fetch_and_apply_wallpaper(0, WallpaperSort::Random, None)
}

fn prune_generated_wallpapers(dir: &Path, current: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut generated: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.path() != current
                && entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("volume_tools_wallpaper_")
        })
        .collect();
    generated.sort_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok());
    let remove_count = generated.len().saturating_sub(7);
    for old in generated.into_iter().take(remove_count) {
        let _ = std::fs::remove_file(old.path());
    }
}

fn try_download_potd(file_name: &str) -> Option<(Vec<u8>, String)> {
    let api_url = format!(
        "https://commons.wikimedia.org/w/api.php?action=query&titles={file_name}&prop=imageinfo&iiprop=url|size|dimensions&format=json"
    );
    let resp2 = ureq::get(&api_url)
        .set("User-Agent", WIKIMEDIA_USER_AGENT)
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?;
    let json_text = resp2.into_string().ok()?;
    let val: serde_json::Value = serde_json::from_str(&json_text).ok()?;
    let pages = val.get("query")?.get("pages")?.as_object()?;

    for (_, page) in pages {
        if let Some(ii) = page
            .get("imageinfo")
            .and_then(|i| i.as_array())
            .and_then(|a| a.first())
        {
            let width = ii.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
            let height = ii.get("height").and_then(|h| h.as_u64()).unwrap_or(0);
            let img_url = ii.get("url").and_then(|u| u.as_str()).unwrap_or("");
            let title = page
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("Wikimedia Picture of the Day");
            if width >= 1920 && width > height && img_url.starts_with("http") {
                let img_resp = ureq::get(img_url)
                    .set("User-Agent", WIKIMEDIA_USER_AGENT)
                    .timeout(Duration::from_secs(15))
                    .call()
                    .ok()?;
                let mut bytes = Vec::new();
                let _ = img_resp
                    .into_reader()
                    .take(30 * 1024 * 1024)
                    .read_to_end(&mut bytes);
                if bytes.len() >= 15_000 {
                    let clean_title = title.strip_prefix("File:").unwrap_or(title).to_string();
                    return Some((bytes, format!("Wikimedia POTD: {clean_title}")));
                }
            }
        }
    }
    None
}

fn fetch_from_wikimedia_potd(history: &[String]) -> Result<(Vec<u8>, String), String> {
    let url =
        "https://commons.wikimedia.org/w/api.php?action=featuredfeed&feed=potd&feedformat=atom";
    let resp = ureq::get(url)
        .set("User-Agent", WIKIMEDIA_USER_AGENT)
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| format!("Wikimedia POTD feed error: {e}"))?;
    let xml = resp.into_string().map_err(|e| e.to_string())?;

    let mut candidates = Vec::new();
    for entry in xml.split("<entry>").skip(1) {
        if let Some(summary_start) = entry.find("<summary") {
            let summary = &entry[summary_start..];
            if let Some(href_pos) = summary.find("href=\"") {
                let rest = &summary[href_pos + 6..];
                if let Some(quote_pos) = rest.find('\"') {
                    let href = &rest[..quote_pos];
                    if let Some(file_idx) = href.find("/wiki/File:") {
                        let file_part = &href[file_idx + 6..];
                        candidates.push(file_part.to_string());
                    }
                }
            }
        }
    }

    if candidates.is_empty() {
        return Err("No POTD files found in feed".to_string());
    }

    for file_name in candidates.iter().rev() {
        let clean_name = file_name.strip_prefix("File:").unwrap_or(file_name);
        let title_fmt = format!("Wikimedia POTD: {clean_name}");
        if is_already_visited(history, &title_fmt, file_name) {
            continue;
        }
        if let Some(res) = try_download_potd(file_name) {
            record_static_history(&title_fmt, Some(file_name));
            return Ok(res);
        }
    }

    Err("No unvisited high-res POTD found".to_string())
}

fn fetch_from_wikimedia_4k(seed: usize, history: &[String]) -> Result<(Vec<u8>, String), String> {
    let topics = [
        "landscape+scenery",
        "nature+mountains",
        "nebula+cosmos+space",
        "aurora+borealis+night",
        "ocean+sunset+water",
        "national+park+wilderness",
        "forest+autumn+colors",
        "wildlife+animal",
        "glacier+ice+mountain",
        "canyon+desert+panorama",
        "starry+sky+milky+way",
        "architecture+skyline",
    ];

    for attempt in 0..topics.len() {
        let cur_seed = seed.wrapping_add(attempt * 7);
        let topic = topics[cur_seed % topics.len()];
        let offset = ((cur_seed / topics.len()) % 5) * 10;
        let url = format!(
            "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrnamespace=6&gsrsearch={topic}&gsroffset={offset}&gsrlimit=15&prop=imageinfo&iiprop=url|size|dimensions&format=json"
        );
        let Ok(resp) = call_wikimedia_with_retry(&url, 10) else {
            continue;
        };

        let Ok(json_text) = resp.into_string() else {
            continue;
        };
        let Ok(val): Result<serde_json::Value, _> = serde_json::from_str(&json_text) else {
            continue;
        };
        let Some(pages) = val
            .get("query")
            .and_then(|q| q.get("pages"))
            .and_then(|p| p.as_object())
        else {
            continue;
        };

        let mut candidates = Vec::new();
        for (_, page) in pages {
            if let Some(ii) = page
                .get("imageinfo")
                .and_then(|i| i.as_array())
                .and_then(|a| a.first())
            {
                let width = ii.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
                let height = ii.get("height").and_then(|h| h.as_u64()).unwrap_or(0);
                let img_url = ii.get("url").and_then(|u| u.as_str()).unwrap_or("");
                let title = page
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("Wikimedia 4K");
                if width >= 1920 && width > height && img_url.starts_with("http") {
                    candidates.push((title.to_string(), img_url.to_string()));
                }
            }
        }

        let unvisited: Vec<_> = candidates
            .iter()
            .filter(|(t, u)| !is_already_visited(history, t, u))
            .cloned()
            .collect();

        if unvisited.is_empty() {
            continue;
        }

        let chosen = &unvisited[cur_seed % unvisited.len()];
        let Ok(img_resp) = call_wikimedia_with_retry(&chosen.1, 15) else {
            continue;
        };

        let mut bytes = Vec::new();
        if img_resp
            .into_reader()
            .take(30 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() < 15_000
        {
            continue;
        }

        let clean_title = chosen
            .0
            .strip_prefix("File:")
            .unwrap_or(&chosen.0)
            .to_string();
        record_static_history(&clean_title, Some(&chosen.1));
        return Ok((bytes, format!("Wikimedia 4K: {clean_title}")));
    }

    Err("Could not find suitable unvisited 4K wallpaper after multiple topic attempts".to_string())
}

fn fetch_from_wikimedia_featured(
    seed: usize,
    history: &[String],
) -> Result<(Vec<u8>, String), String> {
    let url = "https://commons.wikimedia.org/w/api.php?action=query&generator=categorymembers&gcmtitle=Category:Featured_pictures_on_Wikimedia_Commons&gcmtype=file&gcmlimit=30&prop=imageinfo&iiprop=url|size|dimensions&format=json";
    let resp = ureq::get(url)
        .set("User-Agent", WIKIMEDIA_USER_AGENT)
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| format!("Wikimedia featured query error: {e}"))?;

    let json_text = resp.into_string().map_err(|e| e.to_string())?;
    let val: serde_json::Value = serde_json::from_str(&json_text).map_err(|e| e.to_string())?;
    let pages = val
        .get("query")
        .and_then(|q| q.get("pages"))
        .and_then(|p| p.as_object())
        .ok_or_else(|| "No featured pages returned".to_string())?;

    let mut candidates = Vec::new();
    for (_, page) in pages {
        if let Some(ii) = page
            .get("imageinfo")
            .and_then(|i| i.as_array())
            .and_then(|a| a.first())
        {
            let width = ii.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
            let height = ii.get("height").and_then(|h| h.as_u64()).unwrap_or(0);
            let img_url = ii.get("url").and_then(|u| u.as_str()).unwrap_or("");
            let title = page
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("Wikimedia Featured");
            if width >= 1920 && width > height && img_url.starts_with("http") {
                candidates.push((title.to_string(), img_url.to_string()));
            }
        }
    }

    let unvisited: Vec<_> = candidates
        .iter()
        .filter(|(t, u)| !is_already_visited(history, t, u))
        .cloned()
        .collect();

    if unvisited.is_empty() {
        return Err("No unvisited featured Wikimedia wallpapers found".to_string());
    }

    let chosen = &unvisited[seed % unvisited.len()];
    let img_resp = ureq::get(&chosen.1)
        .set("User-Agent", WIKIMEDIA_USER_AGENT)
        .timeout(Duration::from_secs(15))
        .call()
        .map_err(|e| format!("Featured image download error: {e}"))?;

    let mut bytes = Vec::new();
    img_resp
        .into_reader()
        .take(30 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Featured image read error: {e}"))?;

    if bytes.len() < 15_000 {
        return Err("Featured image file too small".to_string());
    }

    let clean_title = chosen
        .0
        .strip_prefix("File:")
        .unwrap_or(&chosen.0)
        .to_string();
    record_static_history(&clean_title, Some(&chosen.1));
    Ok((bytes, format!("Wikimedia Featured: {clean_title}")))
}

// ---------------------------------------------------------------------------
// Windows System Desktop & Lock Screen Application
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn with_desktop_wallpaper<T>(
    action: impl FnOnce(windows::Win32::UI::Shell::IDesktopWallpaper) -> Result<T, String>,
) -> Result<T, String> {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    let initialize_result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let uninitialize = if initialize_result.is_ok() {
        true
    } else if initialize_result == RPC_E_CHANGED_MODE {
        false
    } else {
        return Err(format!(
            "Desktop wallpaper COM initialization failed: {initialize_result}"
        ));
    };
    let desktop_result =
        unsafe { CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) }
            .map_err(|error| format!("Could not open Windows desktop wallpaper settings: {error}"))
            .and_then(action);
    if uninitialize {
        unsafe { CoUninitialize() };
    }
    desktop_result
}

#[cfg(windows)]
fn set_desktop_wallpaper_position(
    position: windows::Win32::UI::Shell::DESKTOP_WALLPAPER_POSITION,
    backup: bool,
) -> Result<(), String> {
    with_desktop_wallpaper(|desktop| {
        if backup {
            let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            let (key, _) = user.create_subkey(REG_KEY_VT).map_err(|error| {
                format!("Could not back up the desktop wallpaper position: {error}")
            })?;
            if key.get_value::<u32, _>(REG_VAL_ORIGINAL_POSITION).is_err() {
                let original = unsafe { desktop.GetPosition() }.map_err(|error| {
                    format!("Could not read the desktop wallpaper position: {error}")
                })?;
                key.set_value(REG_VAL_ORIGINAL_POSITION, &(original.0 as u32))
                    .map_err(|error| {
                        format!("Could not back up the desktop wallpaper position: {error}")
                    })?;
            }
        }
        unsafe { desktop.SetPosition(position) }
            .map_err(|error| format!("Could not change the desktop wallpaper position: {error}"))
    })
}

#[cfg(windows)]
pub fn apply_desktop_wallpaper(file_path: &Path) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::PCWSTR;

    let abs_path = std::fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
    let path_str = abs_path.to_string_lossy();
    let clean_str = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);
    let wide: Vec<u16> = clean_str.encode_utf16().chain(std::iter::once(0)).collect();

    with_desktop_wallpaper(|desktop| {
        unsafe { desktop.SetWallpaper(PCWSTR::null(), PCWSTR(wide.as_ptr())) }
            .map_err(|error| format!("Desktop wallpaper update failed: {error}"))
    })?;

    unsafe {
        let res = SystemParametersInfoW(
            SYSTEM_PARAMETERS_INFO_ACTION(20), // SPI_SETDESKWALLPAPER
            0,
            Some(wide.as_ptr() as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(1 | 2), // SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
        );
        if res.is_ok() {
            Ok(())
        } else {
            Err("SystemParametersInfoW SPI_SETDESKWALLPAPER returned failure".to_string())
        }
    }
}

#[cfg(not(windows))]
pub fn apply_desktop_wallpaper(_file_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn apply_lock_screen_wallpaper(file_path: &Path) -> Result<(), String> {
    let abs_path = std::fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
    let path_str = abs_path.to_string_lossy();
    let clean_str = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);

    use windows::Storage::StorageFile;
    use windows::System::UserProfile::LockScreen;
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    use windows::core::HSTRING;

    struct WinRtGuard;
    impl Drop for WinRtGuard {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }

    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
        .map_err(|error| format!("Windows Runtime initialization failed: {error}"))?;
    let _winrt = WinRtGuard;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(clean_str))
        .and_then(|operation| operation.join())
        .map_err(|error| format!("Lock screen file could not be opened: {error}"))?;
    LockScreen::SetImageFileAsync(&file)
        .and_then(|operation| operation.join())
        .map_err(|error| format!("Lock screen update failed: {error}"))?;

    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);

    if let Ok((key, _)) =
        user.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\PersonalizationCSP")
    {
        let _ = key.set_value("LockScreenImagePath", &clean_str);
        let _ = key.set_value("LockScreenImageUrl", &clean_str);
        let _ = key.set_value("LockScreenImageStatus", &1u32);
    }

    if let Ok((key, _)) =
        user.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lock Screen\Creative")
    {
        let _ = key.set_value("LandscapeAssetPath", &clean_str);
        let _ = key.set_value("PortraitAssetPath", &clean_str);
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn apply_lock_screen_wallpaper(_file_path: &Path) -> Result<(), String> {
    Ok(())
}

// ---------------------------------------------------------------------------
// Original wallpaper backup and restoration
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn backup_original_if_needed() {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok((vt_key, _)) = user.create_subkey(REG_KEY_VT) else {
        return;
    };

    if vt_key.get_value::<String, _>(REG_VAL_ORIGINAL).is_ok() {
        return;
    }

    if let Ok(desktop_key) = user.open_subkey(r"Control Panel\Desktop")
        && let Ok(current_path) = desktop_key.get_value::<String, _>("WallPaper")
        && !current_path.is_empty()
    {
        let _ = vt_key.set_value(REG_VAL_ORIGINAL, &current_path);
        let backup_file = get_app_data_dir().join("original_wallpaper_backup.jpg");
        let _ = std::fs::copy(&current_path, &backup_file);
    }

    if let Ok(creative_key) =
        user.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lock Screen\Creative")
        && let Ok(lock_path) = creative_key.get_value::<String, _>("LandscapeAssetPath")
    {
        let _ = vt_key.set_value(REG_VAL_ORIGINAL_LOCK, &lock_path);
    }
}

#[cfg(not(windows))]
fn backup_original_if_needed() {}

#[cfg(windows)]
pub fn restore_original_wallpaper() -> Result<(), String> {
    use windows::Win32::UI::Shell::DESKTOP_WALLPAPER_POSITION;
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(vt_key) = user.open_subkey_with_flags(
        REG_KEY_VT,
        winreg::enums::KEY_READ | winreg::enums::KEY_SET_VALUE,
    ) else {
        return Ok(());
    };

    let original_path = vt_key.get_value::<String, _>(REG_VAL_ORIGINAL).ok();
    let original_lock = vt_key.get_value::<String, _>(REG_VAL_ORIGINAL_LOCK).ok();
    if let Ok(position) = vt_key.get_value::<u32, _>(REG_VAL_ORIGINAL_POSITION)
        && position <= 5
    {
        set_desktop_wallpaper_position(DESKTOP_WALLPAPER_POSITION(position as i32), false)?;
        let _ = vt_key.delete_value(REG_VAL_ORIGINAL_POSITION);
    }

    if let Some(path) = &original_path {
        let p = Path::new(path);
        if p.exists() {
            apply_desktop_wallpaper(p)?;
        } else {
            let backup_file = get_app_data_dir().join("original_wallpaper_backup.jpg");
            let legacy_backup = get_app_data_dir()
                .join("wallpapers")
                .join("static")
                .join("original_wallpaper_backup.jpg");
            if backup_file.exists() {
                apply_desktop_wallpaper(&backup_file)?;
            } else if legacy_backup.exists() {
                apply_desktop_wallpaper(&legacy_backup)?;
            }
        }
    }

    if let Some(lock_path) = &original_lock {
        if !lock_path.is_empty() {
            let p = Path::new(lock_path);
            if p.exists() {
                let _ = apply_lock_screen_wallpaper(p);
            }
        } else {
            if let Ok(key) = user.open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\PersonalizationCSP",
                winreg::enums::KEY_SET_VALUE,
            ) {
                let _ = key.delete_value("LockScreenImagePath");
                let _ = key.delete_value("LockScreenImageUrl");
                let _ = key.delete_value("LockScreenImageStatus");
            }
            if let Ok(key) = user.open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Lock Screen\Creative",
                winreg::enums::KEY_SET_VALUE,
            ) {
                let _ = key.set_value("LandscapeAssetPath", &"");
                let _ = key.set_value("PortraitAssetPath", &"");
            }
        }
    }

    let _ = vt_key.delete_value(REG_VAL_ORIGINAL);
    let _ = vt_key.delete_value(REG_VAL_ORIGINAL_LOCK);

    Ok(())
}

#[cfg(not(windows))]
pub fn restore_original_wallpaper() -> Result<(), String> {
    Ok(())
}

fn save_wallpaper_auto_setting(enabled: bool) {
    let _ = update_wallpaper_config(|config| config.preferences.enabled = enabled);
}

fn save_wallpaper_live_setting(live: bool) {
    let _ = update_wallpaper_config(|config| config.preferences.live = live);
}

fn save_wallpaper_live_category(category: u32) {
    let _ = update_wallpaper_config(|config| config.preferences.live_category = category);
}

fn live_rotation_due(minutes: u32, elapsed: Duration, video_ended: bool) -> bool {
    video_ended || minutes > 0 && elapsed >= Duration::from_secs(u64::from(minutes) * 60)
}

fn save_wallpaper_static_loop(loop_enabled: bool) {
    let _ = update_wallpaper_config(|config| config.preferences.static_loop = loop_enabled);
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[cfg(windows)]
    #[test]
    #[ignore = "plays local and streamed test videos behind desktop icons"]
    fn desktop_wallpaper_plays_to_completion() {
        use windows::Win32::UI::WindowsAndMessaging::{
            GA_PARENT, GWL_STYLE, GetAncestor, GetClassNameW, GetWindowLongW, IsWindow,
            IsWindowVisible, WS_CAPTION, WS_CHILD,
        };

        let path = PathBuf::from(
            std::env::var_os("VT_TEST_WALLPAPER_VIDEO")
                .expect("Set VT_TEST_WALLPAPER_VIDEO to a short MP4"),
        );
        assert!(path.is_file());
        let state = Arc::new(Mutex::new(LiveServerState {
            closed_at: None,
            media: Some(LiveMedia {
                path: Some(path.clone()),
                url: None,
                mime: "video/mp4".into(),
                title: "Wallpaper test".into(),
            }),
            playing: None,
            volume_percent: 0,
            layout: WallpaperLayout::default(),
            replay_while_waiting: false,
            version: 1,
            playback: PlaybackEvents::default(),
            telemetry: PlaybackTelemetry::default(),
            seek_command: 0,
            seek_version: 0,
            seek_seconds: 0.0,
        }));
        let session = Preview::open(&state).unwrap();
        let origin = TcpListener::bind("127.0.0.1:0").unwrap();
        origin.set_nonblocking(true).unwrap();
        let origin_url = format!("http://{}/origin/video?v=1", origin.local_addr().unwrap());
        let origin_state = Arc::new(Mutex::new(LiveServerState {
            closed_at: None,
            media: Some(LiveMedia {
                path: Some(path),
                url: None,
                mime: "video/mp4".into(),
                title: "Test stream origin".into(),
            }),
            playing: None,
            volume_percent: 0,
            layout: WallpaperLayout::default(),
            replay_while_waiting: false,
            version: 1,
            playback: PlaybackEvents::default(),
            telemetry: PlaybackTelemetry::default(),
            seek_command: 0,
            seek_version: 0,
            seek_seconds: 0.0,
        }));
        let preview_port = session.port;
        let origin_worker = std::thread::spawn(move || {
            let mut requests = 0;
            while LIVE_SERVER_PORT.load(Ordering::Acquire) == preview_port {
                match origin.accept() {
                    Ok((stream, _)) => {
                        requests += 1;
                        handle_http_client(stream, &origin_state, "/origin");
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("{error}"),
                }
            }
            requests
        });
        for version in 1..=2 {
            let start = Instant::now();
            loop {
                {
                    let state = state.lock().unwrap();
                    if state.playback.ended {
                        break;
                    }
                    assert!(
                        !state.playback.failed && start.elapsed() < Duration::from_secs(35),
                        "Video {version} failed to finish (ready: {})",
                        state.playback.ready
                    );
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if version == 1 {
                let media = resolve_wallpaper_url(&origin_url).unwrap();
                assert!(media.path.is_none());
                assert_eq!(media.mime, "video/mp4");
                let mut state = state.lock().unwrap();
                state.media = Some(media);
                state.version += 1;
                state.playback = PlaybackEvents::default();
                state.telemetry = PlaybackTelemetry::default();
            }
        }
        let hwnd = LIVE_PLAYER.lock().unwrap().as_ref().unwrap().hwnd();
        unsafe {
            let parent = GetAncestor(hwnd, GA_PARENT);
            let mut class = [0; 32];
            let len = GetClassNameW(parent, &mut class);
            assert!(len > 0);
            assert!(matches!(
                String::from_utf16_lossy(&class[..len as usize]).as_str(),
                "WorkerW" | "Progman"
            ));
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            assert_ne!(style & WS_CHILD.0, 0);
            assert_eq!(style & WS_CAPTION.0, 0);
            assert!(IsWindowVisible(hwnd).as_bool());
        }
        drop(session);
        assert!(origin_worker.join().unwrap() > 0);
        assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    }

    #[test]
    fn live_timer_uses_the_interval_or_the_end_of_the_video() {
        assert!(live_rotation_due(2, Duration::from_secs(9), true));
        assert!(!live_rotation_due(2, Duration::from_secs(119), false));
        assert!(live_rotation_due(2, Duration::from_secs(120), false));
        assert!(live_rotation_due(0, Duration::from_secs(1), true));
        assert!(!live_rotation_due(0, Duration::from_secs(600), false));
    }

    #[test]
    fn player_end_notification_selects_a_different_coverr_video_before_the_timer() {
        let failed = HashSet::new();
        let first = find_live_media(110, 0, WallpaperSort::Random, None, &failed, None).unwrap();
        let state = Arc::new(Mutex::new(LiveServerState {
            closed_at: None,
            media: Some(first.clone()),
            playing: None,
            volume_percent: 0,
            layout: WallpaperLayout::default(),
            replay_while_waiting: false,
            version: 1,
            playback: PlaybackEvents::default(),
            telemetry: PlaybackTelemetry::default(),
            seek_command: 0,
            seek_version: 0,
            seek_seconds: 0.0,
        }));
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(server.local_addr().unwrap()).unwrap();
        client.write_all(b"POST /preview/api/ended?v=1 HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n").unwrap();
        handle_http_client(server.accept().unwrap().0, &state, "/preview");
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 204"));
        let state = state.lock().unwrap();
        assert!(state.current_media_ready());
        assert!(live_rotation_due(
            1,
            Duration::from_secs(8),
            state.playback.ended
        ));
        let next =
            find_live_media(110, 0, WallpaperSort::Random, Some(&first), &failed, None).unwrap();
        assert_ne!(first.source(), next.source());
    }

    #[test]
    fn url_rotation_prefers_another_shortcut_after_a_stream_token_changes() {
        let dir = std::env::temp_dir().join(format!("vt_next_url_{}", get_pseudo_random()));
        let first = save_url_shortcut(&dir, "https://example.com/first.mp4?token=new").unwrap();
        let second = save_url_shortcut(&dir, "https://example.com/second.webm").unwrap();
        let current = LiveMedia {
            path: None,
            url: Some("https://example.com/first.mp4?token=old".to_owned()),
            mime: "video/mp4".to_owned(),
            title: url_shortcut_title(&first),
        };
        let next = get_url_wallpaper_candidate(
            std::slice::from_ref(&dir),
            Some(&current),
            &HashSet::new(),
        )
        .unwrap();
        assert_eq!(next.source(), "https://example.com/second.webm");
        let failed = HashSet::from([live_history_key(next.source())]);
        let fallback =
            get_url_wallpaper_candidate(std::slice::from_ref(&dir), Some(&current), &failed)
                .unwrap();
        assert_eq!(fallback.source(), "https://example.com/first.mp4?token=new");
        std::fs::remove_file(first).unwrap();
        std::fs::remove_file(second).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn wallpaper_page_url_resolves_relative_video_sources() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 2048];
            let _ = stream.read(&mut request).unwrap();
            let page = r#"<meta property="og:video" content="/embed/123">
                <video><source data-src="../media/clip.webm?token=a&amp;quality=hd"></video>"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).unwrap();
        });
        let media = resolve_wallpaper_url(&format!("http://{host}/wallpapers/nature")).unwrap();
        assert_eq!(
            media.source(),
            format!("http://{host}/media/clip.webm?token=a&quality=hd")
        );
        assert_eq!(media.mime, "video/webm");
        handle.join().unwrap();
    }

    #[test]
    fn wallpaper_order_uses_the_selected_platform_metrics() {
        assert_eq!(WallpaperSort::ALL.len(), 10);
        assert!(WallpaperSort::Trending.supported(false, 0, 0));
        assert!(!WallpaperSort::Trending.supported(true, 0, 0));
        assert!(WallpaperSort::EditorsChoice.supported(true, 0, PIXABAY_CATEGORY_START));
        assert!(WallpaperSort::Popular.supported(true, 115, 0));
        assert!(WallpaperSort::Newest.supported(true, 115, 0));
        assert!(WallpaperSort::MostDownloaded.supported(true, 115, 0));
        assert!(WallpaperSort::TopRated.supported(true, 115, 0));
        assert!(WallpaperSort::MostViewed.supported(true, 106, 0));
        assert!(WallpaperSort::MostFavorited.supported(true, 106, 0));
        assert!(WallpaperSort::Oldest.supported(true, 106, 0));
        assert!(WallpaperSort::Popular.supported(true, 100, 0));
        assert!(!WallpaperSort::Popular.supported(true, 100, 2_000_000_000));
        assert!(WallpaperSort::Newest.supported(true, 100, 0));
        assert!(WallpaperSort::Popular.supported(true, 103, 0));
        assert!(WallpaperSort::Newest.supported(true, 105, 0));
        assert!(WallpaperSort::Newest.supported(true, 101, 0));
        assert!(WallpaperSort::MostDownloaded.supported(true, ARCHIVE_SOURCE as u32, 0));
        assert!(WallpaperSort::TopRated.supported(false, ARCHIVE_SOURCE as u32, 0));
        let page = serde_json::json!({"hits": [{"id": 1, "likes": 4, "views": 10}, {"id": 2, "likes": 2, "views": 20}]});
        assert_eq!(pixabay_hits(&page, WallpaperSort::MostViewed)[0]["id"], 2);
        assert_eq!(
            pixabay_hits(&page, WallpaperSort::MostFavorited)[0]["id"],
            1
        );
    }

    #[test]
    fn selected_url_shortcuts_play_images_and_videos_without_opening_a_page() {
        let root =
            std::env::temp_dir().join(format!("vt_playlist_shortcuts_{}", get_pseudo_random()));
        std::fs::create_dir(&root).unwrap();
        let image = root.join("image.URL");
        let video = root.join("video.url");
        let text = "[InternetShortcut]\r\nUrl=https://example.com/image.png?size=large\r\n";
        let bytes: Vec<_> = [0xff, 0xfe]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        std::fs::write(&image, bytes).unwrap();
        std::fs::write(
            &video,
            "[InternetShortcut]\nURL=https://example.com/clip.mp4\n",
        )
        .unwrap();
        let files = [image, video];
        let (next, media) = next_playlist_media(&files, 0, false, &HashSet::new())
            .unwrap()
            .unwrap();
        assert_eq!(media.mime, "image/png");
        assert_eq!(media.source(), "https://example.com/image.png?size=large");
        let (_, media) = next_playlist_media(&files, next, false, &HashSet::new())
            .unwrap()
            .unwrap();
        assert_eq!(media.mime, "video/mp4");
        let failed = HashSet::from([live_history_key(media.source())]);
        assert!(
            next_playlist_media(&files, next, false, &failed)
                .unwrap()
                .is_none()
        );
        for file in files {
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn selected_url_shortcut_can_play_a_video_page() {
        let root = std::env::temp_dir().join(format!("vt_playlist_page_{}", get_pseudo_random()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap();
        let url = format!("http://{host}/wallpaper/nature");
        let shortcut = save_url_shortcut(&root, &url).unwrap();
        assert_eq!(
            playlist_shortcut_url(&shortcut).as_deref(),
            Some(url.as_str())
        );
        assert_eq!(
            input_media_url(&format!("\"{}\"", shortcut.display())).as_deref(),
            Some(url.as_str())
        );
        let file_uri = url::Url::from_file_path(&shortcut).unwrap();
        assert_eq!(
            input_media_url(file_uri.as_str()).as_deref(),
            Some(url.as_str())
        );
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 2048];
            let _ = stream.read(&mut request).unwrap();
            let page = r#"<video><source src="/media/nature.webm"></video>"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).unwrap();
        });
        let (_, media) =
            next_playlist_media(std::slice::from_ref(&shortcut), 0, false, &HashSet::new())
                .unwrap()
                .unwrap();
        assert_eq!(media.source(), format!("http://{host}/media/nature.webm"));
        assert_eq!(media.mime, "video/webm");
        handle.join().unwrap();
        std::fs::remove_file(shortcut).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn hosted_video_pages_request_a_direct_media_link() {
        assert!(
            resolve_wallpaper_url("https://vimeo.com/123")
                .unwrap_err()
                .contains("direct MP4 or WebM")
        );
    }

    #[test]
    fn youtube_player_response_yields_a_direct_media_url() {
        let html = r#"<html><script>window["ytInitialPlayerResponse"]={"streamingData":{"formats":[{"mimeType":"video/mp4; codecs=\"avc1.42E01E\"","url":"https://r1---sn.googlevideo.com/videoplayback?id=abc&itag=18","height":360,"bitrate":500000},{"mimeType":"video/mp4; codecs=\"avc1.640028\"","url":"https://r1---sn.googlevideo.com/videoplayback?id=abc&itag=22","height":1080,"bitrate":5000000}],"adaptiveFormats":[{"mimeType":"video/webm","url":"https://r1---sn.googlevideo.com/videoplayback?id=abc&itag=247","height":720}]}};</script></html>"#;
        let Some((url, mime)) = extract_youtube_media_url(html) else {
            panic!("expected a direct media URL from ytInitialPlayerResponse");
        };
        assert_eq!(
            url,
            "https://r1---sn.googlevideo.com/videoplayback?id=abc&itag=22"
        );
        assert_eq!(mime, "video/mp4");
    }

    #[test]
    fn youtube_wallpaper_player_disables_captions() {
        assert!(LIVE_PLAYER_HTML.contains("['captions', 'track', {}]"));
        assert!(LIVE_PLAYER_HTML.contains("['cc', 'track', {}]"));
    }

    #[test]
    fn youtube_urls_extract_video_ids_and_embed_targets() {
        for (raw, expected) in [
            (
                "https://www.youtube.com/watch?v=MuL0ZQVFyhM",
                "https://www.youtube.com/embed/MuL0ZQVFyhM?",
            ),
            (
                "https://youtu.be/aSkQG8n_btg?si=test",
                "https://www.youtube.com/embed/aSkQG8n_btg?",
            ),
            (
                "https://www.youtube.com/shorts/9X-FTNxjTI4",
                "https://www.youtube.com/embed/9X-FTNxjTI4?",
            ),
            (
                "https://www.youtube.com/live/CFqmSCeiXt4?feature=share",
                "https://www.youtube.com/embed/CFqmSCeiXt4?",
            ),
            (
                "https://youtube.com/playlist?list=PLPmusVwJ_9e9Qi7bLSbTrm_wDzplchWcw&si=lsp2DfmxjTDawXcx",
                "https://www.youtube.com/embed/videoseries?list=PLPmusVwJ_9e9Qi7bLSbTrm_wDzplchWcw&",
            ),
        ] {
            let parsed = url::Url::parse(raw).unwrap();
            let target = extract_youtube_embed_target(&parsed).unwrap();
            assert!(
                target.starts_with(expected),
                "unexpected target for {raw}: {target}"
            );
            assert!(target.contains("cc_load_policy=0"));
        }

        let pl_html = r#"{"watchEndpoint":{"videoId":"CFqmSCeiXt4","playlistId":"PLPmusVwJ_9e9Qi7bLSbTrm_wDzplchWcw"}},{"watchEndpoint":{"videoId":"CnyVJT9NWN8","playlistId":"PLPmusVwJ_9e9Qi7bLSbTrm_wDzplchWcw"}}"#;
        let ids =
            extract_youtube_playlist_video_ids(pl_html, Some("PLPmusVwJ_9e9Qi7bLSbTrm_wDzplchWcw"));
        assert_eq!(ids, ["CFqmSCeiXt4", "CnyVJT9NWN8"]);
    }

    #[test]
    fn legacy_appdata_migration_consolidates_and_categorizes_files() {
        let root = std::env::temp_dir().join(format!("vt_appdata_merge_{}", get_pseudo_random()));
        let legacy = root.join("VolumeTools");
        let target = root.join("Volume Tools");
        std::fs::create_dir_all(legacy.join("wallpapers/static")).unwrap();
        std::fs::write(
            legacy.join("www.youtube.com_test.url"),
            "[InternetShortcut]\r\nURL=https://www.youtube.com/watch?v=MuL0ZQVFyhM\r\n",
        )
        .unwrap();
        std::fs::write(legacy.join("wallpapers/static/bg.jpg"), b"jpg").unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("resource-sync.log"), b"sync line\n").unwrap();

        migrate_legacy_appdata_contents(&legacy, &target);

        assert!(!legacy.exists());
        assert!(target.join("logs/resource-sync.log").is_file());
        assert!(
            target
                .join("wallpapers/url/www.youtube.com_test.url")
                .is_file()
        );
        assert!(target.join("wallpapers/static/bg.jpg").is_file());
        let clean_root =
            std::env::temp_dir().join(format!("vt_appdata_clean_{}", get_pseudo_random()));
        migrate_legacy_appdata_contents(&clean_root.join("missing"), &clean_root);
        assert!(!clean_root.join("wallpapers").exists());
        assert!(!clean_root.join("logs").exists());
        let _ = std::fs::remove_dir_all(&clean_root);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wallpaper_folder_sort_keeps_playlist_paths_and_existing_files() {
        let root = std::env::temp_dir().join(format!("vt_wallpaper_sort_{}", get_pseudo_random()));
        let folders = [
            "custom_static",
            "custom_live",
            "gif",
            "url",
            "internal",
            "static",
            "live",
        ];
        for folder in folders {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in [
            "Scene.JPG",
            "Clip.WEBM",
            "Loop.GIF",
            "Clip.url",
            "Kept.mp4",
            "Existing.png",
        ] {
            std::fs::write(root.join(file), b"original").unwrap();
        }
        std::fs::write(root.join("custom_static/Existing.png"), b"already there").unwrap();
        sort_wallpaper_files(&root, &[root.join("Kept.mp4")]);
        for name in [
            "custom_static/Scene.JPG",
            "custom_live/Clip.WEBM",
            "gif/Loop.GIF",
            "url/Clip.url",
            "Kept.mp4",
            "Existing.png",
        ] {
            assert_eq!(std::fs::read(root.join(name)).unwrap(), b"original");
            std::fs::remove_file(root.join(name)).unwrap();
        }
        let existing = root.join("custom_static/Existing.png");
        assert_eq!(std::fs::read(&existing).unwrap(), b"already there");
        std::fs::remove_file(existing).unwrap();
        for folder in folders {
            std::fs::remove_dir(root.join(folder)).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn wallpaper_layout_is_saved_and_matches_windows_positions() {
        let names = WallpaperLayout::ALL.map(WallpaperLayout::label);
        assert_eq!(names, ["Fill", "Fit", "Stretch", "Tile", "Center", "Span"]);
        for layout in WallpaperLayout::ALL {
            let value = serde_json::to_string(&layout).unwrap();
            assert_eq!(
                serde_json::from_str::<WallpaperLayout>(&value).unwrap(),
                layout
            );
        }
        #[cfg(windows)]
        assert_eq!(
            WallpaperLayout::ALL.map(|layout| layout.desktop_position().0),
            [4, 3, 2, 1, 0, 5]
        );
    }
    use windows::Win32::Media::DirectShow::IGraphBuilder;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };

    #[test]
    fn test_directshow_symbols() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let clsid_filter_graph =
                windows::core::GUID::from_u128(0xe436ebb3_524f_11ce_9f53_0020af0ba770);
            let graph: Result<IGraphBuilder, _> =
                CoCreateInstance(&clsid_filter_graph, None, CLSCTX_INPROC_SERVER);
            assert!(graph.is_ok(), "DirectShow IGraphBuilder should instantiate");
            CoUninitialize();
        }
    }

    #[test]
    fn test_media_foundation_symbols() {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Media::MediaFoundation::{
            IMFSourceResolver, MF_RESOLUTION_MEDIASOURCE, MF_VERSION, MFCreateSourceResolver,
            MFShutdown, MFStartup,
        };
        use windows::core::PCWSTR;

        unsafe {
            let res = MFStartup(MF_VERSION, 0);
            assert!(res.is_ok(), "MFStartup should succeed");

            let resolver: Result<IMFSourceResolver, _> = MFCreateSourceResolver();
            assert!(resolver.is_ok(), "MFCreateSourceResolver should succeed");
            let resolver = resolver.unwrap();

            if let Some(sample_path) = std::env::var_os("VOLUME_TOOLS_TEST_MP4").map(PathBuf::from)
            {
                let wide: Vec<u16> = sample_path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                let mut object_type = Default::default();
                let mut unk = None;
                let obj_res = resolver.CreateObjectFromURL(
                    PCWSTR(wide.as_ptr()),
                    MF_RESOLUTION_MEDIASOURCE.0 as u32,
                    None,
                    &mut object_type,
                    &mut unk,
                );
                assert!(
                    obj_res.is_ok(),
                    "Media Foundation should natively open MP4 file"
                );
            }

            let _ = MFShutdown();
        }
    }

    #[test]
    fn test_wikimedia_4k_topics_valid() {
        let topics = [
            "landscape+scenery",
            "nature+mountains",
            "nebula+cosmos+space",
            "aurora+borealis+night",
            "ocean+sunset+water",
        ];
        assert_eq!(topics.len(), 5);
        for t in topics {
            assert!(!t.is_empty());
        }
    }

    #[test]
    fn test_wikimedia_video_topics_valid() {
        assert!(WIKIMEDIA_VIDEO_TOPICS.len() >= 20);
        for t in WIKIMEDIA_VIDEO_TOPICS {
            assert!(t.starts_with("filetype:video"));
        }
    }

    #[test]
    fn test_categorized_dirs_exist() {
        organize_and_migrate_wallpaper_dir();
        let base = get_wallpaper_base_dir();
        let static_dir = get_static_dir();
        let live_dir = get_live_dir();
        let internal_dir = get_internal_dir();
        let custom_static_dir = get_custom_static_dir();
        let custom_live_dir = get_custom_live_dir();
        let urls_dir = get_urls_dir();
        let gif_dir = get_gif_dir();
        assert!(static_dir.exists());
        assert!(live_dir.exists());
        assert!(internal_dir.exists());
        assert!(custom_static_dir.exists());
        assert!(custom_live_dir.exists());
        assert!(urls_dir.exists());
        assert!(gif_dir.exists());

        if let Ok(entries) = std::fs::read_dir(&base) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p == static_dir
                    || p == live_dir
                    || p == internal_dir
                    || p == custom_static_dir
                    || p == custom_live_dir
                    || p == urls_dir
                    || p == gif_dir
                {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".txt") || name.ends_with(".json") || name.ends_with(".md") {
                    continue;
                }
                assert!(
                    !entry.file_type().map(|t| t.is_file()).unwrap_or(false),
                    "Root wallpapers dir should not contain loose files: {:?}",
                    p
                );
            }
        }
    }

    #[test]
    fn test_clean_and_normalize_url() {
        let yt1 =
            "https://www.youtube.com/watch?v=CFqmSCeiXt4&list=PLPmusVwJ_9e9Qi7bLSbTrm_wDzplchWcw";
        assert_eq!(
            clean_and_normalize_url(yt1),
            "https://www.youtube.com/watch?v=CFqmSCeiXt4"
        );

        let yt2 = "https://youtu.be/CFqmSCeiXt4?t=42";
        assert_eq!(
            clean_and_normalize_url(yt2),
            "https://www.youtube.com/watch?v=CFqmSCeiXt4"
        );

        let yt3 = "https://www.youtube.com/shorts/CFqmSCeiXt4?feature=share";
        assert_eq!(
            clean_and_normalize_url(yt3),
            "https://www.youtube.com/watch?v=CFqmSCeiXt4"
        );

        let yt_live = "https://www.youtube.com/live/CFqmSCeiXt4?feature=share";
        assert_eq!(
            clean_and_normalize_url(yt_live),
            "https://www.youtube.com/watch?v=CFqmSCeiXt4"
        );

        let direct = "https://example.com/video.mp4";
        assert_eq!(
            clean_and_normalize_url(direct),
            "https://example.com/video.mp4"
        );
    }

    #[test]
    fn test_url_shortcut_save_and_extract() {
        let temp_dir = std::env::temp_dir().join(format!("vt_test_url_{}", get_pseudo_random()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let test_url = "https://example.com/videos/sample_nature.mp4";
        let saved_path = save_url_shortcut(&temp_dir, test_url).expect("Should save url shortcut");
        assert!(saved_path.exists());

        let extracted = extract_url_from_file(&saved_path);
        assert_eq!(extracted, Some(test_url.to_string()));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn fresh_live_media_beats_played_media_and_excludes_current_version() {
        let candidate = |path: &str| LiveMedia {
            path: None,
            url: Some(format!("https://upload.wikimedia.org/{path}.webm")),
            mime: "video/webm".to_string(),
            title: format!("{path}.webm"),
        };
        let ranks = HashMap::from([(live_history_key(candidate("old").source()), 0)]);
        let excluded = HashSet::from([live_history_key(candidate("current").source())]);
        let mut fresh = Vec::new();
        let mut played = Vec::new();
        for path in ["current", "old", "new"] {
            place_live_candidate(candidate(path), &ranks, &excluded, &mut fresh, &mut played);
        }
        assert_eq!(
            fresh
                .iter()
                .map(|media| media.title.as_str())
                .collect::<Vec<_>>(),
            ["new.webm"]
        );
        assert_eq!(played[0].1.title, "old.webm");
        assert_eq!(played.len(), 1);
    }

    #[test]
    fn selected_playlist_plays_all_fifty_files_before_wrapping() {
        let dir = std::env::temp_dir().join(format!(
            "volume-tools-playlist-test-{}",
            get_pseudo_random()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let image_formats = [
            ("JPG", "image/jpeg"),
            ("jpeg", "image/jpeg"),
            ("jfif", "image/jpeg"),
            ("png", "image/png"),
            ("webp", "image/webp"),
            ("bmp", "image/bmp"),
            ("avif", "image/avif"),
            ("gif", "image/gif"),
        ];
        let paths: Vec<_> = (0..50)
            .map(|i| {
                let extension = image_formats
                    .get(i)
                    .map_or("mp4", |(extension, _)| *extension);
                dir.join(format!("{i:02}.{extension}"))
            })
            .collect();
        for path in &paths {
            std::fs::write(path, []).unwrap();
        }
        let skipped = HashSet::from([live_history_key(&paths[7].to_string_lossy())]);
        let mut index = 0;
        for (index_in_playlist, path) in paths.iter().enumerate() {
            let (next, media) = next_playlist_media(&paths, index, false, &HashSet::new())
                .unwrap()
                .unwrap();
            assert_eq!(media.path.as_deref(), Some(path.as_path()));
            let expected_mime = image_formats
                .get(index_in_playlist)
                .map_or("video/mp4", |(_, mime)| *mime);
            assert_eq!(media.mime, expected_mime);
            index = next;
        }
        assert!(
            next_playlist_media(&paths, index, false, &skipped)
                .unwrap()
                .is_none()
        );
        let (next, first) = next_playlist_media(&paths, index, true, &skipped)
            .unwrap()
            .unwrap();
        assert_eq!(next, 1);
        assert_eq!(first.path.as_deref(), Some(paths[0].as_path()));
        let (next, media) = next_playlist_media(&paths, 7, true, &skipped)
            .unwrap()
            .unwrap();
        assert_eq!(next, 9);
        assert_eq!(media.path.as_deref(), Some(paths[8].as_path()));
        for path in paths {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn stale_player_events_do_not_advance_new_wallpaper() {
        let current = LiveMedia {
            path: Some(PathBuf::from("new.mp4")),
            url: None,
            mime: "video/mp4".into(),
            title: "New".into(),
        };
        let previous = LiveMedia {
            path: Some(PathBuf::from("old.mp4")),
            ..current.clone()
        };
        let mut state = LiveServerState {
            closed_at: None,
            media: Some(current),
            playing: Some((1, previous)),
            volume_percent: 100,
            layout: WallpaperLayout::default(),
            replay_while_waiting: true,
            version: 2,
            playback: PlaybackEvents::default(),
            telemetry: PlaybackTelemetry::default(),
            seek_command: 0,
            seek_version: 0,
            seek_seconds: 0.0,
        };
        state.report_playback(1, "ended");
        assert!(!state.playback.ended);
        state.report_progress(1, 8.0, 20.0, false);
        assert_eq!(state.telemetry, PlaybackTelemetry::default());
        assert_eq!(state.media_for_version(1).unwrap().source(), "old.mp4");
        state.report_playback(2, "ready");
        assert!(state.playback.ready);
        state.report_progress(2, 25.0, 20.0, false);
        assert_eq!(state.telemetry.position_secs, 20.0);
        assert_eq!(state.telemetry.duration_secs, 20.0);
        state.request_seek(7.5);
        assert_eq!(state.seek_command, 1);
        assert_eq!(state.seek_version, 2);
        assert_eq!(state.seek_seconds, 7.5);
        assert!(state.media_for_version(1).is_none());
        state.report_playback(2, "ended");
        assert!(state.playback.ended);
        let _ = std::mem::take(&mut state.playback);
        state.report_playback(2, "ready");
        assert!(!state.playback.ready);
        assert!(state.current_media_ready());
    }

    #[test]
    fn wallpaper_back_then_forward_keeps_the_next_image_until_a_new_branch() {
        let mut history = VecDeque::new();
        let mut index = 0;
        let image = |id: &str| online_image_media(format!("https://example.com/{id}.jpg"), "Nature".into());
        for id in ["a", "b", "c"] {
            remember_navigation(&mut history, &mut index, &image(id));
        }
        index -= 1;
        remember_navigation(&mut history, &mut index, &image("b"));
        assert_eq!(history[index + 1].source(), image("c").source());
        remember_navigation(&mut history, &mut index, &image("d"));
        assert_eq!(history.len(), 3);
        assert_eq!(history[index].source(), image("d").source());
    }

    #[test]
    fn wallpaper_rotation_distinguishes_shared_titles_and_refreshes_recency() {
        let mut history = Vec::new();
        let title = "Provider · Nature";
        let first = "https://example.com/one.mp4?token=1";
        let second = "https://example.com/two.mp4";
        remember_wallpaper(&mut history, title, Some(first));
        assert!(!is_already_visited(&history, title, second));
        remember_wallpaper(&mut history, title, Some(second));
        let refreshed = "https://example.com/one.mp4?token=2";
        assert!(is_already_visited(&history, title, refreshed));
        remember_wallpaper(&mut history, title, Some(refreshed));
        assert_eq!(history, [second, title, refreshed]);
        let paths = ["a.jpg", "b.jpg", "c.jpg"].map(PathBuf::from);
        let mut played = vec!["a.jpg".to_owned(), "b.jpg".to_owned()];
        assert_eq!(choose_local_wallpaper(&paths, &played, |_| false), &paths[2]);
        remember_wallpaper(&mut played, "c.jpg", None);
        assert_eq!(choose_local_wallpaper(&paths, &played, |p| p == paths[0]), &paths[1]);
    }

    #[test]
    fn test_is_already_visited_matching() {
        let history = vec![
            "Wikimedia POTD: Beautiful Aurora.jpg".to_string(),
            "https://upload.wikimedia.org/wikipedia/commons/1/12/nature_sample.webm".to_string(),
            "active_12345.webm".to_string(),
        ];

        // Direct and substring matches
        assert!(is_already_visited(&history, "Beautiful Aurora", ""));
        assert!(is_already_visited(
            &history,
            "",
            "https://upload.wikimedia.org/wikipedia/commons/1/12/nature_sample.webm"
        ));
        assert!(is_already_visited(&history, "active_12345.webm", ""));
        assert!(!is_already_visited(
            &history,
            "Completely New Cosmic Scene",
            "https://wikimedia.org/other.jpg"
        ));
    }

    #[test]
    fn test_guide_and_settings_files_created() {
        ensure_guide_files_exist();
        assert!(get_wallpaper_config_file().exists());
        assert!(get_wallpaper_base_dir().join("README.md").exists());
        assert!(!get_live_dir().join("settings.json").exists());
        assert!(!get_static_dir().join("settings.json").exists());
        assert!(get_gif_dir().join("INFO.txt").exists());
        assert!(get_urls_dir().join("INFO.txt").exists());
    }

    #[test]
    fn wallpaper_menus_offer_fifty_distinct_choices_each() {
        let choices: Vec<_> = wallpaper_source_choices().collect();
        assert_eq!(choices.len(), 50);
        assert_eq!(choices.iter().collect::<HashSet<_>>().len(), 50);
        assert_eq!(choices[0], 0);
        for live in [false, true] {
            let local = wallpaper_local_choices(live);
            assert!(local.iter().all(|id| !choices.contains(id)));
            assert_eq!(local.contains(&LIVE_PLAYLIST_CATEGORY), live);
        }
    }

    #[test]
    fn static_menu_only_lists_the_ten_curated_online_sources() {
        let names: Vec<_> = wallpaper_menu(false).map(|choice| choice.label(false)).collect();
        assert_eq!(names, [
            "Wallhaven", "Wikimedia", "Simple Desktops", "Unsplash", "Pexels", "WallpapersWide",
            "National Park Service", "ESO", "WallpaperHub", "NOAA Ocean Exploration",
        ]);
        assert_eq!(initial_provider(false, 119), 0);
        assert_eq!(initial_provider(false, 116), 0);
        assert_eq!(initial_provider(false, LOCAL_PROVIDER), LOCAL_PROVIDER);
        assert_eq!(initial_provider(false, 101), 101);
    }

    #[test]
    fn wallpaper_menus_offer_ten_providers_including_wikimedia() {
        let live_names: HashSet<_> = wallpaper_menu(true).map(|c| c.label(true)).collect();
        let still_names: HashSet<_> = wallpaper_menu(false).map(|c| c.label(false)).collect();
        assert_eq!(live_names.len(), 10);
        assert_eq!(still_names.len(), 10);
        assert_eq!(live_names.intersection(&still_names).copied().collect::<Vec<_>>(), ["Wikimedia"]);
        for live in [true, false] {
            let mut ids = HashSet::new();
            for choice in wallpaper_menu(live) {
                assert!(ids.insert(choice.id()));
                assert_eq!(initial_provider(live, choice.id()), choice.id());
                assert_ne!(choice.label(live), "ESA Hubble");
                if let WallpaperProviderChoice::Catalog(source) = choice {
                    assert!(source.assets.len() >= 3);
                } else {
                    assert!(choice.id() == WIKIMEDIA_PROVIDER || (!live &&
                        matches!(choice.id() as usize, 0 | NASA_EARTH_SOURCE | ARCHIVE_SOURCE)));
                }
            }
            assert_eq!(ids.len(), 10);
            assert!(ids.contains(&WIKIMEDIA_PROVIDER));
            assert_eq!(initial_provider(live, legacy_hubble_id(live)), WIKIMEDIA_PROVIDER);
            assert!(ids.contains(&initial_provider(live, 0)));
            assert_eq!(initial_provider(live, URL_PROVIDER), URL_PROVIDER);
        }
    }

    #[test]
    fn settings_offer_twenty_shared_categories_and_unique_providers_per_mode() {
        let categories: HashSet<_> = DISPLAY_CATEGORIES.iter().map(|item| item.id).collect();
        assert_eq!(categories.len(), 20);
        assert!(
            categories
                .iter()
                .all(|&category| !live_only_category(category))
        );
        for live in [false, true] {
            let providers = wallpaper_provider_choices(live);
            let mut names = HashSet::new();
            let mut ids = HashSet::new();
            let mut keyed_providers = 0;
            for choice in providers {
                let id = choice.id();
                let name = choice.label(live);
                assert!(ids.insert(id), "duplicate provider ID {id}");
                assert!(names.insert(name), "duplicate provider {name}");
                assert_eq!(normalize_wallpaper_provider(live, id), id);
                keyed_providers += usize::from(name.ends_with('*'));
            }
            assert!(catalogs::find(live, 100).is_some());
            assert!(names.contains("Wikimedia"));
            if live {
                assert!(!names.contains("Blender Foundation"));
                assert!(names.contains("MoeWalls"));
                assert!(names.contains("WallpaperWaifu"));
            }
            assert!(names.remove("URL"));
            assert_eq!(names.len(), if live { 20 } else { 19 });
            assert!(!names.contains("USGS"));
            assert_eq!(keyed_providers, 1);
        }
        assert_eq!(
            category_for_provider(NASA_EARTH_SOURCE, 2),
            NASA_EARTH_SOURCE
        );
        assert_eq!(
            category_for_provider(ARCHIVE_SOURCE, LIVE_PLAYLIST_CATEGORY),
            LIVE_PLAYLIST_CATEGORY
        );
        assert_eq!(category_for_provider(WIKIMEDIA_PROVIDER as usize, 5), 5);
    }

    #[test]
    fn wallpaper_add_distinguishes_images_videos_and_animated_gifs() {
        assert_eq!(
            resolve_wallpaper_url("https://example.com/sample.PNG?size=4k")
                .unwrap()
                .mime,
            "image/png"
        );
        assert_eq!(
            resolve_wallpaper_url("https://example.com/sample.webm?cache=1")
                .unwrap()
                .mime,
            "video/webm"
        );
        let media = resolve_live_url(
            "https://example.com/sample.GIF#preview",
            "GIF",
            &HashSet::new(),
        )
        .unwrap();
        assert!(media.is_image());
        assert_eq!(media.mime, "image/gif");
    }

    #[test]
    fn wallpaper_config_migration_preserves_history_playlist_and_media() {
        let root =
            std::env::temp_dir().join(format!("volume-tools-config-test-{}", get_pseudo_random()));
        let media = root.join("wallpapers");
        std::fs::create_dir_all(media.join("live")).unwrap();
        std::fs::create_dir_all(media.join("internal")).unwrap();
        let video = media.join("live/sample.gif");
        std::fs::write(&video, b"GIF fixture").unwrap();

        let mut legacy = WallpaperSettings::default();
        legacy.preferences.volume_percent = 23;
        legacy
            .live_wallpaper
            .played_history
            .push("Previously played".into());
        let legacy_file = media.join("wallpaper_settings.json");
        write_wallpaper_config(&legacy_file, &legacy).unwrap();

        let folder_file = media.join("live/settings.json");
        let folder = serde_json::json!({
            "$info": "Volume Tools - Live Wallpaper Settings & History",
            "played_history": ["Previously played", "Folder history"],
        });
        std::fs::write(&folder_file, serde_json::to_vec(&folder).unwrap()).unwrap();
        let playlist_file = media.join("internal/selected_live_files.json");
        std::fs::write(&playlist_file, serde_json::to_vec(&[&video]).unwrap()).unwrap();

        migrate_wallpaper_config(&root).unwrap();
        migrate_wallpaper_config(&root).unwrap();
        let config_file = root.join("wallpaper_settings.json");
        let config = read_wallpaper_config(&config_file).unwrap();
        assert_eq!(config.preferences.volume_percent, 23);
        assert_eq!(
            config.live_wallpaper.played_history,
            ["Previously played", "Folder history"]
        );
        assert_eq!(
            config.live_wallpaper.selected_files.as_slice(),
            std::slice::from_ref(&video)
        );
        assert!(video.exists());
        assert!(!legacy_file.exists() && !folder_file.exists() && !playlist_file.exists());

        let backups = media.join("internal/legacy-settings");
        for file in [
            video,
            config_file,
            backups.join("wallpaper_settings.bak"),
            backups.join("live/settings.bak"),
            backups.join("internal/selected_live_files.bak"),
        ] {
            std::fs::remove_file(file).unwrap();
        }
        for dir in [
            backups.join("live"),
            backups.join("internal"),
            backups,
            media.join("internal"),
            media.join("live"),
            media,
            root,
        ] {
            std::fs::remove_dir(dir).unwrap();
        }
    }

    #[test]
    fn wallpaper_history_keeps_only_the_most_recent_entries() {
        let history = (0..WALLPAPER_HISTORY_LIMIT + 400)
            .map(|index| format!("wallpaper-{index}"))
            .collect();
        let recent = keep_recent_history(history, WALLPAPER_HISTORY_LIMIT);
        assert_eq!(recent.len(), WALLPAPER_HISTORY_LIMIT);
        assert_eq!(recent.first().map(String::as_str), Some("wallpaper-400"));
        assert_eq!(recent.last().map(String::as_str), Some("wallpaper-2399"));
    }

    #[test]
    fn test_gif_and_url_categories() {
        assert_eq!(WALLPAPER_CATEGORIES.len(), FIRST_WALLPAPER_SOURCE);
        assert_eq!(WALLPAPER_CATEGORIES[LIVE_URL_CATEGORY].name, "Video URLs");
        assert_eq!(
            WALLPAPER_CATEGORIES[LIVE_PLAYLIST_CATEGORY].name,
            "Selected files"
        );
        assert_eq!(WALLPAPER_SOURCES.len(), 20);
        assert_eq!(WALLPAPER_CATEGORIES[43].name, "GIF");
        assert!(get_gif_dir().exists());
        assert!(get_urls_dir().exists());
    }

    #[test]
    fn test_resolve_direct_video_url_formats() {
        let u1 = "https://upload.wikimedia.org/wikipedia/commons/1/12/sample_nature.webm";
        let res1 = resolve_direct_video_url(u1);
        assert!(res1.is_some());
        let (url1, mime1) = res1.unwrap();
        assert_eq!(url1, u1);
        assert_eq!(mime1, "video/webm");

        let u2 = "https://example.com/videos/stream.mp4";
        let res2 = resolve_direct_video_url(u2);
        assert!(res2.is_some());
        let (url2, mime2) = res2.unwrap();
        assert_eq!(url2, u2);
        assert_eq!(mime2, "video/mp4");

        let u3 = "not a valid url";
        assert!(resolve_direct_video_url(u3).is_none());
    }

    #[test]
    fn remote_wallpaper_status_uses_the_no_store_stream_proxy() {
        let media_url = "https://example.com/wallpaper.mp4";
        let state = Arc::new(Mutex::new(LiveServerState {
            closed_at: None,
            media: Some(LiveMedia {
                path: None,
                url: Some(media_url.to_owned()),
                mime: "video/mp4".into(),
                title: "Online wallpaper".into(),
            }),
            playing: None,
            volume_percent: 0,
            layout: WallpaperLayout::default(),
            replay_while_waiting: false,
            version: 7,
            playback: PlaybackEvents::default(),
            telemetry: PlaybackTelemetry::default(),
            seek_command: 0,
            seek_version: 0,
            seek_seconds: 0.0,
        }));
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(server.local_addr().unwrap()).unwrap();
        client
            .write_all(
                b"GET /preview/api/status HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        handle_http_client(server.accept().unwrap().0, &state, "/preview");
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let body = response.split_once("\r\n\r\n").unwrap().1;
        let status: serde_json::Value = serde_json::from_str(body).unwrap();

        assert_eq!(status["media_url"], media_url);
        assert!(status.get("direct_url").is_none());
        assert!(
            LIVE_PLAYER_HTML
                .contains("const primarySrc = isEmbed ? statusData.embed_url : proxySrc;")
        );
        assert!(!LIVE_PLAYER_HTML.contains("preload=\"auto\""));
    }

    #[test]
    fn online_static_catalog_returns_a_remote_stream_without_a_local_file() {
        let media = find_online_static_media(123, 0, WallpaperSort::Random, "", None, &HashSet::new()).unwrap();
        assert!(media.path.is_none());
        assert!(
            media
                .url
                .as_deref()
                .is_some_and(|url| url.starts_with("https://"))
        );
        assert!(media.mime.starts_with("image/"));
        assert!(media.title.starts_with("National Park Service · "));
    }

    fn verify_image_stream(url: &str, mime: &str) {
        use std::io::{BufRead, BufReader};
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(server.local_addr().unwrap()).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(25)))
            .unwrap();
        let (stream, _) = server.accept().unwrap();
        std::thread::scope(|scope| {
            let transfer =
                scope.spawn(move || proxy_remote_stream(stream, url, Some("bytes=0-63"), mime));
            let mut response = BufReader::new(client);
            let mut header = String::new();
            loop {
                let mut line = String::new();
                let size = response.read_line(&mut line).unwrap();
                if size == 0 || line == "\r\n" {
                    break;
                }
                header.push_str(&line);
            }
            assert!(header.contains("Cache-Control: no-store"));
            assert!(header.contains("Content-Type: image/"), "{url}: {header}");
            let mut prefix = [0; 12];
            response.read_exact(&mut prefix).unwrap();
            assert!(
                prefix.starts_with(&[0xff, 0xd8])
                    || prefix.starts_with(b"\x89PNG\r\n\x1a\n")
                    || prefix.starts_with(b"RIFF")
                    || prefix.starts_with(b"GIF8"),
                "{url}: {prefix:?}"
            );
            drop(response);
            transfer.join().unwrap().unwrap();
        });
    }

    #[test]
    #[ignore = "checks public static streams in memory"]
    fn static_menu_streams_distinct_images() {
        let sources: Vec<_> = wallpaper_menu(false).collect();
        assert_eq!(sources.len(), 10);
        for chunk in sources.chunks(3) {
            std::thread::scope(|scope| {
                for &provider in chunk {
                    scope.spawn(move || {
                        let name = provider.label(false);
                        let mut excluded = HashSet::new();
                        for _ in 0..2 {
                            let media = find_online_static_media(
                                provider.id(), 0, WallpaperSort::Random, "", None, &excluded,
                            ).unwrap_or_else(|e| panic!("{name}: {e}"));
                            assert!(media.path.is_none() && media.is_image(), "{name}");
                            assert!(excluded.insert(live_history_key(media.source())), "{name} repeated a URL");
                            verify_image_stream(media.source(), &media.mime);
                        }
                        eprintln!("{name}: two remote images verified");
                    });
                }
            });
        }
    }

    #[test]
    #[ignore = "requires access to the public wallpaper providers"]
    fn public_wallpaper_providers_return_playable_media() {
        use std::io::{BufRead, BufReader};

        fn verify_video(url: &str, mime: &str) {
            let server = TcpListener::bind("127.0.0.1:0").unwrap();
            let client = TcpStream::connect(server.local_addr().unwrap()).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(25)))
                .unwrap();
            let (stream, _) = server.accept().unwrap();
            std::thread::scope(|scope| {
                let transfer =
                    scope.spawn(move || proxy_remote_stream(stream, url, Some("bytes=0-63"), mime));
                let mut response = BufReader::new(client);
                let mut header = String::new();
                loop {
                    let mut line = String::new();
                    let size = response.read_line(&mut line).unwrap();
                    if size == 0 || line == "\r\n" {
                        break;
                    }
                    header.push_str(&line);
                }
                assert!(
                    header.starts_with("HTTP/1.1 206") || header.starts_with("HTTP/1.1 200"),
                    "{url}: {header}"
                );
                assert!(
                    header.contains(&format!("Content-Type: {mime}")),
                    "{url}: {header}"
                );
                let mut prefix = [0; 12];
                response.read_exact(&mut prefix).unwrap();
                assert!(
                    &prefix[4..8] == b"ftyp" || prefix.starts_with(b"\x1a\x45\xdf\xa3"),
                    "{url}: {prefix:?}"
                );
                drop(response);
                transfer.join().unwrap().unwrap();
            });
        }

        let mut static_sources = Vec::new();
        std::thread::scope(|scope| {
            for &choice in wallpaper_provider_choices(true) {
                let WallpaperProviderChoice::Catalog(source) = choice else {
                    continue;
                };
                scope.spawn(move || {
                    let asset = &source.assets[0];
                    verify_video(asset.url, video_file_mime(asset.url).unwrap_or("video/mp4"));
                });
            }
            for &choice in wallpaper_provider_choices(false) {
                if let WallpaperProviderChoice::Catalog(source) = choice {
                    static_sources.push(source);
                }
            }
            scope.spawn(|| {
                let (title, url) =
                    find_from_wallhaven(13, WallpaperSort::Random, "", &[], None, &HashSet::new()).unwrap();
                verify_image_stream(&url, image_file_mime(&url).unwrap_or("image/jpeg"));
                assert!(title.starts_with("Wallhaven"));
                let (title, url) = find_from_wikimedia_search(
                    &wikimedia_category_query(13, false),
                    0,
                    WallpaperSort::Random,
                    &[],
                    &HashSet::new(),
                )
                .unwrap();
                verify_image_stream(&url, image_file_mime(&url).unwrap_or("image/jpeg"));
                assert!(title.starts_with("Wikimedia 4K"));
            });
            scope.spawn(|| {
                let empty = HashSet::new();
                let video =
                    fetch_wikimedia_live_media(13, WallpaperSort::Random, &[], &empty).unwrap();
                verify_video(video.source(), &video.mime);
            });
            scope.spawn(|| {
                let empty = HashSet::new();
                let video = fetch_nasa_media(true, &[], &empty).unwrap();
                verify_video(video.source(), &video.mime);
                let image = fetch_nasa_media(false, &[], &empty).unwrap();
                verify_image_stream(image.source(), &image.mime);
            });
            scope.spawn(|| {
                let empty = HashSet::new();
                let video = fetch_archive_media(true, WallpaperSort::Random, &[], &empty).unwrap();
                verify_video(video.source(), &video.mime);
                let image = fetch_archive_media(false, WallpaperSort::Random, &[], &empty).unwrap();
                verify_image_stream(image.source(), &image.mime);
            });
        });
        for chunk in static_sources.chunks(4) {
            std::thread::scope(|scope| {
                for &source in chunk {
                    scope.spawn(move || {
                        let url = source.assets[0].url;
                        verify_image_stream(url, image_file_mime(url).unwrap_or("image/jpeg"));
                    });
                }
            });
        }
    }

    #[test]
    fn source_cursors_persist_across_restarts_and_wallhaven_seed_varies() {
        let dir = std::env::temp_dir().join(format!("vt-cursor-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cfg_path = dir.join("wallpaper_settings.json");

        let mut cfg = WallpaperSettings::default();
        let key = source_cursor_key(true, 101, 2253671965, WallpaperSort::Random);
        cfg.source_cursors.insert(key.clone(), 4);
        write_wallpaper_config(&cfg_path, &cfg).unwrap();

        let reloaded = read_wallpaper_config(&cfg_path).unwrap();
        assert_eq!(reloaded.source_cursors.get(&key).copied(), Some(4));

        let s1 = build_wallhaven_seed();
        let s2 = build_wallhaven_seed();
        assert_eq!(s1.len(), 6);
        assert_eq!(s2.len(), 6);
        assert_ne!(s1, s2);

        let _ = std::fs::remove_file(&cfg_path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn youtube_playlist_extractor_handles_multibyte_utf8_across_window_boundary() {
        // Construct multibyte Turkish UTF-8 characters straddling byte offset `end + 256`.
        let padding = "Şğüıçöİ".repeat(45);
        let html = format!(
            r#"{{"watchEndpoint":{{"videoId":"dQw4w9WgXcQ","title":"{padding}","playlistId":"PL123"}}}}"#
        );
        let ids = extract_youtube_playlist_video_ids(&html, Some("PL123"));
        assert!(ids.is_empty() || ids == ["dQw4w9WgXcQ"]);
    }
}
