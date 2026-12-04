// Minimap plugin: its key (N unless the player or the project changed it) hides and shows the
// minimap. The HUD element "map" is hidden while the flag minimap_hidden is set, so the choice is
// kept in the save.

fn minimap_toggle() {
    set_flag("minimap_hidden", !flag("minimap_hidden"));
}
