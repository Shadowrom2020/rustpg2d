//! Merchant trade window: the merchant's stock on the left, the player's items on the right.
//!
//! Click a row to select it, click its price button (or double-click the row, or press
//! Enter / E) to buy or sell one; hold Shift for up to ten. Up/Down select, Left/Right or
//! Tab switch sides, the mouse wheel moves the selection up / down, Esc closes.
//!
//! Whose bag (0.44): the one who opened the shop (talking to the merchant: whoever speaks, [`Game::actor`]) trades
//! from its own bag, the hero's inventory or a party member's; the purse is the party's one. A click on the right-hand
//! list's title passes the trading to the next of the party standing near the merchant.

use gfx::prelude::*;

use super::input::{self, Act};
use super::ui::{panel, ListClick, ScrollList, PAD};
use super::{skin, Game};
use crate::defs::{ShopEntry, ShopSpec};
use super::text::{draw_text, measure_text};
use crate::item_category::StoreTab;

const ROW: f32 = 44.0;
const ROWS: usize = 8;
const COL_W: f32 = 380.0;
const TITLE_H: f32 = 44.0;
/// The window's help line.
const HINT: &str = "Click price / {key:confirm}: trade one   {key:run}: ten   {key:up} / {key:down}: select   {key:left} / {key:right}: switch side   {key:next_tab} / 1-6: filter   {key:cancel}: close";
/// The filter tabs' row above each list.
const TABS_H: f32 = 30.0;
/// Tiles from the merchant within which one of the party may trade from its bag (a click on the list's title).
const NEAR_TILES: f32 = 6.0;
const FOOT_H: f32 = 96.0;

/// The footer's height: the item's name, two lines of its description and the help line, which
/// keeps clear of the panel's frame (a skin with a thicker frame makes it taller).
fn foot_h() -> f32 {
    FOOT_H + (skin::inset() - 5.0).max(0.0)
}
/// The trade buttons' narrowest width.
const BTN_W: f32 = 108.0;
/// What a row's name keeps beside its trade button at least (the button grows up to there).
const NAME_MIN: f32 = 140.0;
/// The trade buttons' font size, and the smallest it gets before a list drops the word.
const BTN_FONT: f32 = 18.0;
const BTN_FONT_MIN: f32 = 14.0;
/// Room around a button's text.
const BTN_PAD: f32 = 16.0;

/// A list's trade buttons: one width and one font size for all its rows, and whether they say
/// "Buy" / "Sell" before the price, in all of them or in none (the help line still says what a
/// click does): a column that reads the same down the list, in any language.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Buttons {
    w: f32,
    size: f32,
    word: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShopSide {
    Merchant,
    Player,
}

impl ShopSide {
    fn idx(self) -> usize {
        self as usize
    }
    fn other(self) -> ShopSide {
        match self {
            ShopSide::Merchant => ShopSide::Player,
            ShopSide::Player => ShopSide::Merchant,
        }
    }
}

#[derive(Default)]
pub(super) struct ShopUi {
    /// Entity uid of the merchant being traded with.
    open: Option<u32>,
    /// Merchant to open once the current event sequence has finished.
    pub pending: Option<u32>,
    side: Option<ShopSide>,
    /// The merchant's and the player's list.
    lists: [ScrollList; 2],
    /// Each list's filter tab.
    tabs: [StoreTab; 2],
    /// Whose bag the right-hand list is (0.44): a party member's runtime uid, None = the hero's inventory.
    bag: Option<u32>,
    /// Result of the last trade (shown in the footer) and when it happened.
    msg: Option<(String, bool, f64)>,
    /// Prices the `buy` / `sell` script hooks set, by (merchant side, item): worked out when the
    /// window opens and after each trade, not every frame (None = not interested).
    hooked: std::collections::HashMap<(bool, String), Option<u32>>,
}

impl ShopUi {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }
    pub fn close(&mut self) {
        self.open = None;
        self.pending = None;
    }
}

/// One line in either list.
struct Row {
    item: String,
    /// A vehicle for sale instead of an item (`ShopEntry::vehicle`; `item` is empty then).
    vehicle: String,
    /// Stock / owned count (None = unlimited).
    count: Option<u32>,
    /// Price per piece (None = the merchant won't buy it).
    price: Option<u32>,
}

struct Layout {
    panel: Rect,
    lists: [Rect; 2],
    close: Rect,
    foot: Rect,
}

fn layout() -> Layout {
    let (sw, sh) = (screen_width(), screen_height());
    let w = 2.0 * COL_W + 3.0 * PAD;
    let h = TITLE_H + TABS_H + ROWS as f32 * ROW + foot_h() + 3.0 * PAD;
    let x = ((sw - w) / 2.0).max(4.0).round();
    let y = ((sh - h) / 2.0).max(4.0).round();
    let list = |k: f32| Rect::new(x + PAD + k * (COL_W + PAD), y + TITLE_H + TABS_H + PAD, COL_W, ROWS as f32 * ROW);
    Layout {
        panel: Rect::new(x, y, w, h),
        lists: [list(0.0), list(1.0)],
        close: Rect::new(x + w - 30.0, y + 8.0, 22.0, 22.0),
        foot: Rect::new(x + PAD, y + TITLE_H + TABS_H + 2.0 * PAD + ROWS as f32 * ROW, w - 2.0 * PAD, foot_h()),
    }
}

fn row_rect(list: Rect, k: usize) -> Rect {
    Rect::new(list.x, list.y + k as f32 * ROW, list.w, ROW - 4.0)
}

fn button_rect(row: Rect, w: f32) -> Rect {
    Rect::new(row.x + row.w - w - 6.0, row.y + 6.0, w, row.h - 12.0)
}

/// The trade buttons for these labels (each with the word and the price alone): the word kept
/// while the widest of them fits, at [`BTN_FONT`] or smaller down to [`BTN_FONT_MIN`], in a button
/// that leaves the name [`NAME_MIN`]; else the prices alone the same way.
fn buttons_for(labels: &[(String, String)]) -> Buttons {
    let most = COL_W - 56.0 - NAME_MIN;
    for word in [true, false] {
        // (The widest at the full size is the one to fit: the others are narrower at any size.)
        let widest = labels.iter().map(|(l, p)| if word { l } else { p }).map(|t| (super::text::measure_plain(t, BTN_FONT).width, t)).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, t)) = widest else { return Buttons { w: BTN_W, size: BTN_FONT, word: true } };
        let size = super::text::fit_size(t, BTN_FONT, most - BTN_PAD, BTN_FONT_MIN);
        let w = super::text::measure_plain(t, size).width + BTN_PAD;
        if w <= most {
            return Buttons { w: w.max(BTN_W).ceil(), size, word };
        }
    }
    Buttons { w: most, size: BTN_FONT_MIN, word: false }
}

