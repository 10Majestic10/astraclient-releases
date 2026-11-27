//! What the UI shows: account, instances, news, background activity. Real data from astra-core;
//! sample data only for the design preview (`ASTRA_PREVIEW`).
//! Until then the app shows the honest real state: signed out, no instances, no news.

#[derive(Debug, Clone, PartialEq)]
pub enum Account {
    SignedOut,
    /// Restoring the saved sign-in at startup.
    Loading,
    /// Waiting for the user to finish signing in in the browser.
    SigningIn,
    SignedIn {
        name: String,
    },
    /// Refresh failed; the user must sign in again.
    Expired {
        name: String,
    },
}

pub use astra_core::instance::Instance;

#[derive(Debug, Clone, PartialEq)]
pub enum Instances {
    Loading,
    Ready(Vec<Instance>),
}

/// One post from the Astra news feed (astra-core::news).
pub use astra_core::news::Item as NewsItem;

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Empty,
    Loading,
    Failed,
    Items(Vec<NewsItem>),
}

/// Background work shown in the top bar (downloads, installs).
#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub label: String,
    pub progress: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub account: Account,
    pub instances: Instances,
    /// Id of the instance Start plays; falls back to the first one.
    pub selected_instance: Option<String>,
    pub news: News,
    pub activity: Option<Activity>,
    /// Problem that happened in the background (shown as a toast).
    pub background_error: Option<(&'static str, &'static str)>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            account: Account::SignedOut,
            instances: Instances::Ready(Vec::new()),
            selected_instance: None,
            news: News::Empty,
            activity: None,
            background_error: None,
        }
    }
}

impl Model {
    pub fn selected(&self) -> Option<&Instance> {
        match &self.instances {
            Instances::Ready(list) => self
                .selected_instance
                .as_ref()
                .and_then(|id| list.iter().find(|i| &i.id == id))
                .or(list.first()),
            Instances::Loading => None,
        }
    }

    /// Design preview with clearly labelled sample data: `ASTRA_PREVIEW=signed|loading|error`.
    /// Lets every designed state be reviewed before the real features exist.
    pub fn preview(name: &str) -> Option<Self> {
        let player = "Spielername".to_string();
        let sample = |id: &str, name: &str, loader, minecraft: &str, mods| Instance {
            id: id.into(),
            dir: std::path::PathBuf::new(),
            config: astra_core::instance::InstanceConfig {
                name: name.into(),
                minecraft: minecraft.into(),
                loader,
                ..Default::default()
            },
            mods,
        };
        use astra_core::instance::Loader;
        let instances = vec![
            sample("survival", "Survival", Loader::Fabric, "1.21.4", 34),
            sample("modded", "Modded", Loader::NeoForge, "1.21.1", 182),
        ];
        let base = Self::default();
        match name {
            "signed" => Some(Self {
                account: Account::SignedIn { name: player },
                instances: Instances::Ready(instances),
                news: News::Items(sample_news()),
                ..base
            }),
            "loading" => Some(Self {
                account: Account::Loading,
                instances: Instances::Loading,
                news: News::Loading,
                activity: Some(Activity {
                    label: "Modded wird geladen".into(),
                    progress: 0.42,
                }),
                ..base
            }),
            "error" => Some(Self {
                account: Account::Expired { name: player },
                instances: Instances::Ready(instances),
                news: News::Failed,
                background_error: Some((
                    "Skin konnte nicht geladen werden",
                    "Es wird der zuletzt gespeicherte Skin angezeigt. Du kannst weiterspielen.",
                )),
                ..base
            }),
            _ => None,
        }
    }
}

fn sample_news() -> Vec<NewsItem> {
    let item = |id: &str, tag: Option<&str>, title: &str, excerpt: &str, at: &str| NewsItem {
        id: id.into(),
        title: title.into(),
        tag: tag.map(str::to_owned),
        publish_at: at.into(),
        image: None,
        excerpt: excerpt.into(),
        body: format!(
            "{excerpt}\n\n## Beispiel\n\n- Markdown mit **Fett** und [Link](https://example.com)"
        ),
    };
    vec![
        item(
            "sample-3d",
            Some("Update"),
            "Beispiel: Astra Client 0.2 bringt Skin-Vorschau in 3D",
            "So sieht eine Feature-Meldung aus: Bild, Tag, Titel, zwei Zeilen Auszug und Datum.",
            "2026-11-21T10:00:00.000Z",
        ),
        item(
            "sample-templates",
            None,
            "Beispiel: Neue Instanz-Vorlagen",
            "",
            "2026-11-18T10:00:00.000Z",
        ),
        item(
            "sample-maintenance",
            None,
            "Beispiel: Geplante Server-Wartung",
            "",
            "2026-11-12T10:00:00.000Z",
        ),
        item(
            "sample-fps",
            None,
            "Beispiel: Tipps für bessere FPS",
            "",
            "2026-11-04T10:00:00.000Z",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_the_honest_real_state() {
        let m = Model::default();
        assert_eq!(m.account, Account::SignedOut);
        assert_eq!(m.instances, Instances::Ready(vec![]));
        assert_eq!(m.news, News::Empty);
        assert!(m.selected().is_none());
    }

    #[test]
    fn previews_exist_and_sample_news_is_labelled() {
        for p in ["signed", "loading", "error"] {
            assert!(Model::preview(p).is_some(), "{p}");
        }
        assert!(Model::preview("nope").is_none());
        let News::Items(items) = Model::preview("signed").unwrap().news else {
            panic!("signed preview has news")
        };
        assert!(items.iter().all(|n| n.title.starts_with("Beispiel:")));
    }
}
