/// The sidebar destinations. Exactly these, in this order (plan: no "Kommt bald" entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Profile,
    Mods,
    Skins,
    Capes,
    Settings,
}

impl Route {
    /// Main entries at the top of the sidebar; `Settings` is pinned to the bottom separately.
    pub const MAIN: [Route; 4] = [Route::Profile, Route::Mods, Route::Skins, Route::Capes];

    pub fn label(self) -> &'static str {
        match self {
            Route::Profile => "Profile",
            Route::Mods => "Mods",
            Route::Skins => "Skins",
            Route::Capes => "Capes",
            Route::Settings => "Einstellungen",
        }
    }

    /// One honest sentence about what this area will do (shown until it exists).
    pub fn description(self) -> &'static str {
        match self {
            Route::Profile => "Hier steht bald dein Minecraft-Skin in 3D.",
            Route::Mods => "Mods für deine Instanzen finden, installieren und verwalten.",
            Route::Skins => "Skins hochladen, in 3D ansehen und mit einem Klick wechseln.",
            Route::Capes => "Deine Capes ansehen und das aktive Cape auswählen.",
            Route::Settings => "Speicher, Java, Darstellung und Updates an einem Ort.",
        }
    }
}