impl Game {
    /// The trade or the crafting window is open (both block the other windows).
    pub(super) fn shop_open(&self) -> bool {
        self.shop.is_open() || self.crafting.is_open()
    }

    /// The *Shop stock* action: adds `count` of `item` to merchant `i`'s stock (a new line at
    /// `price`), or sets it (0 removes the line). Unlimited lines stay unlimited.
    pub(super) fn change_stock(&mut self, i: usize, item: &str, op: crate::events::VarOp, count: u32, price: u32) {
        let uid = self.loaded.entities[i].uid;
        match self.shop_stock(uid) {
            Some(stock) => apply_stock(stock, item, op, count, price),
            None => eprintln!("[game] Shop stock: {} is no merchant", self.loaded.entities[i].def),
        }
    }

    /// What merchants on the current map have, for `stock_of()`: (uid, name, [(item, count)]),
    /// unlimited lines as 999.
    pub(super) fn merchant_stock(&self) -> Vec<crate::script::MerchantStock> {
        self.loaded
            .entities
            .iter()
            .filter(|e| e.active)
            .filter_map(|e| {
                let saved = self.saved_stock(e.uid).cloned();
                let stock = saved.or_else(|| self.shop_spec(e.uid).map(|s| s.items))?;
                Some((e.uid, e.name.clone(), stock.into_iter().map(|l| (l.item, if l.unlimited { 999 } else { l.count })).collect()))
            })
            .collect()
    }

    /// Where the merchant with runtime `uid` is placed: its home map, its uid there and its
    /// placed instance. A character visiting from another map (its daily schedule) is placed
    /// on its home map, and so are its shop and saved stock, the same wherever it stands.
    fn merchant_home(&self, uid: u32) -> Option<(&str, u32, &crate::entity::EntityInstance)> {
        let visitor = self.loaded.entities.iter().find(|e| e.uid == uid).and_then(|e| e.visitor.as_deref());
        match visitor {
            Some(v) => {
                let def = self.visitor_defs.as_deref()?.iter().find(|d| d.home == v.map && d.inst.uid == v.uid)?;
                Some((def.home.as_str(), v.uid, &def.inst))
            }
            None => Some((self.loaded.map.name.as_str(), uid, self.loaded.map.entity(uid)?)),
        }
    }

    /// The merchant spec of a character on the current map (a visitor's from its home map).
    pub(super) fn shop_spec(&self, uid: u32) -> Option<ShopSpec> {
        let (_, _, e) = self.merchant_home(uid)?;
        self.project.db.shop_of(e).cloned()
    }

    /// A merchant's saved stock, if it has traded yet.
    fn saved_stock(&self, uid: u32) -> Option<&Vec<ShopEntry>> {
        let (map, home_uid, _) = self.merchant_home(uid)?;
        self.world.shops.get(map)?.get(&home_uid)
    }

    /// Current stock of a merchant (created from its spec the first time).
    pub(super) fn shop_stock(&mut self, uid: u32) -> Option<&mut Vec<ShopEntry>> {
        let (map, home_uid) = self.merchant_home(uid).map(|(m, u, _)| (m.to_string(), u))?;
        if self.world.shops.get(&map).is_none_or(|m| !m.contains_key(&home_uid)) {
            let spec = self.shop_spec(uid)?;
            let stock = spec.items.into_iter().filter(|e| !e.item.is_empty() || !e.vehicle.is_empty()).collect();
            self.world.shops.entry(map.clone()).or_default().insert(home_uid, stock);
        }
        self.world.shops.get_mut(&map)?.get_mut(&home_uid)
    }

    /// Queues the trade window of a merchant (opens once the current events have finished).
    /// `talk`: opened by talking to the character (respects `open_on_talk`).
    pub(super) fn try_open_shop(&mut self, i: usize, talk: bool) -> bool {
        let uid = self.loaded.entities[i].uid;
        match self.shop_spec(uid) {
            Some(spec) if !talk || spec.open_on_talk => {
                self.shop_stock(uid);
                self.shop.pending = Some(uid);
                true
            }
            _ => false,
        }
    }

    /// Who trades: the placed character's own name (`beth` reads "Beth"), or its definition's where it has none or only a
    /// technical one (`farmer_2`).
    pub fn merchant_name(&self, uid: u32) -> String {
        let Some((_, _, e)) = self.merchant_home(uid) else { return "Merchant".into() };
        let name = e.name.trim();
        if !name.is_empty() && !name.contains('_') {
            return super::journal::display_name(name);
        }
        self.project.db.character(&e.def).map_or("Merchant".into(), |d| d.name.clone())
    }

    /// Window title: the shop's title (in the player's language) or the merchant's name.
    pub fn shop_title(&self, uid: u32) -> String {
        match self.shop_spec(uid) {
            Some(s) if !s.title.is_empty() => crate::lang::tr(&s.title),
            _ => self.merchant_name(uid),
        }
    }

    fn shop_msg(&mut self, text: String, ok: bool) {
        self.shop.msg = Some((text, ok, get_time()));
    }

    /// The rows of a side under its filter tab.
    fn shop_rows(&self, side: ShopSide) -> Vec<Row> {
        let tab = self.shop.tabs[side.idx()];
        let ammo = crate::item_category::ammo_of(&self.project.db);
        let mut rows = self.shop_rows_all(side);
        // (A vehicle is under every tab.)
        rows.retain(|r| !r.vehicle.is_empty() || tab.keeps(crate::item_category::category_of(&self.project.db, &r.item, &ammo)));
        rows
    }

    /// The filter tabs a side offers (none when its items fit under one).
    fn shop_tabs(&self, side: ShopSide) -> Vec<StoreTab> {
        let ammo = crate::item_category::ammo_of(&self.project.db);
        let cats: Vec<_> = self.shop_rows_all(side).iter().filter(|r| r.vehicle.is_empty()).map(|r| crate::item_category::category_of(&self.project.db, &r.item, &ammo)).collect();
        StoreTab::offered(&cats)
    }

