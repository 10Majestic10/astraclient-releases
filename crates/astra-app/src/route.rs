/// The sidebar destinations. Exactly these, in this order (no "Kommt bald" entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    /// Home: skin, play action and news. The page the app opens on.
    #[default]
    Start,
    /// Account and Minecraft instances (the only place instances are managed).
    Profile,
    Mods,
    Skins,
    Capes,
    Clips,
    Settings,
}

impl Route {
    /// Main entries at the top of the sidebar; `Settings` is pinned to the bottom separately.
    pub const MAIN: [Route; 6] = [
        Route::Start,
        Route::Profile,
        Route::Mods,
        Route::Skins,
        Route::Capes,
        Route::Clips,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Route::Start => "Start",
            Route::Profile => "Profile",
            Route::Mods => "Mods",
            Route::Skins => "Skins",
            Route::Capes => "Capes",
            Route::Clips => "Clips",
            Route::Settings => "Einstellungen",
        }
    }

    /// One honest sentence about what this area does or will do.
    pub fn description(self) -> &'static str {
        match self {
            Route::Start => "Dein Skin, Spielen und die Neuigkeiten zu Astra Client.",
            Route::Profile => "Dein Konto, deine Instanzen und Einstellungen pro Instanz.",
            Route::Mods => "Mods für deine Instanzen finden, installieren und verwalten.",
            Route::Skins => "Skins hochladen, in 3D ansehen und mit einem Klick wechseln.",
            Route::Capes => "Deine Capes ansehen und das aktive Cape auswählen.",
            Route::Clips => "Besondere Momente per Hotkey als Video speichern und ansehen.",
            Route::Settings => "Speicher, Java, Darstellung und Updates an einem Ort.",
        }
    }

    /// Case-insensitive lookup by label (preview: `ASTRA_PREVIEW=signed@profile`).
    pub fn from_label(label: &str) -> Option<Route> {
        Route::MAIN
            .into_iter()
            .chain([Route::Settings])
            .find(|r| r.label().eq_ignore_ascii_case(label))
    }

    /// News belong to the home page only.
    pub fn shows_news(self) -> bool {
        self == Route::Start
    }
}

#[cfg(test)]
mod tests {
    use super::Route;

    #[test]
    fn start_is_home_and_sidebar_order_is_fixed() {
        assert_eq!(Route::default(), Route::Start);
        assert_eq!(
            Route::MAIN.map(Route::label),
            ["Start", "Profile", "Mods", "Skins", "Capes", "Clips"]
        );
    }

    #[test]
    fn from_label_finds_pages_and_rejects_unknown() {
        assert_eq!(Route::from_label("profile"), Some(Route::Profile));
        assert_eq!(Route::from_label("Einstellungen"), Some(Route::Settings));
        assert_eq!(Route::from_label(""), None);
    }

    #[test]
    fn news_only_on_start() {
        let with_news: Vec<_> = Route::MAIN
            .into_iter()
            .chain([Route::Settings])
            .filter(|r| r.shows_news())
            .collect();
        assert_eq!(with_news, [Route::Start]);
    }
}
