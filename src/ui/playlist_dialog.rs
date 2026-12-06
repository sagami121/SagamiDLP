use sagami_youtube_downloader::playlist::{PlaylistEntry, PlaylistInfo};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PlaylistSortMode {
    Default,
    Latest,
    Popular,
    Oldest,
}

impl PlaylistSortMode {
    pub(super) const ALL: [(Self, &'static str); 4] = [
        (Self::Default, "元の順"),
        (Self::Latest, "最新順"),
        (Self::Popular, "人気順"),
        (Self::Oldest, "古い順"),
    ];
}

pub(super) fn invert_visible_selection(
    selected: &mut HashSet<usize>,
    visible_indices: impl IntoIterator<Item = usize>,
) {
    for index in visible_indices {
        if !selected.remove(&index) {
            selected.insert(index);
        }
    }
}

pub(super) struct PlaylistDialogState {
    pub(super) info: PlaylistInfo,
    pub(super) selected: HashSet<usize>,
    pub(super) sort_mode: PlaylistSortMode,
}

impl PlaylistDialogState {
    pub(super) fn new(info: PlaylistInfo) -> Self {
        Self {
            info,
            selected: HashSet::new(),
            sort_mode: PlaylistSortMode::Default,
        }
    }

    pub(super) fn visible_entries(&self, query: &str) -> Vec<&PlaylistEntry> {
        let query = query.trim().to_ascii_lowercase();
        let mut items: Vec<&PlaylistEntry> = self
            .info
            .entries
            .iter()
            .filter(|entry| query.is_empty() || entry.title.to_ascii_lowercase().contains(&query))
            .collect();

        match self.sort_mode {
            PlaylistSortMode::Default => {}
            PlaylistSortMode::Latest => {
                let has_date = items.iter().any(|entry| !entry.upload_date.is_empty());
                if has_date {
                    items.sort_by(|a, b| {
                        b.upload_date
                            .cmp(&a.upload_date)
                            .then_with(|| a.index.cmp(&b.index))
                    });
                } else if !self.info.is_channel {
                    items.reverse();
                }
            }
            PlaylistSortMode::Popular => {
                items.sort_by(|a, b| {
                    b.view_count
                        .cmp(&a.view_count)
                        .then_with(|| a.index.cmp(&b.index))
                });
            }
            PlaylistSortMode::Oldest => {
                let has_date = items.iter().any(|entry| !entry.upload_date.is_empty());
                if has_date {
                    items.sort_by(|a, b| {
                        a.upload_date
                            .cmp(&b.upload_date)
                            .then_with(|| a.index.cmp(&b.index))
                    });
                } else if self.info.is_channel {
                    items.reverse();
                }
            }
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use super::invert_visible_selection;
    use std::collections::HashSet;

    #[test]
    fn inverts_only_the_visible_playlist_entries() {
        let mut selected = HashSet::from([1, 2, 9]);
        invert_visible_selection(&mut selected, [1, 3]);
        assert_eq!(selected, HashSet::from([2, 3, 9]));
    }
}