    /// Every row of a side.
    fn shop_rows_all(&self, side: ShopSide) -> Vec<Row> {
        let Some(uid) = self.shop.open else { return Vec::new() };
        let Some(spec) = self.shop_spec(uid) else { return Vec::new() };
        let empty = Vec::new();
        let stock = self.saved_stock(uid).unwrap_or(&empty);
        let db = &self.project.db;
        // (Haggling is content since the SRD rules: a Persuasion check and the buy / sell hooks.)
        let cheaper = |p: u32| p;
        let better = |p: u32| p.max(1);
        match side {
            ShopSide::Merchant => stock
                .iter()
                .filter(|e| e.available())
                .map(|e| Row {
                    item: e.item.clone(),
                    vehicle: e.vehicle.clone(),
                    count: (!e.unlimited).then_some(e.count),
                    price: if e.vehicle.is_empty() { self.shop.hooked.get(&(true, e.item.clone())).copied().unwrap_or(Some(cheaper(spec.price(stock, &e.item, db)))) } else { Some(self.vehicle_price(&spec, e)) },
                })
                .collect(),
            ShopSide::Player => {
                let mut rows: Vec<Row> = Vec::new();
                let purse = self.currency_worth(&spec.currency) > 0;
                let member_bag = self.trader_index().map(|i| self.loaded.entities[i].inventory.clone()).unwrap_or_default();
                let bag: Vec<&crate::inventory::ItemStack> = match self.trader_index() {
                    Some(_) => member_bag.iter().filter(|s| s.count > 0).collect(),
                    None => self.world.hero.inventory.slots.iter().flatten().collect(),
                };
                for s in bag {
                    // (The money itself isn't for sale: the currency, any coin in a purse shop.)
                    // (Nor is a dead member's body.)
                    if s.item == spec.currency || (purse && db.item(&s.item).is_some_and(|d| d.coin_cp > 0)) || crate::state::body_of(&s.item).is_some() {
                        continue;
                    }
                    match rows.iter_mut().find(|r| r.item == s.item) {
                        Some(r) => r.count = Some(r.count.unwrap_or(0) + s.count),
                        None => rows.push(Row {
                            item: s.item.clone(),
                            vehicle: String::new(),
                            count: Some(s.count),
                            price: self.shop.hooked.get(&(false, s.item.clone())).copied().unwrap_or_else(|| spec.sell_price(stock, &s.item, db).map(better)),
                        }),
                    }
                }
                rows
            }
        }
    }

    /// Asks the `buy` and `sell` script hooks for the prices of the open window's rows.
    fn refresh_shop_prices(&mut self) {
        self.shop.hooked.clear();
        let Some(uid) = self.shop.open else { return };
        let (buy, sell) = (self.hooked("buy"), self.hooked("sell"));
        if !buy && !sell {
            return;
        }
        use crate::hooks::{int, map};
        let merchant = self.merchant_home(uid).map(|(_, _, e)| e.name.clone()).unwrap_or_default();
        let mut prices = std::collections::HashMap::new();
        for (merchant_side, hook, on) in [(true, "buy", buy), (false, "sell", sell)] {
            if !on {
                continue;
            }
            let side = if merchant_side { ShopSide::Merchant } else { ShopSide::Player };
            for row in self.shop_rows_all(side).into_iter().filter(|r| r.vehicle.is_empty()) {
                let price = row.price.map_or(-1, |p| p as i64);
                let m = self.hook(hook, map([("item", row.item.clone().into()), ("price", price.into()), ("merchant", merchant.clone().into())]));
                let p = int(&m, "price", price);
                prices.insert((merchant_side, row.item), (p >= 0).then_some(p.min(u32::MAX as i64) as u32));
            }
        }
        self.shop.hooked = prices;
    }

    /// The shop's currency and what the hero has of it (a coin currency: the purse in cp).
    fn money(&self) -> (String, u32) {
        let cur = self.shop.open.and_then(|u| self.shop_spec(u)).map_or_else(|| "coin".to_string(), |s| s.currency);
        let n = if self.currency_worth(&cur) > 0 { self.money_cp() } else { self.world.item_count(&cur) };
        (cur, n)
    }

    /// A price as the shop shows it (coins: `1 gp 5 sp`).
    fn price_text(&self, cur: &str, price: u32) -> String {
        if self.currency_worth(cur) > 0 {
            Self::format_cp(price)
        } else {
            price.to_string()
        }
    }

    /// A row's trade button text with the word ("Sell 2 gp 5 sp", translated) and the price
    /// alone; "-" for what the merchant won't buy.
    fn trade_label(&self, side: ShopSide, cur: &str, price: Option<u32>) -> (String, String) {
        let Some(pr) = price else { return ("-".into(), "-".into()) };
        let p = self.price_text(cur, pr);
        // (Translated as "Buy {}" / "Sell {}".)
        let with_word = if side == ShopSide::Merchant { format!("Buy {p}") } else { format!("Sell {p}") };
        (crate::lang::tr_ui(&with_word).into_owned(), p)
    }

    /// The trade buttons of a side's list as its filter shows it ([`buttons_for`]: all its rows,
    /// so the column stays the same while the list scrolls).
    fn shop_buttons(&self, side: ShopSide) -> Buttons {
        let (cur, _) = self.money();
        let labels: Vec<(String, String)> = self.shop_rows(side).iter().map(|r| self.trade_label(side, &cur, r.price)).collect();
        buttons_for(&labels)
    }

    /// What a vehicle of the stock costs: the line's price in the shop's coin, else the vehicle's
    /// price (in cp; in an old project's currency item, as many of it).
    fn vehicle_price(&self, spec: &ShopSpec, e: &ShopEntry) -> u32 {
        let worth = self.currency_worth(&spec.currency);
        match (e.price, worth) {
            (p, w) if p > 0 && w > 0 => p.saturating_mul(w),
            (p, _) if p > 0 => p,
            _ => self.project.db.vehicle(&e.vehicle).map_or(0, |v| v.price),
        }
    }

    /// The name a row shows: its item's, or its vehicle's.
    fn row_name(&self, row: &Row) -> String {
        if row.vehicle.is_empty() {
            self.item_name(&row.item)
        } else {
            self.project.db.vehicle(&row.vehicle).map_or(row.vehicle.clone(), |v| v.name.clone())
        }
    }

