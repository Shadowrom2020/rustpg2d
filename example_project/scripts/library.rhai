// Script functions that came with assets from the asset library or asset packages
// (spells, triggers). Edit them like any other script.

// Create Food and Water: what a bag holds of the 45 pounds of food and 30 gallons of water.
fn cast_food_and_water(caster, x, y, slot) {
    give_item("rations-1-day", 10);
    give_item("waterskin", 10);
}

// Goodberry: ten magic berries in the caster's bag (each one heals 1 hit point and feeds for a day).
fn cast_goodberry(caster, x, y, slot) {
    give_item("goodberry", 10);
}
