//! What characters give: loot tables ([`LootEntry`]) and shops ([`ShopSpec`]).

use super::*;

/// One line of a loot table: `item` drops with `chance` percent, `min..=max` of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LootEntry {
    pub item: String,
    /// Drop chance in percent (0-100).
    pub chance: f32,
    #[serde(default = "one")]
    pub min: u32,
    #[serde(default = "one")]
    pub max: u32,
}

impl LootEntry {
    pub fn new(item: &str, chance: f32, min: u32, max: u32) -> Self {
        LootEntry { item: item.to_string(), chance, min, max }
    }
}

/// Rolls a loot table: every entry independently drops with its chance. `rand01()` returns
/// numbers in 0..1, `range(min, max)` an integer in min..=max.
pub fn roll_loot(table: &[LootEntry], mut rand01: impl FnMut() -> f32, mut range: impl FnMut(u32, u32) -> u32) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for e in table.iter().filter(|e| !e.item.is_empty()) {
        if rand01() * 100.0 < e.chance {
            let (lo, hi) = (e.min.min(e.max), e.min.max(e.max));
            let n = range(lo, hi);
            if n == 0 {
                continue;
            }
            match out.iter_mut().find(|(i, _)| *i == e.item) {
                Some(x) => x.1 += n,
                None => out.push((e.item.clone(), n)),
            }
        }
    }
    out
}

/// One line of a merchant's stock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ShopEntry {
    /// The item sold (empty when it sells a vehicle).
    #[serde(default)]
    pub item: String,
    /// A vehicle sold instead of an item: bought, it is the party's and lies at the place of the
    /// world map where the party is. Its price is the line's, else the vehicle's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vehicle: String,
    /// How many the merchant has (ignored when `unlimited`).
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default)]
    pub unlimited: bool,
    /// Price in currency; 0 = the item's value.
    #[serde(default)]
    pub price: u32,
}

impl ShopEntry {
    pub fn new(item: &str, count: u32, price: u32) -> Self {
        ShopEntry { item: item.to_string(), vehicle: String::new(), count, unlimited: false, price }
    }
    /// Whether the merchant still has one to sell.
    pub fn available(&self) -> bool {
        self.unlimited || self.count > 0
    }
}

pub(super) fn one() -> u32 {
    1
}

/// A merchant: what they sell, for what, and what they pay for the player's items.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ShopSpec {
    /// Trade window title ("" = the character's name).
    #[serde(default)]
    pub title: String,
    /// Item used as money.
    #[serde(default = "default_currency")]
    pub currency: String,
    /// Stock (and prices) when the game starts.
    #[serde(default)]
    pub items: Vec<ShopEntry>,
    /// Percent of the price paid when the player sells an item; 0 = doesn't buy.
    #[serde(default = "default_sell_rate")]
    pub sell_rate: u32,
    /// Talking to the character opens the shop (after its Interact triggers). Otherwise
    /// only the "Open shop" action / open_shop() does.
    #[serde(default = "yes")]
    pub open_on_talk: bool,
}

fn default_currency() -> String {
    "coin".into()
}
fn default_sell_rate() -> u32 {
    50
}

impl Default for ShopSpec {
    fn default() -> Self {
        ShopSpec { title: String::new(), currency: default_currency(), items: Vec::new(), sell_rate: default_sell_rate(), open_on_talk: true }
    }
}

impl ShopSpec {
    /// What the merchant asks for one `item` (stock entries are looked up in `stock`).
    pub fn buy_price(stock: &[ShopEntry], item: &str, db: &Database) -> u32 {
        match stock.iter().find(|e| e.item == item) {
            Some(e) if e.price > 0 => e.price,
            _ => db.item(item).map_or(0, |d| d.value),
        }
    }
    /// What the merchant asks for one `item` in this shop: with a coin as the currency in copper
    /// pieces (the line's price in that coin, else the item's SRD cost, else its value in that
    /// coin), else in the currency item as [`ShopSpec::buy_price`].
    pub fn price(&self, stock: &[ShopEntry], item: &str, db: &Database) -> u32 {
        let worth = db.item(&self.currency).map_or(0, |d| d.coin_cp);
        if worth == 0 {
            return Self::buy_price(stock, item, db);
        }
        match stock.iter().find(|e| e.item == item) {
            Some(e) if e.price > 0 => e.price.saturating_mul(worth),
            _ => db.item(item).map_or(0, |d| if d.cost_cp > 0 { d.cost_cp } else { d.value.saturating_mul(worth) }),
        }
    }