    /// Buys vehicle row `row`: it is the party's, lying at the place of the world map where the
    /// party is. Returns 1 when it was bought.
    fn buy_vehicle(&mut self, uid: u32, row: &Row) -> u32 {
        let (cur, money) = self.money();
        let price = row.price.unwrap_or(0);
        if money < price {
            let msg = if self.currency_worth(&cur) > 0 { "Not enough money.".to_string() } else { format!("Not enough {}.", self.item_name(&cur).to_lowercase()) };
            self.shop_msg(msg, false);
            return 0;
        }
        if self.currency_worth(&cur) > 0 {
            self.pay_cp(price);
        } else {
            self.world.take_item(&cur, price);
        }
        self.give_vehicle_here(&row.vehicle);
        if let Some(e) = self.shop_stock(uid).and_then(|s| s.iter_mut().find(|e| e.vehicle == row.vehicle)) {
            if !e.unlimited {
                e.count -= 1.min(e.count);
            }
        }
        self.audio.play(&self.project.config.sfx.pickup);
        let name = self.row_name(row);
        self.shop_msg(format!("Bought {name}"), true);
        1
    }

    /// Buys up to `n` of merchant row `k`. Returns how many were bought.
    fn buy(&mut self, k: usize, n: u32) -> u32 {
        let Some(uid) = self.shop.open else { return 0 };
        let Some(row) = self.shop_rows(ShopSide::Merchant).into_iter().nth(k) else { return 0 };
        if !row.vehicle.is_empty() {
            return self.buy_vehicle(uid, &row);
        }
        let (cur, mut money) = self.money();
        let price = row.price.unwrap_or(0);
        let mut bought = 0;
        while bought < n && row.count.is_none_or(|c| bought < c) {
            if money < price {
                if bought == 0 {
                    // (Coins: money; an old project's currency item: its name.)
                    let msg = if self.currency_worth(&cur) > 0 { "Not enough money.".to_string() } else { format!("Not enough {}.", self.item_name(&cur).to_lowercase()) };
                    self.shop_msg(msg, false);
                }
                break;
            }
            if self.trader_give(&row.item) {
                if bought == 0 {
                    let msg = match self.trader_index() {
                        Some(i) => crate::lang::tr_ui("{}'s bag is full.").replacen("{}", &self.display_name(i), 1),
                        None => "Your inventory is full.".into(),
                    };
                    self.shop_msg(msg, false);
                }
                break;
            }
            if self.currency_worth(&cur) > 0 {
                self.pay_cp(price);
            } else {
                self.world.take_item(&cur, price);
            }
            money -= price;
            bought += 1;
        }
        if bought > 0 {
            if let Some(e) = self.shop_stock(uid).and_then(|s| s.iter_mut().find(|e| e.item == row.item)) {
                if !e.unlimited {
                    e.count -= bought.min(e.count);
                }
            }
            self.audio.play(&self.project.config.sfx.pickup);
            self.refresh_shop_prices();
            let name = self.item_name(&row.item);
            self.shop_msg(if bought > 1 { format!("Bought {bought} {name}") } else { format!("Bought {name}") }, true);
        }
        bought
    }

    /// Sells up to `n` of player row `k`. Returns how many were sold.
    fn sell(&mut self, k: usize, n: u32) -> u32 {
        let Some(uid) = self.shop.open else { return 0 };
        let Some(row) = self.shop_rows(ShopSide::Player).into_iter().nth(k) else { return 0 };
        let Some(price) = row.price else {
            self.shop_msg(format!("{} isn't interested in that.", self.merchant_name(uid)), false);
            return 0;
        };
        let (cur, _) = self.money();
        let base = match self.shop_stock(uid) {
            Some(s) => s.clone(),
            None => return 0,
        };
        let purse = self.currency_worth(&cur) > 0;
        // (A purse shop stocks what it bought at the item's own price.)
        let base = if purse { 0 } else { ShopSpec::buy_price(&base, &row.item, &self.project.db) };
        let mut sold = 0;
        while sold < n && sold < row.count.unwrap_or(0) {
            if !self.trader_take(&row.item) {
                break;
            }
            // Payment must fit (normally the freed slot makes room).
            if purse {
                let left = self.give_cp(price);
                if left > 0 {
                    self.pay_cp(price - left);
                    self.trader_give(&row.item);
                    if sold == 0 {
                        self.shop_msg("No room for the payment.".into(), false);
                    }
                    break;
                }
                sold += 1;
                continue;
            }
            let left = self.world.give_item(&cur, price);
            if left > 0 {
                self.world.take_item(&cur, price - left);
                self.trader_give(&row.item);
                if sold == 0 {
                    self.shop_msg("No room for the payment.".into(), false);
                }
                break;
            }
            sold += 1;
        }
        if sold > 0 {
            // The merchant now sells it (at their price, or the item's value).
            if let Some(stock) = self.shop_stock(uid) {
                match stock.iter_mut().find(|e| e.item == row.item) {
                    Some(e) if e.unlimited => {}
                    Some(e) => e.count += sold,
                    None => stock.push(ShopEntry::new(&row.item, sold, if base > 0 { base } else { 0 })),
                }
            }
            self.audio.play(&self.project.config.sfx.pickup);
            self.refresh_shop_prices();
            let name = self.item_name(&row.item);
            let total = self.price_text(&cur, sold.saturating_mul(price));
            self.shop_msg(if sold > 1 { format!("Sold {sold} {name} for {total}") } else { format!("Sold {name} for {total}") }, true);
        }
        sold
    }

    /// The party member whose bag the right-hand list is (its entity index), None: the hero's inventory.
    fn trader_index(&self) -> Option<usize> {
        let uid = self.shop.bag?;
        self.loaded.entities.iter().position(|e| e.uid == uid && e.active && e.companion.is_some())
    }

    /// One `item` bought into the trader's bag. True when it didn't fit (nothing changed then).
    fn trader_give(&mut self, item: &str) -> bool {
        let Some(i) = self.trader_index() else { return self.world.give_item(item, 1) > 0 };
        let mut bag = self.member_bag(i);
        if bag.add(item, 1) > 0 {
            return true;
        }
        self.set_member_bag(i, &bag);
        false
    }

