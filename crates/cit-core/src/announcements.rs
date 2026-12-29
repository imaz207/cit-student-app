//! Public announcements board synced from the college website.
//!
//! The service fetches the homepage (which lists the latest cards), fetches
//! detail pages only for announcements whose full body is not cached yet, and
//! stores everything in SQLite so the screen keeps working offline.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::models::Announcement;
use crate::now_unix;
use crate::parsers::{parse_announcement_detail, parse_announcements_index};
use crate::site::CitSiteClient;
use crate::store::Store;

/// Meta key holding the unix timestamp of the last successful index fetch.
pub const ANNOUNCEMENTS_CHECKED_KEY: &str = "announcements.last_checked_at";

/// Maximum announcements kept locally / shown on the list.
const KEEP_ANNOUNCEMENTS: usize = 60;
/// Maximum detail pages fetched in one sync (the homepage lists ~8 anyway).
const MAX_CARDS_PER_SYNC: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementSyncResult {
    pub items: Vec<Announcement>,
    /// Ids that were not in the local cache before this sync.
    pub new_ids: Vec<i64>,
    pub checked_at: i64,
}

pub struct AnnouncementService {
    store: Arc<Store>,
    client: CitSiteClient,
    detail_interval: Duration,
}

impl AnnouncementService {
    pub fn new(store: Arc<Store>) -> Result<Self, CoreError> {
        let client = CitSiteClient::new()?;
        Ok(Self {
            store,
            client,
            detail_interval: Duration::from_millis(300),
        })
    }

    pub fn with_client(
        store: Arc<Store>,
        client: CitSiteClient,
        detail_interval: Duration,
    ) -> Self {
        Self {
            store,
            client,
            detail_interval,
        }
    }

    /// Locally cached announcements, newest first.
    pub fn cached(&self) -> Result<Vec<Announcement>, CoreError> {
        self.store.list_announcements()
    }

    pub fn last_checked_at(&self) -> Result<Option<i64>, CoreError> {
        Ok(self
            .store
            .meta_get(ANNOUNCEMENTS_CHECKED_KEY)?
            .and_then(|v| v.parse::<i64>().ok()))
    }

    /// Fetch the board, hydrate new announcements, and update the cache.
    ///
    /// Failure to fetch the index returns an error and leaves the cache
    /// untouched. Failure to fetch a single detail page keeps the card
    /// (title/excerpt) so the list still updates.
    pub async fn sync(&self) -> Result<AnnouncementSyncResult, CoreError> {
        let home = self.client.fetch_home().await?;
        let cards = parse_announcements_index(&home);
        if cards.is_empty() {
            return Err(CoreError::parse(
                "الإعلانات",
                "لم يتم العثور على لوحة الإعلانات في موقع الكلية",
            ));
        }

        let existing: HashMap<i64, Announcement> = self
            .store
            .list_announcements()?
            .into_iter()
            .map(|a| (a.id, a))
            .collect();
        let now = now_unix();

        let mut to_store: Vec<Announcement> = Vec::new();
        let mut new_ids: Vec<i64> = Vec::new();
        let mut fetched_details = 0usize;

        for card in cards.into_iter().take(MAX_CARDS_PER_SYNC) {
            let prev = existing.get(&card.id);
            if prev.is_none() {
                new_ids.push(card.id);
            }
            let prev_body = prev
                .and_then(|a| a.body.clone())
                .filter(|b| !b.trim().is_empty());

            let mut item = Announcement {
                id: card.id,
                category: if card.category.is_empty() {
                    prev.map(|a| a.category.clone()).unwrap_or_default()
                } else {
                    card.category.clone()
                },
                title: card.title.clone(),
                excerpt: card.excerpt.clone(),
                body: prev_body.clone(),
                date_text: prev.map(|a| a.date_text.clone()).unwrap_or_default(),
                published_at: prev.and_then(|a| a.published_at.clone()),
                url: card.url.clone(),
                fetched_at: now,
            };

            if item.body.is_none() {
                if fetched_details > 0 && !self.detail_interval.is_zero() {
                    tokio::time::sleep(self.detail_interval).await;
                }
                fetched_details += 1;
                if let Ok(html) = self.client.fetch_announcement(card.id).await {
                    if let Ok(detail) = parse_announcement_detail(&html) {
                        if !detail.body.trim().is_empty() {
                            item.body = Some(detail.body);
                        }
                        if !detail.date_text.is_empty() {
                            item.date_text = detail.date_text;
                        }
                        if detail.published_at.is_some() {
                            item.published_at = detail.published_at;
                        }
                        if item.category.is_empty() {
                            if let Some(cat) = detail.category {
                                item.category = cat;
                            }
                        }
                    }
                }
            }

            to_store.push(item);
        }

        self.store.upsert_announcements(&to_store)?;
        self.store.prune_announcements(KEEP_ANNOUNCEMENTS)?;
        self.store
            .meta_set(ANNOUNCEMENTS_CHECKED_KEY, &now.to_string())?;

        Ok(AnnouncementSyncResult {
            items: self.store.list_announcements()?,
            new_ids,
            checked_at: now,
        })
    }
}