    /// What the merchant pays for one `item` (None = won't buy it; money isn't bought).
    pub fn sell_price(&self, stock: &[ShopEntry], item: &str, db: &Database) -> Option<u32> {
        let coin = db.item(item).is_some_and(|d| d.coin_cp > 0) && db.item(&self.currency).is_some_and(|d| d.coin_cp > 0);
        if self.sell_rate == 0 || item == self.currency || coin {
            return None;
        }
        let base = self.price(stock, item, db);
        // (In u64: a price above some 429,000 gp times the rate is past u32.)
        (base > 0).then(|| (base as u64 * self.sell_rate as u64 / 100).clamp(1, u32::MAX as u64) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loot_rolls() {
        let table = vec![
            LootEntry::new("coin", 100.0, 1, 3),
            LootEntry::new("gem", 0.0, 1, 1),
            LootEntry::new("coin", 50.0, 2, 2),
            LootEntry::new("", 100.0, 1, 1),
        ];
        // rand01 = 0.4: 100% and 50% entries drop, 0% never; amounts come from `range`.
        let drops = roll_loot(&table, || 0.4, |lo, hi| hi.max(lo));
        assert_eq!(drops, vec![("coin".to_string(), 5)]);
        // rand01 = 0.6: only the 100% entry.
        assert_eq!(roll_loot(&table, || 0.6, |lo, _| lo), vec![("coin".to_string(), 1)]);
        // Old data without min / max: one item.
        let e: LootEntry = ron::from_str("(item: \"apple\", chance: 25.0)").unwrap();
        assert_eq!((e.min, e.max), (1, 1));
    }

    #[test]
    fn shop_prices() {
        let mut db = Database::default();
        for (id, value) in [("apple", 3), ("rock", 0), ("coin", 1)] {
            db.items.push(ItemDef { id: id.into(), name: id.into(), value, ..Default::default() });
        }
        let spec = ShopSpec { items: vec![ShopEntry::new("apple", 2, 10)], ..Default::default() };
        // Own price wins over the item's value; unlisted items use their value.
        assert_eq!(ShopSpec::buy_price(&spec.items, "apple", &db), 10);
        assert_eq!(ShopSpec::buy_price(&[], "apple", &db), 3);
        // Sells at 50 %, at least 1; worthless items and the currency can't be sold.
        assert_eq!(spec.sell_price(&spec.items, "apple", &db), Some(5));
        assert_eq!(spec.sell_price(&[], "apple", &db), Some(1));
        assert_eq!(spec.sell_price(&[], "rock", &db), None);
        assert_eq!(spec.sell_price(&[], "coin", &db), None);
        let closed = ShopSpec { sell_rate: 0, ..spec.clone() };
        assert_eq!(closed.sell_price(&spec.items, "apple", &db), None);
        // Older files without the new fields still load.
        let old: ShopSpec = ron::from_str("(items: [(item: \"apple\")])").unwrap();
        assert_eq!((old.currency.as_str(), old.sell_rate, old.open_on_talk, old.items[0].count), ("coin", 50, true, 1));
    }

    #[test]
    fn shop_prices_of_dear_things_do_not_overflow() {
        let mut db = Database::default();
        db.items.push(ItemDef { id: "gp".into(), name: "gp".into(), coin_cp: 100, ..Default::default() });
        for (id, value) in [("crown", 1_000_000), ("star", u32::MAX / 10)] {
            db.items.push(ItemDef { id: id.into(), name: id.into(), value, ..Default::default() });
        }
        let spec = ShopSpec { currency: "gp".into(), items: vec![ShopEntry::new("star", 1, u32::MAX / 10)], ..Default::default() };
        // A million gold pieces: 100,000,000 cp asked, half of it paid (times 50 is past u32).
        assert_eq!(spec.price(&[], "crown", &db), 100_000_000);
        assert_eq!(spec.sell_price(&[], "crown", &db), Some(50_000_000));
        // Past what u32 holds: as much as it holds.
        assert_eq!(spec.price(&[], "star", &db), u32::MAX);
        assert_eq!(spec.price(&spec.items, "star", &db), u32::MAX);
        assert_eq!(spec.sell_price(&spec.items, "star", &db), Some(u32::MAX / 2));
        let full = ShopSpec { sell_rate: 200, ..spec.clone() };
        assert_eq!(full.sell_price(&spec.items, "star", &db), Some(u32::MAX));
    }
}