    /// One `item` sold out of the trader's bag (not what it wears). False when it has none.
    fn trader_take(&mut self, item: &str) -> bool {
        let Some(i) = self.trader_index() else { return self.world.take_item(item, 1) > 0 };
        let mut bag = self.member_bag(i);
        if bag.remove(item, 1) == 0 {
            return false;
        }
        self.set_member_bag(i, &bag);
        true
    }

    /// Who of the party may trade from their bag here: the hero, then each member on its feet, standing within
    /// [`NEAR_TILES`] of the merchant (the one trading now always).
    fn shop_traders(&self) -> Vec<Option<u32>> {
        let Some(at) = self.shop.open.and_then(|u| self.loaded.entities.iter().find(|e| e.uid == u)).map(|e| e.body.pos) else { return vec![self.shop.bag] };
        let near = NEAR_TILES * self.ts();
        let mut v: Vec<Option<u32>> = Vec::new();
        if self.player.pos.distance(at) <= near || self.shop.bag.is_none() {
            v.push(None);
        }
        for (i, e) in self.loaded.entities.iter().enumerate() {
            if e.active && e.companion.as_ref().is_some_and(|l| !l.map.is_empty()) && !self.is_down(i) && (e.body.pos.distance(at) <= near || self.shop.bag == Some(e.uid)) {
                v.push(Some(e.uid));
            }
        }
        v
    }

    /// The trading passes to the next of the party near the merchant (a click on the list's title).
    fn next_trader(&mut self) {
        let v = self.shop_traders();
        if v.len() < 2 {
            return;
        }
        let at = v.iter().position(|w| *w == self.shop.bag).unwrap_or(0);
        self.shop.bag = v[(at + 1) % v.len()];
        self.shop.lists[ShopSide::Player.idx()] = Default::default();
        self.refresh_shop_prices();
    }

    /// The right-hand list's title: "Your items", or the member's ("Fenwick's items").
    fn trader_title(&self) -> String {
        match self.trader_index() {
            Some(i) => crate::lang::tr_ui("{}'s items").replacen("{}", &self.display_name(i), 1),
            None => crate::lang::tr_ui("Your items").into_owned(),
        }
    }

    /// The right-hand list's title, where a click passes the trading on.
    fn trader_title_rect(&self, l: &Layout) -> Rect {
        let list = l.lists[ShopSide::Player.idx()];
        Rect::new(list.x, l.panel.y + 6.0, measure_text(&self.trader_title(), None, 28, 1.0).width.max(60.0), 32.0)
    }

    /// Screen position of the right-hand list's title (autoplay's `shop bag`): a click passes the trading on.
    pub fn shop_bag_pos(&self) -> Option<Vec2> {
        self.shop.open?;
        Some(self.trader_title_rect(&layout()).center())
    }

    fn trade(&mut self, side: ShopSide, k: usize) {
        let n = if input::act_down(Act::Run) { 10 } else { 1 };
        match side {
            ShopSide::Merchant => self.buy(k, n),
            ShopSide::Player => self.sell(k, n),
        };
        self.clamp_selection();
    }

    fn clamp_selection(&mut self) {
        for side in [ShopSide::Merchant, ShopSide::Player] {
            let n = self.shop_rows(side).len();
            self.shop.lists[side.idx()].clamp(n, ROWS);
        }
    }

    /// Shows a side's items under filter tab `t` (from the top of the list).
    fn set_shop_tab(&mut self, side: ShopSide, t: StoreTab) {
        let s = side.idx();
        if self.shop.tabs[s] != t {
            self.shop.tabs[s] = t;
            self.shop.lists[s] = Default::default();
        }
        self.clamp_selection();
    }

    /// The filter tabs of a side above its list, sized to their names.
    fn shop_tab_rects(&self, side: ShopSide, l: &Layout) -> Vec<(StoreTab, Rect)> {
        let tabs = self.shop_tabs(side);
        let list = l.lists[side.idx()];
        tab_rects(&tabs, Rect::new(list.x, list.y - TABS_H - 2.0, list.w, TABS_H - 4.0))
    }

    /// Screen position of a filter tab (`all`, `weapons`…) of the open shop's merchant list or,
    /// with `sell`, of the player's (for automated play-throughs).
    pub fn shop_tab_pos(&self, id: &str, sell: bool) -> Option<Vec2> {
        self.shop.open?;
        let side = if sell { ShopSide::Player } else { ShopSide::Merchant };
        self.shop_tab_rects(side, &layout()).into_iter().find(|(t, _)| t.id() == id).map(|(_, r)| r.center())
    }

    /// Open merchant and its stock (for automated play-throughs).
    pub(super) fn shop_status(&self) -> Option<String> {
        let uid = self.shop.open?;
        let stock = self.saved_stock(uid)?;
        // (A vehicle as `vehicle:ID`.)
        let name = |e: &ShopEntry| if e.vehicle.is_empty() { e.item.clone() } else { format!("vehicle:{}", e.vehicle) };
        let list: Vec<String> = stock.iter().map(|e| if e.unlimited { format!("{}:inf", name(e)) } else { format!("{}:{}", name(e), e.count) }).collect();
        let msg = self.shop.msg.as_ref().map_or("", |m| m.0.as_str());
        let tabs = |side: ShopSide| {
            // (The chosen tab in capitals.)
            let v: Vec<String> = self.shop_tabs(side).iter().map(|t| if *t == self.shop.tabs[side.idx()] { t.id().to_uppercase() } else { t.id().to_string() }).collect();
            format!("{}:{}", v.join("/"), self.shop_rows(side).len())
        };
        // (Each list's trade buttons: with the word or the price alone, their font size and width.)
        let buttons = |side: ShopSide| {
            let b = self.shop_buttons(side);
            format!("{}@{}:{}", if b.word { "word" } else { "price" }, b.size, b.w)
        };
        Some(format!(
            "{} [{}] msg={msg:?} bag={} side={:?} sel={:?} scroll={:?} tabs={}|{} buttons={}|{}",
            self.shop_title(uid),
            list.join(" "),
            self.trader_index().map_or_else(|| "player".to_string(), |i| self.who_key(super::turns::Who::Npc(self.loaded.entities[i].uid))),
            self.shop.side,
            self.shop.lists.each_ref().map(|l| l.sel),
            self.shop.lists.each_ref().map(|l| l.scroll),
            tabs(ShopSide::Merchant),
            tabs(ShopSide::Player),
            buttons(ShopSide::Merchant),
            buttons(ShopSide::Player)
        ))
    }

