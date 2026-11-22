//! What the UI shows. Real data replaces these as the phases land (auth: done, instances, news).
//! Until then the app shows the honest real state: signed out, no instances, no news.

use iced::Color;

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

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub name: String,
    pub loader: String,
    pub version: String,
    /// Thumbnail gradient until real instance icons exist.
    pub colors: (Color, Color),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Instances {
    Loading,
    Ready(Vec<Instance>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewsItem {
    pub tag: Option<&'static str>,
    pub title: &'static str,
    pub excerpt: &'static str,
    pub date: &'static str,
    /// Abstract artwork colours until the backend delivers images.
    pub art: [Color; 3],
}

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
    pub selected_instance: usize,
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
            selected_instance: 0,
            news: News::Empty,
            activity: None,
            background_error: None,
        }
    }
}

impl Model {
    pub fn selected(&self) -> Option<&Instance> {
        match &self.instances {
            Instances::Ready(list) => list.get(self.selected_instance),
            Instances::Loading => None,
        }
    }

    /// Design preview with clearly labelled sample data: `ASTRA_PREVIEW=signed|loading|error`.
    /// Lets every designed state be reviewed before the real features exist.
    pub fn preview(name: &str) -> Option<Self> {
        let rgb = Color::from_rgb8;
        let player = "Spielername".to_string();
        let instances = vec![
            Instance {
                name: "Survival".into(),
                loader: "Fabric".into(),
                version: "1.21.4".into(),
                colors: (rgb(0x5B, 0x3F, 0xC4), rgb(0x2F, 0xA5, 0x8F)),
            },
            Instance {
                name: "Modded".into(),
                loader: "NeoForge".into(),
                version: "1.21.1".into(),
                colors: (rgb(0xC5, 0x8F, 0x3A), rgb(0x5B, 0x2F, 0x8F)),
            },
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
    let rgb = Color::from_rgb8;
    vec![
        NewsItem {
            tag: Some("Update"),
            title: "Beispiel: Astra Client 0.2 bringt Skin-Vorschau in 3D",
            excerpt: "So sieht eine Feature-Meldung aus: Bild, Tag, Titel, zwei Zeilen Auszug und Datum.",
            date: "21. Nov.",
            art: [
                rgb(0x8B, 0x6C, 0xF0),
                rgb(0x3F, 0xB5, 0xA3),
                rgb(0x2A, 0x1B, 0x5C),
            ],
        },
        NewsItem {
            tag: None,
            title: "Beispiel: Neue Instanz-Vorlagen",
            excerpt: "",
            date: "18. Nov.",
            art: [
                rgb(0xE9, 0xC7, 0x7B),
                rgb(0x7C, 0x3A, 0xED),
                rgb(0x3A, 0x25, 0x63),
            ],
        },
        NewsItem {
            tag: None,
            title: "Beispiel: Geplante Server-Wartung",
            excerpt: "",
            date: "12. Nov.",
            art: [
                rgb(0x6D, 0xD3, 0xC0),
                rgb(0xA7, 0x8B, 0xFA),
                rgb(0x1E, 0x2C, 0x52),
            ],
        },
        NewsItem {
            tag: None,
            title: "Beispiel: Tipps für bessere FPS",
            excerpt: "",
            date: "4. Nov.",
            art: [
                rgb(0xC4, 0xB5, 0xFD),
                rgb(0xE8, 0xA0, 0xBF),
                rgb(0x2B, 0x1A, 0x48),
            ],
        },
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
