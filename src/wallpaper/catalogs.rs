use std::collections::{HashMap, HashSet};

use super::{WallpaperProviderChoice, live_history_key, wallpaper_provider_choices};

pub struct Catalog {
    pub id: u32,
    pub name: &'static str,
    pub(super) assets: &'static [Asset],
}

pub(super) struct Asset {
    pub title: &'static str,
    pub categories: &'static [usize],
    pub url: &'static str,
    credit: Option<&'static str>,
}

pub(super) const fn asset(
    title: &'static str,
    categories: &'static [usize],
    url: &'static str,
) -> Asset {
    Asset {
        title,
        categories,
        url,
        credit: None,
    }
}

impl Asset {
    pub(super) const fn credited(mut self, credit: &'static str) -> Self {
        self.credit = Some(credit);
        self
    }
}

pub(super) const fn catalog(id: u32, name: &'static str, assets: &'static [Asset]) -> Catalog {
    Catalog { id, name, assets }
}

pub(super) fn find(live: bool, id: u32) -> Option<&'static Catalog> {
    wallpaper_provider_choices(live)
        .iter()
        .find_map(|choice| match choice {
            WallpaperProviderChoice::Catalog(source) if source.id == id => Some(*source),
            _ => None,
        })
}

pub(super) fn live_credit(url: &str) -> Option<&'static str> {
    wallpaper_provider_choices(true).iter().find_map(|choice| {
        let WallpaperProviderChoice::Catalog(source) = choice else {
            return None;
        };
        source.assets.iter().find(|asset| asset.url == url)?.credit
    })
}

impl Catalog {
    pub(super) fn supports(&self, category: usize) -> bool {
        self.assets
            .iter()
            .any(|asset| asset.categories.contains(&category))
    }

    pub(super) fn candidates(
        &self,
        category: usize,
        history: &[String],
        excluded: &HashSet<String>,
    ) -> Vec<&Asset> {
        let ranks: HashMap<_, _> = history
            .iter()
            .enumerate()
            .map(|(index, item)| (live_history_key(item), index + 1))
            .collect();
        let mut candidates: Vec<_> = self
            .assets
            .iter()
            .filter(|asset| {
                (category == 0 || asset.categories.contains(&category))
                    && !excluded.contains(&live_history_key(asset.url))
            })
            .collect();
        candidates.sort_by_cached_key(|asset| {
            let rank = ranks
                .get(&live_history_key(asset.url))
                .copied()
                .unwrap_or_default();
            (rank, rand::random::<u64>())
        });
        candidates
    }

    pub(super) fn title(&self, asset: &Asset) -> String {
        format!("{} · {}", self.name, asset.title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::DISPLAY_CATEGORIES;

    #[test]
    fn catalogs_only_return_assets_from_the_selected_source_and_category() {
        for live in [false, true] {
            let mut urls = HashSet::new();
            for choice in wallpaper_provider_choices(live) {
                let WallpaperProviderChoice::Catalog(source) = choice else {
                    continue;
                };
                assert!(source.assets.len() >= 2, "{}", source.name);
                for asset in source.assets {
                    assert!(
                        asset.url.starts_with("https://") && urls.insert(asset.url),
                        "{}",
                        asset.url
                    );
                    assert!(!asset.categories.is_empty());
                    assert!(asset.categories.iter().all(|category| {
                        DISPLAY_CATEGORIES.iter().any(|item| item.id == *category)
                    }));
                }

                let category = source.assets[0].categories[0];
                let first = source.candidates(category, &[], &HashSet::new())[0];
                assert!(first.categories.contains(&category));
                assert!(source.title(first).starts_with(source.name));
                let excluded = HashSet::from([live_history_key(first.url)]);
                assert!(
                    source
                        .candidates(category, &[], &excluded)
                        .iter()
                        .all(|asset| {
                            asset.url != first.url && asset.categories.contains(&category)
                        })
                );
                assert_ne!(first.url, source.candidates(0, &[], &excluded)[0].url);
            }
        }
    }
}