    /// Screen position of a row's trade button (for automated play-throughs):
    /// side "buy" or "sell", `k` = row index.
    pub fn shop_button_pos(&self, side: &str, k: usize) -> Option<Vec2> {
        let side = if side == "sell" { ShopSide::Player } else { ShopSide::Merchant };
        let l = layout();
        let vis = k.checked_sub(self.shop.lists[side.idx()].scroll).filter(|v| *v < ROWS)?;
        (k < self.shop_rows(side).len()).then(|| button_rect(row_rect(l.lists[side.idx()], vis), self.shop_buttons(side).w).center())
    }

    /// Handles the trade window. Returns (key consumed, mouse consumed).
    pub(super) fn update_shop_ui(&mut self, allow: bool) -> (bool, bool) {
        if !allow {
            return (false, false);
        }
        if let Some(uid) = self.shop.pending.take() {
            self.inv.close();
            self.shop.open = Some(uid);
            // (Whoever opened it trades from its own bag: the one who acts.)
            self.shop.bag = match self.actor() {
                super::turns::Who::Npc(m) if self.loaded.entities.iter().any(|e| e.uid == m && e.companion.is_some()) => Some(m),
                _ => None,
            };
            self.shop.side = Some(ShopSide::Merchant);
            self.shop.lists = Default::default();
            self.shop.tabs = Default::default();
            self.shop.msg = None;
            self.refresh_shop_prices();
            self.audio.play(&self.project.config.sfx.open_container);
        }
        if !self.shop.is_open() {
            return (false, false);
        }
        let l = layout();
        let m = input::mouse_pos();
        if input::any_act_pressed(&[Act::Cancel, Act::Character]) || (input::mouse_pressed(MouseButton::Left) && l.close.contains(m)) {
            self.shop.close();
            return (true, true);
        }
        let side = self.shop.side.unwrap_or(ShopSide::Merchant);
        if input::any_act_pressed(&[Act::Left, Act::Right]) {
            self.shop.side = Some(side.other());
        }
        let side = self.shop.side.unwrap_or(ShopSide::Merchant);
        let s = side.idx();
        // The active list's filter: Tab / Shift+Tab step through its tabs, 1-6 pick one.
        let tabs = self.shop_tabs(side);
        if !tabs.is_empty() {
            let at = tabs.iter().position(|t| *t == self.shop.tabs[s]).unwrap_or(0);
            let pick = if input::act_pressed(Act::NextTab) {
                Some((at + 1) % tabs.len())
            } else if input::act_pressed(Act::PrevTab) {
                Some((at + tabs.len() - 1) % tabs.len())
            } else {
                Act::QUICK.iter().position(|a| input::act_pressed(*a)).filter(|k| *k < tabs.len())
            };
            if let Some(k) = pick {
                self.set_shop_tab(side, tabs[k]);
            }
        }
        if input::act_pressed(Act::Down) {
            self.shop.lists[s].sel += 1;
        }
        if input::act_pressed(Act::Up) {
            self.shop.lists[s].sel = self.shop.lists[s].sel.saturating_sub(1);
        }
        self.clamp_selection();
        if input::act_pressed(Act::Confirm) && !self.shop_rows(side).is_empty() {
            self.trade(side, self.shop.lists[s].sel);
        }

        // ---- mouse
        // The wheel moves the selection (up / down) of the list under the pointer, else of the
        // active side; the list scrolls along to keep it in view.
        // (Over the details' description when it scrolls, the wheel scrolls that.)
        let wheel = input::wheel();
        if wheel != 0.0 && !self.scrolls.over(m) {
            let side = [ShopSide::Merchant, ShopSide::Player].into_iter().find(|sd| l.lists[sd.idx()].contains(m)).unwrap_or(side);
            self.shop.side = Some(side);
            let sel = &mut self.shop.lists[side.idx()].sel;
            *sel = if wheel > 0.0 { sel.saturating_sub(1) } else { *sel + 1 };
            self.clamp_selection();
        }
        if input::mouse_pressed(MouseButton::Left) && self.trader_title_rect(&l).contains(m) {
            self.next_trader();
            return (true, true);
        }
        if input::mouse_pressed(MouseButton::Left) {
            for side in [ShopSide::Merchant, ShopSide::Player] {
                if let Some((t, _)) = self.shop_tab_rects(side, &l).into_iter().find(|(_, r)| r.contains(m)) {
                    self.shop.side = Some(side);
                    self.set_shop_tab(side, t);
                }
                let list = l.lists[side.idx()];
                let n = self.shop_rows(side).len();
                let w = self.shop_buttons(side).w;
                match self.shop.lists[side.idx()].click(m, n, ROWS, |vis| row_rect(list, vis), |r| button_rect(r, w)) {
                    ListClick::None => {}
                    ListClick::Select => self.shop.side = Some(side),
                    ListClick::Activate(k) => {
                        self.shop.side = Some(side);
                        self.trade(side, k);
                    }
                }
            }
        }
        (true, l.panel.contains(m) || input::mouse_pressed(MouseButton::Left))
    }

