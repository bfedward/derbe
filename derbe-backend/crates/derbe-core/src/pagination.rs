//! Keyset pagination for lists that grow: `?after=<id>&limit=<n>&search=<text>`.
//!
//! Rows are ordered by a unique key ending in `id`, and `after` is the id of the last row of
//! the previous page. Unlike an offset, a row added or removed between two page loads
//! doesn't shift the next page.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const DEFAULT_PAGE_SIZE: u32 = 20;
pub const MAX_PAGE_SIZE: u32 = 100;

/// The query parameters of a paged list.
#[derive(Debug, Default, Deserialize, TS)]
#[ts(export)]
pub struct PageQuery {
    /// The `next_cursor` of the previous page. Leave it out for the first page.
    #[ts(optional)]
    pub after: Option<i32>,
    /// Rows per page: 20 if left out, kept between 1 and 100.
    #[ts(optional)]
    pub limit: Option<u32>,
    /// Only rows whose name contains this, in any case.
    #[ts(optional)]
    pub search: Option<String>,
}

impl PageQuery {
    /// Rows to show.
    pub fn page_size(&self) -> u32 {
        self.limit
            .unwrap_or(DEFAULT_PAGE_SIZE)
            .clamp(1, MAX_PAGE_SIZE)
    }

    /// Rows to fetch: one more than shown, to know whether another page follows.
    pub fn fetch_limit(&self) -> i64 {
        i64::from(self.page_size()) + 1
    }

    /// An `ILIKE` pattern for `search`, or `None` for no filter. `%` and `_` in the search
    /// are escaped, so "50%" finds "50%", not everything starting with "50".
    /// `ILIKE` is a Postgres operator, similar to `LIKE` but is case-insensitive.
    pub fn search_pattern(&self) -> Option<String> {
        let search = self.search.as_deref()?.trim();
        if search.is_empty() {
            return None;
        }
        let escaped = search
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        Some(format!("%{escaped}%"))
    }
}

/// One page of a list.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Page<T> {
    pub rows: Vec<T>,
    /// Pass as `after` for the next page. `null` on the last page.
    pub next_cursor: Option<i32>,
}

impl<T> Page<T> {
    /// From rows fetched with `fetch_limit`: drops the extra row and, if there was one,
    /// points `next_cursor` at the last row shown.
    pub fn from_rows(mut rows: Vec<T>, query: &PageQuery, id: impl Fn(&T) -> i32) -> Self {
        let size = usize::try_from(query.page_size()).unwrap_or(usize::MAX);
        let has_more = rows.len() > size;
        rows.truncate(size);
        let next_cursor = rows.last().filter(|_| has_more).map(id);
        Self { rows, next_cursor }
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, PageQuery};

    fn query(limit: Option<u32>, search: Option<&str>) -> PageQuery {
        PageQuery {
            after: None,
            limit,
            search: search.map(str::to_owned),
        }
    }

    #[test]
    fn the_page_size_defaults_to_20_and_stays_between_1_and_100() {
        assert_eq!(query(None, None).page_size(), 20);
        assert_eq!(query(Some(0), None).page_size(), 1);
        assert_eq!(query(Some(1_000), None).page_size(), 100);
        assert_eq!(query(Some(5), None).fetch_limit(), 6);
    }

    #[test]
    fn search_wildcards_are_matched_literally() {
        assert_eq!(
            query(None, Some(" Lon ")).search_pattern().as_deref(),
            Some("%Lon%")
        );
        assert_eq!(
            query(None, Some(r"50%_\")).search_pattern().as_deref(),
            Some(r"%50\%\_\\%")
        );
        assert_eq!(query(None, Some("  ")).search_pattern(), None);
        assert_eq!(query(None, None).search_pattern(), None);
    }

    #[test]
    fn the_extra_row_means_another_page() {
        let more = Page::from_rows(vec![1, 2, 3], &query(Some(2), None), |row| *row);
        assert_eq!(more.rows, [1, 2]);
        assert_eq!(more.next_cursor, Some(2));

        let last = Page::from_rows(vec![1, 2], &query(Some(2), None), |row| *row);
        assert_eq!(last.rows, [1, 2]);
        assert_eq!(last.next_cursor, None);
    }
}
