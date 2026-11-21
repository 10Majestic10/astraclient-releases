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
}