    pub(super) fn draw_shop_ui(&self) {
        let Some(uid) = self.shop.open else { return };
        let l = layout();
        let m = input::mouse_pos();
        let p = l.panel;
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.35));
        panel(p.x, p.y, p.w, p.h);
        let titles = [self.shop_title(uid), self.trader_title()];
        let (cur, money) = self.money();
        let side = self.shop.side.unwrap_or(ShopSide::Merchant);
        for (s, list) in l.lists.iter().enumerate() {
            let this = if s == 0 { ShopSide::Merchant } else { ShopSide::Player };
            let title_col = if this == side { skin::highlight() } else { skin::text(skin::Text::Dim, Color::new(0.85, 0.8, 0.6, 1.0)) };
            draw_text(&titles[s], list.x, p.y + 32.0, 28.0, title_col);
            // (Another of the party near: the title passes the trading on, underlined under the pointer.)
            if this == ShopSide::Player && self.trader_title_rect(&l).contains(m) && self.shop_traders().len() > 1 {
                let r = self.trader_title_rect(&l);
                draw_line(r.x, p.y + 36.0, r.x + r.w, p.y + 36.0, 2.0, title_col);
            }
            draw_rectangle(list.x, list.y, list.w, list.h, Color::new(0.0, 0.0, 0.0, 0.25));
            draw_tabs(&self.shop_tab_rects(this, &l), self.shop.tabs[s], m);
            let rows = self.shop_rows(this);
            if rows.is_empty() && self.shop.tabs[s] != StoreTab::All {
                draw_text("Nothing here.", list.x + 12.0, list.y + 28.0, 22.0, skin::disabled());
            } else if rows.is_empty() {
                let msg = if this == ShopSide::Merchant { "Sold out." } else { "Nothing to sell." };
                draw_text(msg, list.x + 12.0, list.y + 28.0, 22.0, skin::disabled());
            }
            let scroll = self.shop.lists[s].scroll;
            let buttons = self.shop_buttons(this);
            for (vis, row) in rows.iter().skip(scroll).take(ROWS).enumerate() {
                let k = scroll + vis;
                let r = row_rect(*list, vis);
                let selected = this == side && self.shop.lists[s].sel == k;
                let hover = r.contains(m);
                if selected {
                    if !skin::cursor(r, Color::new(0.85, 0.7, 0.3, 0.22)) {
                        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, skin::highlight());
                    }
                } else {
                    draw_rectangle(r.x, r.y, r.w, r.h, if hover { Color::new(1.0, 1.0, 1.0, 0.1) } else { Color::new(0.0, 0.0, 0.0, 0.25) });
                }
                if let Some(d) = self.project.db.item(&row.item) {
                    self.assets.draw_icon_in(&d.icon, Rect::new(r.x + 4.0, r.y + 4.0, 32.0, 32.0), WHITE);
                } else if let Some(v) = self.project.db.vehicle(&row.vehicle) {
                    // (On a disc of the world map's parchment, as the travel screen shows it: its
                    // picture is drawn for that.)
                    let paper = super::parchment::inks(&super::parchment::look()).paper;
                    draw_circle(r.x + 20.0, r.y + 20.0, 17.0, paper);
                    self.assets.draw_picture_fit(&v.picture, Rect::new(r.x + 4.0, r.y + 4.0, 32.0, 32.0));
                }
                let count = match row.count {
                    None => "in stock".to_string(),
                    Some(c) => format!("x{c}"),
                };
                // Price button; the name (content) cut short before it.
                let b = button_rect(r, buttons.w);
                // (Smaller first, so two long names stay apart: "Schriftrolle des Schlafs".)
                let (name, room) = (self.row_name(row), b.x - r.x - 50.0);
                let size = super::text::fit_size(&name, 21.0, room, 12.0);
                super::text::draw_plain(&super::text::fit_plain(&name, size, room), r.x + 44.0, r.y + 18.0, size, skin::normal());
                draw_text(&count, r.x + 44.0, r.y + 36.0, 17.0, skin::dim());
                let ok = match (this, row.price) {
                    (ShopSide::Merchant, Some(pr)) => money >= pr,
                    (ShopSide::Player, Some(_)) => true,
                    (_, None) => false,
                };
                // (The list's size and word for all its buttons; a price wider than even the
                // widest button, smaller still and cut.)
                let (with_word, price) = self.trade_label(this, &cur, row.price);
                let label = if buttons.word { with_word } else { price };
                let room = b.w - 8.0;
                let size = super::text::fit_size(&label, buttons.size, room, 11.0);
                let label = super::text::fit_plain(&label, size, room);
                let hot = ok && b.contains(m);
                if !skin::button_picture(b, hot) {
                    let fill = if !ok {
                        Color::new(0.25, 0.1, 0.1, 0.8)
                    } else if hot {
                        skin::button_fill(true, Color::new(0.45, 0.35, 0.12, 1.0))
                    } else {
                        skin::button_fill(false, Color::new(0.3, 0.24, 0.1, 0.9))
                    };
                    draw_rectangle(b.x, b.y, b.w, b.h, fill);
                    draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, skin::line(0.8));
                }
                let tw = super::text::measure_plain(&label, size).width;
                super::text::draw_plain(&label, b.x + (b.w - tw) / 2.0, b.y + b.h / 2.0 + size / 3.0, size, if ok { skin::normal() } else { skin::text(skin::Text::Negative, Color::new(0.9, 0.5, 0.5, 1.0)) });
            }
            // Scroll hints, ending at the list's right edge ("下にもっとある" is wider than "more below").
            if scroll > 0 {
                draw_text("more above", list.right() - measure_text("more above", None, 14, 1.0).width, list.y - 2.0, 14.0, skin::dim());
            }
            if rows.len() > scroll + ROWS {
                draw_text("more below", list.right() - measure_text("more below", None, 14, 1.0).width, list.y + list.h + 12.0, 14.0, skin::dim());
            }
        }
        // Close button.
        let c = l.close;
        if !skin::button_picture(c, c.contains(input::mouse_pos())) {
            draw_rectangle_lines(c.x, c.y, c.w, c.h, 1.5, skin::line(1.0));
        }
        draw_line(c.x + 6.0, c.y + 6.0, c.x + c.w - 6.0, c.y + c.h - 6.0, 2.0, skin::normal());
        draw_line(c.x + c.w - 6.0, c.y + 6.0, c.x + 6.0, c.y + c.h - 6.0, 2.0, skin::normal());

        // Footer: money, details of the selected item, help.
        let f = l.foot;
        draw_rectangle(f.x, f.y, f.w, f.h, Color::new(0.0, 0.0, 0.0, 0.25));
        if let Some(d) = self.project.db.item(&cur) {
            self.assets.draw_icon_in(&d.icon, Rect::new(f.x + f.w - 150.0, f.y + 8.0, 28.0, 28.0), WHITE);
        }
        let mt = self.price_text(&cur, money);
        let size = if mt.len() > 8 { 18.0 } else { 26.0 };
        draw_text(&mt, f.x + f.w - 116.0, f.y + 30.0, size, skin::highlight());
        let sel = self.shop_rows(side).into_iter().nth(self.shop.lists[side.idx()].sel);
        // (An item's, or a vehicle's name and description.)
        let about = sel.as_ref().and_then(|r| self.project.db.item(&r.item).map(|d| (d.name.clone(), d.description.clone(), d.id.clone())).or_else(|| self.project.db.vehicle(&r.vehicle).map(|v| (v.name.clone(), v.description.clone(), format!("vehicle:{}", v.id)))));
        if let Some((name, description, key)) = about {
            // (Content: translated already.)
            super::text::draw_plain(&name, f.x + 10.0, f.y + 24.0, 22.0, skin::highlight());
            // As many lines as fit above the help line (its top line's letters reach about 16 px
            // above its baseline, these 5 px below theirs), two at most; a longer one scrolls.
            let hint_lines = super::hints::hint_lines_in(HINT, 16.0, f.w - 20.0) as f32;
            let hint_top = skin::hint_baseline(f.y + f.h) - (hint_lines - 1.0) * 18.0 - 16.0;
            let (size, first, width) = (18.0, f.y + 46.0, f.w - 190.0);
            let fit = (((hint_top - 5.0 - first) / size).floor().max(0.0) as usize + 1).min(2);
            let panel = Rect::new(f.x, f.y, width + 10.0, hint_top - 4.0 - f.y);
            self.scrolls.text("shop", &key, panel, f.x + 10.0, first, first + (fit - 1) as f32 * size, width, &super::hints::expand_keys(&description), size, size, skin::dim());
        }
        if let Some((text, ok, t)) = &self.shop.msg {
            let age = (get_time() - t) as f32;
            if age < 4.0 {
                let a = (4.0 - age).min(1.0);
                let c = if *ok { skin::text(skin::Text::Positive, Color::new(0.6, 0.95, 0.6, a)) } else { skin::text(skin::Text::Negative, Color::new(1.0, 0.55, 0.5, a)) };
                let tw = measure_text(text, None, 20, 1.0).width;
                draw_text(text, f.x + f.w - tw - 10.0, f.y + 54.0, 20.0, c);
            }
        }
        super::hints::draw_hint_in(HINT, f.x + 10.0, skin::hint_baseline(f.y + f.h), 16.0, f.w - 20.0, skin::disabled());
    }
}

/// Adds `count` of `item` to a stock (a new line at `price`) or sets it (0 removes the line);
/// unlimited lines stay unlimited.
fn apply_stock(stock: &mut Vec<ShopEntry>, item: &str, op: crate::events::VarOp, count: u32, price: u32) {
    use crate::events::VarOp;
    match (stock.iter().position(|e| e.item == item), op) {
        (Some(k), _) if stock[k].unlimited => {}
        (Some(k), VarOp::Set) if count == 0 => {
            stock.remove(k);
        }
        (Some(k), VarOp::Set) => stock[k].count = count,
        (Some(k), VarOp::Add) => stock[k].count = stock[k].count.saturating_add(count),
        (None, _) if count > 0 => stock.push(ShopEntry::new(item, count, price)),
        (None, _) => {}
    }
}

/// Filter tab buttons across `row`, as wide as their names (the names cut when they don't fit).
pub(super) fn tab_rects(tabs: &[StoreTab], row: Rect) -> Vec<(StoreTab, Rect)> {
    if tabs.is_empty() {
        return Vec::new();
    }
    let _font = super::text::role(super::text::Role::Ui);
    let gap = 4.0;
    let widths: Vec<f32> = tabs.iter().map(|t| super::text::measure_plain(&crate::lang::tr_ui(t.label()), TAB_FONT).width + 16.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * (tabs.len() - 1) as f32;
    // (Too wide: each narrower by the same part, its label smaller to fit: `draw_tabs`.)
    let k = if total > row.w { (row.w - gap * (tabs.len() - 1) as f32) / (total - gap * (tabs.len() - 1) as f32) } else { 1.0 };
    let mut x = row.x;
    tabs.iter()
        .zip(widths)
        .map(|(t, w)| {
            let w = (w * k).floor();
            let r = Rect::new(x, row.y, w, row.h);
            x += w + gap;
            (*t, r)
        })
        .collect()
}

/// The filter tabs' text size.
const TAB_FONT: f32 = 16.0;

/// Draws filter tabs (`on` lit).
pub(super) fn draw_tabs(tabs: &[(StoreTab, Rect)], on: StoreTab, m: Vec2) {
    let _font = super::text::role(super::text::Role::Ui);
    for (t, r) in tabs {
        let lit = *t == on;
        let hot = lit || r.contains(m);
        if !skin::button_picture(*r, hot) {
            draw_rectangle(r.x, r.y, r.w, r.h, skin::button_fill(hot, if lit { Color::new(0.45, 0.35, 0.12, 1.0) } else { Color::new(0.12, 0.12, 0.2, 0.9) }));
            draw_rectangle_lines(r.x, r.y, r.w, r.h, if lit { 2.0 } else { 1.0 }, if lit { skin::highlight() } else { skin::line(0.6) });
        }
        let label = crate::lang::tr_ui(t.label());
        let size = super::text::fit_size(&label, TAB_FONT, r.w - 6.0, 11.0);
        let label = super::text::fit_plain(&label, size, r.w - 6.0);
        let tw = super::text::measure_plain(&label, size).width;
        super::text::draw_plain(&label, r.x + (r.w - tw) / 2.0, r.y + r.h / 2.0 + size / 3.0, size, if lit { skin::highlight() } else { skin::normal() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_changes() {
        use crate::events::VarOp;
        let mut stock = vec![ShopEntry { item: "apple".into(), vehicle: String::new(), count: 0, unlimited: true, price: 0 }];
        apply_stock(&mut stock, "trout", VarOp::Add, 3, 0);
        apply_stock(&mut stock, "trout", VarOp::Add, 2, 9);
        assert_eq!((stock[1].item.as_str(), stock[1].count, stock[1].price), ("trout", 5, 0), "added up, first price kept");
        apply_stock(&mut stock, "trout", VarOp::Set, 4, 0);
        assert_eq!(stock[1].count, 4);
        apply_stock(&mut stock, "apple", VarOp::Set, 1, 0);
        assert!(stock[0].unlimited, "unlimited lines stay");
        apply_stock(&mut stock, "trout", VarOp::Set, 0, 0);
        assert_eq!(stock.len(), 1, "set to 0 removes the line");
        apply_stock(&mut stock, "bread", VarOp::Set, 0, 0);
        assert_eq!(stock.len(), 1, "nothing to remove, nothing added");
    }
}
