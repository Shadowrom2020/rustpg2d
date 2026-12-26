//! The creator's layout and look: where each row lies, and every page drawn.

use super::*;

pub(super) struct Layout {
    panel: Rect,
    /// Control area of each choice row (rows before Start / Back), in row order; a list row
    /// scrolled out of view has an empty rect.
    pub(super) rows: Vec<Rect>,
    preview: Rect,
    pub(super) start: Rect,
    pub(super) back: Rect,
}

/// The "<" and ">" buttons of a choice row.
pub(super) fn arrows(r: Rect) -> (Rect, Rect) {
    (Rect::new(r.x, r.y, 34.0, r.h), Rect::new(r.x + r.w - 34.0, r.y, 34.0, r.h))
}

/// A button with a runtime text (translated; a smaller font when it is wider than the button).
fn button(r: Rect, label: &str, selected: bool, active: bool, hover: bool) {
    button_plain(r, &crate::lang::tr_ui(label), selected, active, hover);
}

/// A button with a text as it is shown ("+2").
fn button_plain(r: Rect, t: &str, selected: bool, active: bool, hover: bool) {
    if !skin::button_picture(r, active || hover || selected) {
        let fill = if active {
            skin::button_fill(true, Color::new(0.45, 0.35, 0.12, 1.0))
        } else if hover {
            skin::button_fill(true, Color::new(0.3, 0.26, 0.14, 1.0))
        } else {
            skin::button_fill(false, Color::new(0.12, 0.12, 0.2, 0.9))
        };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if selected { 3.0 } else { 1.5 }, if selected { skin::highlight() } else { skin::line(0.8) });
    } else if selected {
        skin::cursor_picture(r);
    }
    let size = fit_size(t, 24.0, r.w - 12.0, 12.0);
    let t = fit_plain(t, size, r.w - 8.0);
    let tw = measure_plain(&t, size).width;
    draw_plain(&t, r.x + (r.w - tw) / 2.0, r.y + r.h / 2.0 + size / 3.0, size, skin::normal());
}

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba(c[0], c[1], c[2], 255)
}

/// Draws `text` (in the player's language) wrapped into `w` from `y` on (at most `max_lines`,
/// 0 = nothing; the last line cut with "..." when there is more); returns the y below it.
fn wrapped(text: &str, x: f32, mut y: f32, w: f32, size: f32, color: Color, max_lines: usize) -> f32 {
    if max_lines == 0 {
        return y;
    }
    let lines = super::text::wrap(text, size, w);
    for (k, line) in lines.iter().take(max_lines).enumerate() {
        let line = if k + 1 == max_lines && lines.len() > max_lines { fit_plain(&format!("{line} ..."), size, w) } else { line.clone() };
        draw_plain(&line, x, y, size, color);
        y += size + 2.0;
    }
    y
}

/// [`wrapped`] for a description: in up to `max_lines` lines, a longer text scrolling in them
/// (`ui::Scrolls`, box `name`) instead of being cut.
#[allow(clippy::too_many_arguments)]
fn scrolled(scrolls: &super::ui::Scrolls, name: &'static str, text: &str, x: f32, y: f32, w: f32, size: f32, color: Color, max_lines: usize) -> f32 {
    if max_lines == 0 {
        return y;
    }
    let step = size + 2.0;
    let panel = Rect::new(x, y - size, w, max_lines as f32 * step);
    scrolls.text(name, text, panel, x, y, y + (max_lines - 1) as f32 * step, w, text, size, step, color).0
}

/// The boxes of the class page's level 1 features (one each, in order).
const CLASS_FEATURE_BOXES: [&str; 8] = ["class-feature-1", "class-feature-2", "class-feature-3", "class-feature-4", "class-feature-5", "class-feature-6", "class-feature-7", "class-feature-8"];

impl Game {
    /// The panel.
    pub(super) fn creator_panel() -> Rect {
        let (sw, sh) = (screen_width(), screen_height());
        Rect::new(((sw - W) / 2.0).round().max(0.0), ((sh - H) / 2.0).round().max(0.0), W, H)
    }

    /// How many list rows (spells, the store) show at once.
    pub(super) fn creator_list_shown(page: Page) -> usize {
        let n = ((H - 110.0 - 100.0) / LIST_H).floor() as usize;
        // (The store's filter tabs take a row.)
        if page == Page::Store { n - 1 } else { n }
    }

    /// The control rectangles of the current page's choice rows (rows before Start / Back).
    pub(super) fn creator_layout(&self, c: &Creator, rows: &[Row]) -> Layout {
        let p = Self::creator_panel();
        let choice_rows: Vec<Row> = rows.iter().copied().filter(|r| !matches!(r, Row::Start | Row::Back)).collect();
        let n = choice_rows.len();
        let top = p.y + 80.0;
        let rects = match c.page {
            Page::Who => {
                // Rows close up a little when there are many (a race row on top of all the looks).
                let row_h = ROW_H.min((H - 80.0 - 90.0) / n.max(1) as f32).floor();
                (0..n).map(|k| Rect::new(p.x + 170.0, top + k as f32 * row_h, 300.0, 38.0)).collect()
            }
            // The background, the scores and the increase in the left column; the rest on the
            // right (closer together when there are many, room for what they give under them).
            Page::Background => {
                let left = self.origin_left(c);
                let right = n.saturating_sub(left.len());
                let row_h = ROW2_H.min(300.0 / right.max(1) as f32).floor();
                let mut k = 0.0;
                choice_rows
                    .iter()
                    .map(|r| match left.iter().find(|(x, _)| x == r) {
                        Some((_, rect)) => *rect,
                        None => {
                            let y = top + k * row_h;
                            k += 1.0;
                            Rect::new(p.x + 430.0, y, 400.0, (row_h - 6.0).min(36.0))
                        }
                    })
                    .collect()
            }
            // The rows on the right, what they are on the left.
            Page::Class | Page::Feats | Page::Beliefs => {
                let row_h = ROW2_H.min((H - 80.0 - 200.0) / n.max(1) as f32).floor();
                (0..n).map(|k| Rect::new(p.x + 430.0, top + k as f32 * row_h, 400.0, 36.0)).collect()
            }
            // A scrolling list on the left (under a line of counts).
            Page::Spells | Page::Store => {
                let shown = Self::creator_list_shown(c.page);
                let (w, first) = if c.page == Page::Spells { (400.0, top + 30.0) } else { (470.0, top + 30.0 + LIST_H) };
                (0..n)
                    .map(|k| match k.checked_sub(c.scroll).filter(|v| *v < shown) {
                        Some(v) => Rect::new(p.x + 30.0, first + v as f32 * LIST_H, w, LIST_H - 2.0),
                        None => Rect::default(),
                    })
                    .collect()
            }
        };
        Layout {
            panel: p,
            rows: rects,
            preview: Rect::new(p.x + p.w - 300.0, top, 260.0, 300.0),
            // (Above the hint line, clear of the frame.)
            start: Rect::new(p.x + 30.0, skin::hint_baseline(p.bottom()) - 16.0 - 8.0 - 42.0, 260.0, 42.0),
            back: Rect::new(p.x + 302.0, skin::hint_baseline(p.bottom()) - 16.0 - 8.0 - 42.0, 140.0, 42.0),
        }
    }

    /// The left column of the background page, top to bottom: the background, the method, the
    /// six abilities, *Roll again* and the background's increase (those the project has), each
    /// with its place.
    pub(super) fn origin_left(&self, c: &Creator) -> Vec<(Row, Rect)> {
        let p = Self::creator_panel();
        let mut v = Vec::new();
        let top = p.y + 80.0;
        if !self.project.db.backgrounds.is_empty() {
            v.push((Row::Background, Rect::new(p.x + 30.0, top, 380.0, 34.0)));
        }
        let method = self.creator_method(c);
        let first = self.origin_scores_top(c);
        if method.is_some() {
            v.push((Row::Method, Rect::new(p.x + 30.0, first - 42.0, 380.0, 34.0)));
        }
        let scores = Self::origin_scores(first);
        if method.is_some() {
            v.extend(scores.iter().enumerate().map(|(i, r)| (Row::Ability(i), *r)));
        }
        let mut y = scores[5].bottom() + 8.0;
        if method == Some(AbilityMethod::Roll) {
            v.push((Row::Reroll, Rect::new(p.x + 84.0, y, 326.0, 32.0)));
            y += 40.0;
        }
        if !self.creator_increases(c).is_empty() {
            v.push((Row::BgIncrease, Rect::new(p.x + 30.0, y + 2.0, 380.0, 34.0)));
        }
        v
    }

    /// Where the six abilities' lines are (rows with a method, else shown only), from `y` down:
    /// the base score's control, the background's increase, the total and the modifier.
    pub(super) fn origin_scores(y: f32) -> [Rect; 6] {
        let p = Self::creator_panel();
        std::array::from_fn(|i| Rect::new(p.x + 84.0, y + i as f32 * 37.0, 326.0, 32.0))
    }

    /// The y the six abilities' lines start at.
    pub(super) fn origin_scores_top(&self, c: &Creator) -> f32 {
        let p = Self::creator_panel();
        let mut y = p.y + 80.0;
        if !self.project.db.backgrounds.is_empty() {
            y += 42.0;
        }
        if self.creator_method(c).is_some() {
            y += 42.0;
        }
        y
    }

    /// Whether the race changes scores (its own bonuses, a chosen +1): a column of its own then.
    pub(super) fn origin_species_column(&self, c: &Creator) -> bool {
        self.creator_race(c).is_some_and(|r| !r.ability_bonuses.is_empty() || r.choices.iter().any(|ch| ch.kind == ChoiceKind::Ability))
    }

    /// The background's increase of an ability line `r`: a button (one of its three abilities).
    pub(super) fn origin_chip(r: Rect, species: bool) -> Rect {
        Rect::new(r.x + 126.0 + if species { 44.0 } else { 0.0 }, r.y + 2.0, 48.0, r.h - 4.0)
    }

    /// Screen position of the background's increase of ability `id` (`str` …) on the creator's
    /// background page (for automated play-throughs): None when it can't take one.
    pub fn creator_increase_pos(&self, id: &str) -> Option<Vec2> {
        let _in = self.put_in_place();
        let c = self.creator.as_ref().filter(|c| c.page == Page::Background)?;
        let a = Ability::parse(id)?;
        self.creator_background(c).filter(|b| b.ability_scores.iter().take(3).any(|x| *x == a))?;
        let r = Self::origin_scores(self.origin_scores_top(c))[a as usize];
        Some(Self::origin_chip(r, self.origin_species_column(c)).center())
    }

    /// Keeps the selected list row in view.
    pub(super) fn creator_keep_in_view(&mut self, rows: &[Row]) {
        let Some(page) = self.creator.as_ref().map(|c| c.page) else { return };
        let shown = Self::creator_list_shown(page);
        let Some(c) = &mut self.creator else { return };
        let n = rows.iter().filter(|r| matches!(r, Row::Spell(_) | Row::Item(_))).count();
        if let Some(Row::Spell(k) | Row::Item(k)) = rows.get(c.row) {
            if *k < c.scroll {
                c.scroll = *k;
            } else if *k >= c.scroll + shown {
                c.scroll = k + 1 - shown;
            }
        }
        c.scroll = c.scroll.min(n.saturating_sub(shown));
    }

    /// The "-" and "+" buttons of a store row.
    pub(super) fn cart_buttons(r: Rect) -> (Rect, Rect) {
        (Rect::new(r.right() - 62.0, r.y + 2.0, 28.0, r.h - 4.0), Rect::new(r.right() - 30.0, r.y + 2.0, 28.0, r.h - 4.0))
    }

    /// The page's title: the background page says what the project has of it.
    fn creator_title(&self, c: &Creator) -> &'static str {
        match c.page {
            Page::Background if self.project.db.backgrounds.is_empty() => "Ability scores",
            Page::Background if self.creator_methods().is_empty() => "Background",
            Page::Beliefs if self.project.db.gods.is_empty() => "Alignment",
            Page::Beliefs if !self.project.config.creation.alignment => "God",
            Page::Who if c.for_member => "Create a party member",
            p => p.title(),
        }
    }

    pub(in crate::runtime) fn draw_creator(&self) {
        let Some(c) = &self.creator else { return };
        let rows = self.creator_rows(c);
        let choice_rows: Vec<Row> = rows.iter().copied().filter(|r| !matches!(r, Row::Start | Row::Back)).collect();
        let l = self.creator_layout(c, &rows);
        let m = input::mouse_pos();
        let p = l.panel;
        let sel = rows.get(c.row).copied();
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.6));
        panel(p.x, p.y, p.w, p.h);
        let title = crate::lang::tr_ui(self.creator_title(c));
        let size = fit_size(&title, 34.0, p.w - 260.0, 16.0);
        let tw = measure_plain(&title, size).width;
        draw_plain(&title, p.x + (p.w - tw) / 2.0, p.y + 50.0, size, skin::highlight());
        // Which step of how many.
        let pages = self.creator_pages(c);
        let at = pages.iter().position(|x| *x == c.page).unwrap_or(0);
        if pages.len() > 1 {
            let step = crate::lang::tr_ui("Step {} of {}").replacen("{}", &(at + 1).to_string(), 1).replacen("{}", &pages.len().to_string(), 1);
            let sw = measure_plain(&step, 16.0).width;
            draw_plain(&step, p.right() - skin::inset().max(20.0) - sw - 8.0, p.y + 46.0, 16.0, skin::dim());
        }
        match c.page {
            Page::Who => self.draw_creator_who(c, &choice_rows, &l, sel, m),
            Page::Class => self.draw_creator_class(c, &choice_rows, &l, sel, m),
            Page::Background => self.draw_creator_background(c, &choice_rows, &l, sel, m),
            Page::Feats => self.draw_creator_feats(c, &choice_rows, &l, sel, m),
            Page::Spells => self.draw_creator_spells(c, &choice_rows, &l, sel, m),
            Page::Beliefs => self.draw_creator_beliefs(c, &choice_rows, &l, sel, m),
            Page::Store => self.draw_creator_store(c, &choice_rows, &l, sel, m),
        }
        // (The hero's last page goes on to *Your party* when the game has it; a member's adds it to the party.)
        let last = at + 1 >= pages.len() && (c.for_member || !self.party_step());
        let go = if !last {
            "Next"
        } else if c.for_member {
            "Add to the party"
        } else {
            "Start adventure"
        };
        button(l.start, go, sel == Some(Row::Start), false, l.start.contains(m));
        button(l.back, "Back", sel == Some(Row::Back), false, l.back.contains(m));
        if let Some((msg, _)) = &c.message {
            // (Beside the buttons: in one line, a longer one in up to three.)
            let (x, w, color) = (l.back.right() + 20.0, p.right() - l.back.right() - 40.0, skin::text(skin::Text::Negative, Color::new(1.0, 0.5, 0.5, 1.0)));
            if measure_plain(msg, 18.0).width <= w {
                draw_plain(msg, x, l.back.y + 27.0, 18.0, color);
            } else {
                wrapped(msg, x, l.back.y + 9.0, w, 15.0, color, 3);
            }
        }
        let hint = match c.page {
            Page::Who => "Type a name  -  {key:up}/{key:down}: select  -  {key:left}/{key:right}: change  -  Enter: next  -  {key:cancel}: back",
            Page::Spells => "{key:up}/{key:down}: select  -  Enter / click: pick or drop  -  {key:cancel}: back",
            Page::Store => "{key:up}/{key:down}: select  -  {key:right} / Enter / +: buy one  -  {key:left} / -: put back  -  {key:next_tab} / 1-6: filter  -  {key:cancel}: back",
            _ if last => "{key:up}/{key:down}: select  -  {key:left}/{key:right}: change  -  Enter: start  -  {key:cancel}: back",
            _ => "{key:up}/{key:down}: select  -  {key:left}/{key:right}: change  -  Enter: next  -  {key:cancel}: back",
        };
        let x = p.x + skin::inset().max(20.0) + 10.0;
        super::hints::draw_hint_in(hint, x, skin::hint_baseline(p.bottom()), 16.0, p.right() - x - skin::inset().max(20.0), skin::disabled());
    }

    /// The alignment and the god: the rows on the right; on the left the god's holy symbol, name,
    /// title, alignment, domains and pantheon, and what the god is (or why the class needs one).
    fn draw_creator_beliefs(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let god = self.creator_god(c);
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let active = sel == Some(*row);
            match row {
                Row::Alignment => Self::draw_choice_control(r, active, m, &format!("{}: {}", crate::lang::tr_ui("Alignment"), self.creator_alignment(c).shown()), None),
                Row::God => {
                    let name = god.map_or_else(|| crate::lang::tr_ui_in("None (god)", "None"), |g| crate::lang::tr(&g.name));
                    Self::draw_choice_control(r, active, m, &format!("{}: {name}", crate::lang::tr_ui("God")), None);
                }
                _ => {}
            }
        }
        let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
        let (x, w) = (p.x + 30.0, 380.0);
        let mut y = p.y + 100.0;
        // (Under the rows on the right: the alignment's two axes in words.)
        if self.project.config.creation.alignment {
            let below = l.rows.iter().map(|r| r.bottom()).fold(p.y + 80.0, f32::max) + 28.0;
            let line = crate::lang::tr_ui("An alignment is a stance on two axes: law or chaos, and good or evil. No class or god asks for one.");
            wrapped(&line, p.x + 430.0, below, 400.0, 16.0, skin::dim(), room(below, 16.0).min(4));
        }
        let Some(g) = god else {
            if !self.project.db.gods.is_empty() {
                let must = self.creator_class(c).is_some_and(|cl| self.must_have_god(&cl.id));
                let text = crate::lang::tr_ui(if must { "Your class needs a god: choose one." } else { "You may choose a god to worship, or none." });
                wrapped(&text, x, y, w, 18.0, if must { skin::highlight() } else { skin::dim() }, 3);
            }
            return;
        };
        // The holy symbol, the name and the title beside it.
        let icon = Rect::new(x, y - 18.0, 64.0, 64.0);
        draw_rectangle(icon.x, icon.y, icon.w, icon.h, Color::new(0.0, 0.0, 0.0, 0.35));
        if !g.icon.is_empty() {
            self.assets.draw_icon_in(&g.icon, icon, WHITE);
        }
        draw_rectangle_lines(icon.x, icon.y, icon.w, icon.h, 1.5, skin::line(0.8));
        let tx = x + 78.0;
        wrapped(&crate::lang::tr(&g.name), tx, y + 4.0, w - 78.0, 24.0, skin::highlight(), 1);
        if !g.title.is_empty() {
            wrapped(&crate::lang::tr(&g.title), tx, y + 30.0, w - 78.0, 17.0, skin::normal(), 1);
        }
        y = icon.bottom() + 26.0;
        let mut facts = vec![format!("{}: {}", crate::lang::tr_ui("Alignment"), g.alignment.shown())];
        if !g.domains.is_empty() {
            facts.push(format!("{}: {}", crate::lang::tr_ui("Domains"), crate::lang::tr(&g.domains)));
        }
        if !g.pantheon.is_empty() {
            facts.push(format!("{}: {}", crate::lang::tr_ui("Pantheon"), crate::lang::tr(&g.pantheon)));
        }
        for f in facts {
            y = wrapped(&f, x, y, w, 17.0, skin::dim(), room(y, 17.0).min(2)) + 2.0;
        }
        if !g.description.is_empty() {
            scrolled(&self.windows.scrolls, "god", &crate::lang::tr(&g.description), x, y + 8.0, w, 16.0, skin::normal(), room(y + 8.0, 16.0).min(9));
        }
    }

    /// A row's "<" value ">" control (the value in the player's language).
    fn draw_choice_control(r: Rect, active: bool, m: Vec2, text: &str, swatch: Option<[u8; 3]>) {
        let (prev, next) = arrows(r);
        for (b, t) in [(prev, "<"), (next, ">")] {
            button(b, t, false, false, b.contains(m));
        }
        let mid = Rect::new(prev.right() + 6.0, r.y, next.x - prev.right() - 12.0, r.h);
        if active {
            draw_rectangle_lines(mid.x, mid.y, mid.w, mid.h, 2.0, skin::highlight());
        }
        let mut x = mid.x + 10.0;
        if let Some(col) = swatch {
            draw_rectangle(x, mid.y + 7.0, 40.0, mid.h - 14.0, rgb(col));
            draw_rectangle_lines(x, mid.y + 7.0, 40.0, mid.h - 14.0, 1.5, skin::line(0.8));
            x += 52.0;
        }
        // A smaller size before anything is cut off.
        let avail = mid.x + mid.w - x - 6.0;
        let size = fit_size(text, 22.0, avail, 14.0);
        let t = fit_plain(text, size, avail);
        draw_plain(&t, x, mid.y + mid.h / 2.0 + size / 3.0, size, skin::normal());
    }

    /// A row's label left of its control (in the player's language).
    fn draw_row_label(label: &str, x: f32, r: Rect, active: bool) {
        if label.is_empty() {
            return;
        }
        let room = r.x - x - 10.0;
        let size = fit_size(label, 22.0, room, 14.0);
        draw_plain(&fit_plain(label, size, room), x, r.y + 26.0, size, if active { skin::highlight() } else { skin::dim() });
    }

    fn draw_creator_who(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let cc = &self.project.config.creation;
        let race = self.creator_race(c);
        let features = self.creator_features(c);
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let active = sel == Some(*row);
            Self::draw_row_label(&self.creator_label(c, *row), p.x + 30.0, r, active);
            match row {
                Row::Name => {
                    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.5));
                    draw_rectangle_lines(r.x, r.y, r.w, r.h, if active { 2.5 } else { 1.5 }, if active { skin::highlight() } else { skin::line(0.8) });
                    let caret = if active && (get_time() * 2.0) as i64 % 2 == 0 { "_" } else { "" };
                    draw_plain(&format!("{}{caret}", c.name), r.x + 10.0, r.y + 27.0, 26.0, skin::normal());
                }
                Row::Sex if cc.sex.fixed().is_some() => {
                    draw_text(c.sex.label(), r.x + 6.0, r.y + 26.0, 24.0, skin::normal());
                }
                Row::Sex => {
                    for (k, s) in Sex::ALL.iter().enumerate() {
                        let b = Rect::new(r.x + k as f32 * (r.w / 2.0 + 4.0), r.y, r.w / 2.0 - 4.0, r.h);
                        button(b, s.label(), active && c.sex == *s, c.sex == *s, b.contains(m));
                    }
                }
                _ => {
                    let (text, swatch) = match row {
                        Row::Race => (race.as_ref().map_or(String::new(), |r| r.name.clone()), None),
                        Row::Body => {
                            let b = self.creator_body(c);
                            let label = self.project.db.model(&b).map_or_else(|| b.clone(), |m| crate::lang::tr(m.label()));
                            (label, None)
                        }
                        Row::Feature(f) => {
                            let (name, colors) = features.iter().find(|x| x.0 == *f).map(|x| (x.1.clone(), x.2.clone())).unwrap_or_default();
                            match c.colors.get(&name).copied().unwrap_or(0) {
                                0 => match race.as_ref().and_then(|r| r.colors.get(&name)) {
                                    Some(col) => (crate::lang::tr_ui("The race's").into_owned(), Some(*col)),
                                    None => (crate::lang::tr_ui("As drawn").into_owned(), self.creator_all_features(c).get(*f).and_then(|x| x.default)),
                                },
                                n => (format!("{}/{}", (n - 1) % colors.len().max(1) + 1, colors.len()), colors.get((n - 1) % colors.len().max(1)).copied()),
                            }
                        }
                        Row::Part(k) => {
                            let slot = crate::defs::CHOSEN_SLOTS[*k];
                            let (ids, own) = self.creator_part_options(&self.creator_body(c), slot);
                            (self.creator_part_label(&ids[c.parts.get(slot).copied().unwrap_or(own) % ids.len()]), None)
                        }
                        // A choice that colours the model: the pick's name ("Red") and its first colour.
                        Row::Choice(ci, _) => match race.as_ref().and_then(|r| r.choices.get(*ci)) {
                            Some(ch) => {
                                let pick = Self::picked(c, *ci, 1, ch.options.len()).first().copied().unwrap_or(0);
                                let id = ch.options.get(pick).cloned().unwrap_or_default();
                                let n = ch.option_name(&id);
                                let short = match (n.find('('), n.rfind(')')) {
                                    (Some(a), Some(b)) if b > a => n[a + 1..b].to_string(),
                                    _ => n,
                                };
                                let colors = Self::choice_colors(c, *ci, ch);
                                let swatch = colors.get("skin").or_else(|| colors.values().next()).copied();
                                (crate::lang::tr_ui(&short).into_owned(), swatch)
                            }
                            None => (String::new(), None),
                        },
                        _ => (String::new(), None),
                    };
                    Self::draw_choice_control(r, active, m, &text, swatch);
                }
            }
        }

        // Preview: walks in place, turning every 1.5 s; the four directions below.
        let pr = l.preview;
        draw_rectangle(pr.x, pr.y, pr.w, pr.h, Color::new(0.0, 0.0, 0.0, 0.35));
        let a = self.chosen_appearance(c);
        {
            let order = [crate::entity::Facing::Down, crate::entity::Facing::Left, crate::entity::Facing::Up, crate::entity::Facing::Right];
            let facing = order[(c.time / 1.5) as usize % 4];
            let (fw, fh) = self.character_frame_size(&a);
            let big = (190.0 / fh).floor().max(1.0);
            let dest = Rect::new(pr.x + (pr.w - fw * big) / 2.0, pr.y + 6.0, fw * big, fh * big);
            // The model walks with its clip; standing in the four directions below (a close view:
            // its textures at full detail, `render::detail`).
            self.assets.models.set_close(true);
            let gear = super::paperdoll::Gear::default();
            if let Some(cell) = self.model_cell(&a, &gear, (facing, super::paperdoll::Anim::Walking((c.time * 100.0) as u32))) {
                self.assets.models.draw_in(&cell, dest, WHITE);
            }
            for (k, f) in order.iter().enumerate() {
                let r = Rect::new(pr.x + 8.0 + k as f32 * 62.0, pr.y + pr.h - 88.0, fw * 1.6, fh * 1.6);
                if let Some(cell) = self.model_cell(&a, &gear, (*f, super::paperdoll::Anim::Idle(0))) {
                    self.assets.models.draw_in(&cell, r, WHITE);
                }
            }
            self.assets.models.set_close(false);
        }

        // The race under the preview: its increases (the SRD 5.2.1's species have none), speed,
        // size and senses, its traits.
        if let Some(r) = race.as_ref().filter(|_| self.creator_races().len() > 1) {
            let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
            let mut y = pr.y + pr.h + 22.0;
            let bonus = r.bonus_text();
            if !bonus.is_empty() {
                y = wrapped(&crate::lang::tr_ui(&bonus), pr.x, y, pr.w, 17.0, skin::highlight(), room(y, 17.0).min(2)) + 2.0;
            }
            // (A choice of sizes: "Medium or Small".)
            let sizes: Vec<String> = match r.choices.iter().find(|ch| ch.kind == ChoiceKind::Size) {
                Some(ch) => ch.options.iter().map(|o| crate::lang::tr_ui(o).into_owned()).collect(),
                None => vec![crate::lang::tr_ui(&r.size_of(&BTreeMap::new())).into_owned()],
            };
            let mut facts = format!("{} - {}", sizes.join(&format!(" {} ", crate::lang::tr_ui("or"))), crate::lang::feet(r.walk_feet() as f32));
            if r.darkvision_ft > 0 {
                facts += &format!(" - {}", crate::lang::tr_ui(&format!("darkvision {}", crate::lang::feet(r.darkvision_ft as f32))));
            }
            y = wrapped(&facts, pr.x, y, pr.w, 18.0, skin::dim(), room(y, 18.0).min(1));
            // (Its own traits: a lineage's show with the lineage, on the abilities page.)
            let traits: Vec<String> = r.traits.iter().filter(|t| !t.name.is_empty() && t.id != "darkvision" && t.choice.is_empty()).map(|t| crate::lang::tr(&t.name)).collect();
            let text = if traits.is_empty() { crate::lang::tr(&r.description) } else { traits.join(", ") };
            scrolled(&self.windows.scrolls, "species", &text, pr.x, y, pr.w, 17.0, skin::dim(), room(y, 17.0).min(4));
        }
    }

    /// The class page: the class, its skills and level 1's choices on the right; what the class
    /// is on the left (hit die, saving throws, proficiencies, starting gold, level 1's features).
    fn draw_creator_class(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let Some(cl) = self.creator_class(c) else { return };
        let picks = self.class_skills_picked(c);
        let level = self.creator_level_rows(c);
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let active = sel == Some(*row);
            match row {
                Row::Class => Self::draw_choice_control(r, active, m, &format!("{}: {}", crate::lang::tr_ui("Class"), crate::lang::tr(&cl.name)), None),
                Row::ClassSkill(slot) => {
                    let skill = picks.get(*slot).and_then(|k| cl.skill_options.get(*k)).map_or(String::new(), |id| crate::lang::tr_ui(&abilities::proficiency_name(&abilities::proficiency_id(id))).into_owned());
                    Self::draw_choice_control(r, active, m, &format!("{}: {skill}", crate::lang::tr_ui("Skill")), None);
                }
                Row::Level(k) => self.draw_level_row(c, &level, *k, r, active, m),
                _ => {}
            }
        }
        let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
        // Under the rows: the selected level choice's option and what it does, a skill's options.
        let below = l.rows.iter().map(|r| r.bottom()).fold(p.y + 80.0, f32::max) + 24.0;
        if let Some(Row::ClassSkill(_)) = sel {
            Self::draw_skill_options(&cl.skill_options, &picks, &self.held_for_class(c), p.x + 430.0, below, 400.0, l.start.y - 8.0);
        }
        if let Some(Row::Level(k)) = sel {
            self.draw_level_option(cl, &level, c, k, p.x + 430.0, below, 400.0, &room);
        }
        let (x, w) = (p.x + 30.0, 380.0);
        let mut y = p.y + 100.0;
        let saves: Vec<String> = cl.saves.iter().filter_map(|a| Ability::parse(a)).map(|a| a.shown()).collect();
        y = wrapped(&format!("{} {}   {} {}", crate::lang::tr_ui("Hit die"), crate::lang::dice(&format!("d{}", cl.hit_die)), crate::lang::tr_ui("Saves"), saves.join(", ")), x, y, w, 18.0, skin::highlight(), 1) + 4.0;
        let order: Vec<String> = ability_order(Some(cl)).iter().take(3).map(|a| a.shown()).collect();
        y = wrapped(&format!("{} {}", crate::lang::tr_ui("Best abilities:"), order.join(", ")), x, y, w, 16.0, skin::dim(), 1) + 2.0;
        if !self.creator_store_all(c).is_empty() {
            y = wrapped(&format!("{} {}", crate::lang::tr_ui("Starting gold:"), Self::format_cp(cl.starting_gold_cp())), x, y, w, 16.0, skin::dim(), 1) + 2.0;
        }
        let profs: Vec<String> = cl.proficiencies.iter().map(|id| crate::lang::tr_ui(&abilities::proficiency_name(id)).into_owned()).collect();
        if !profs.is_empty() {
            y = wrapped(&profs.join(", "), x, y + 2.0, w, 16.0, skin::dim(), room(y, 16.0).min(3)) + 8.0;
        }
        for (id, boxed) in cl.levels.first().map(|l| l.features.clone()).unwrap_or_default().into_iter().zip(CLASS_FEATURE_BOXES) {
            let Some(f) = cl.feature(&id) else { continue };
            if room(y, 17.0) < 2 {
                break;
            }
            y = wrapped(&crate::lang::tr(&f.name), x, y, w, 17.0, skin::normal(), 1);
            y = scrolled(&self.windows.scrolls, boxed, &super::levelup::told(f.text_only, crate::lang::tr(&f.text)), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(3)) + 6.0;
        }
    }

    /// The options of a skill's row in two columns down to `bottom`: the picked ones lit, those the hero has already greyed
    /// with where from.
    fn draw_skill_options(options: &[String], picks: &[usize], held: &[(String, String)], x: f32, y: f32, w: f32, bottom: f32) {
        const LINE: f32 = 20.0;
        let half = options.len().div_ceil(2).max(1);
        for (k, o) in options.iter().enumerate() {
            let id = abilities::proficiency_id(o);
            let (left, top) = (x + (k / half) as f32 * (w / 2.0), y + (k % half) as f32 * LINE);
            if top > bottom {
                continue;
            }
            let name = crate::lang::tr_ui(&abilities::proficiency_name(&id)).into_owned();
            let (text, color) = match held.iter().find(|(h, _)| *h == id).filter(|_| !picks.contains(&k)) {
                Some((_, whence)) => (format!("{name}: {}", crate::lang::tr_ui("already yours ({})").replacen("{}", whence, 1)), skin::disabled()),
                None => (name, if picks.contains(&k) { skin::highlight() } else { skin::normal() }),
            };
            let room = w / 2.0 - 8.0;
            let size = fit_size(&text, 15.0, room, 11.0);
            draw_plain(&fit_plain(&text, size, room), left, top, size, color);
        }
    }

    /// What a feat's row leaves out because the hero has it already (`Fire Bolt (Wizard)`), greyed, from `y` down: the next
    /// line's y.
    #[allow(clippy::too_many_arguments)]
    fn draw_held(&self, held: &[(String, String)], x: f32, y: f32, w: f32, lines: usize) -> f32 {
        if held.is_empty() || lines == 0 {
            return y;
        }
        let list: Vec<String> = held.iter().map(|(name, whence)| format!("{name} ({whence})")).collect();
        scrolled(&self.windows.scrolls, "held", &format!("{} {}", crate::lang::tr_ui("Already yours:"), list.join(", ")), x, y, w, 15.0, skin::disabled(), lines) + 6.0
    }

    /// A level choice row: "Label: Option".
    fn draw_level_row(&self, c: &Creator, level: &[ChoiceRow], k: usize, r: Rect, active: bool, m: Vec2) {
        let Some(row) = level.get(k) else { return };
        let pick = Self::level_pick(c, level, k);
        let label = super::levelup::tr_any(&row.label);
        let value = row.options.get(pick).map_or(String::new(), |o| super::levelup::tr_any(&o.1));
        // ("Fighting Style: Archery" under the label "Fighting Style": just "Archery".)
        let value = value.strip_prefix(&format!("{label}: ")).map_or(value.clone(), str::to_string);
        Self::draw_choice_control(r, active, m, &format!("{label}: {value}"), None);
    }

    /// The picked option of level row `k` and its text (a fighting style, a domain).
    #[allow(clippy::too_many_arguments)]
    fn draw_level_option(&self, cl: &ClassDef, level: &[ChoiceRow], c: &Creator, k: usize, x: f32, y: f32, w: f32, room: &dyn Fn(f32, f32) -> usize) {
        let Some(row) = level.get(k) else { return };
        let Some((id, name)) = row.options.get(Self::level_pick(c, level, k)) else { return };
        let text = cl.feature(id).map(|f| super::levelup::told(f.text_only, crate::lang::tr(&f.text))).or_else(|| cl.subclass(id).map(|s| crate::lang::tr(&s.description))).or_else(|| self.feat_text(id)).unwrap_or_default();
        let y = wrapped(&super::levelup::tr_any(name), x, y, w, 17.0, skin::highlight(), room(y, 17.0).min(1));
        if !text.is_empty() {
            scrolled(&self.windows.scrolls, "level-option", &text, x, y, w, 15.0, skin::dim(), room(y, 15.0).min(8));
        }
    }

    /// A racial choice's row: its label and the picked option's short name ("Elven Lineage:
    /// Drow"; the trait's name shows below while selected).
    fn choice_text(&self, ch: &crate::races::RaceChoice, picked: &str) -> String {
        let name = if ch.label.is_empty() { crate::lang::tr_ui(ch.kind.label()).into_owned() } else { crate::lang::tr(&ch.label) };
        let value = match ch.kind {
            ChoiceKind::Language => crate::backgrounds::language_label(picked),
            ChoiceKind::Skill | ChoiceKind::Tool | ChoiceKind::Ability | ChoiceKind::Spellcasting | ChoiceKind::Size => crate::lang::tr_ui(&ch.option_name(picked)).into_owned(),
            ChoiceKind::Feat => self.project.db.feat(picked).map_or(picked.to_string(), |f| crate::lang::tr(&f.name)),
            // "Draconic Ancestry (Red)" -> "Red".
            _ => {
                let n = crate::lang::tr(&ch.option_name(picked));
                match (n.find('('), n.rfind(')')) {
                    (Some(a), Some(b)) if b > a => n[a + 1..b].to_string(),
                    _ => n,
                }
            }
        };
        format!("{name}: {value}")
    }

    /// A background's increase as shown: "+2 STR, +1 DEX" (one ability a point).
    fn increase_text(points: &[Ability]) -> String {
        let mut seen: Vec<(Ability, usize)> = Vec::new();
        for a in points {
            match seen.iter_mut().find(|(x, _)| x == a) {
                Some(s) => s.1 += 1,
                None => seen.push((*a, 1)),
            }
        }
        seen.iter().map(|(a, n)| format!("+{n} {}", a.shown())).collect::<Vec<_>>().join(", ")
    }

    /// The background page. On the left the background, the method, a line an ability (its base,
    /// the race's bonus when it gives one, the background's increase, the total and its
    /// modifier), *Roll again* and the increase; on the right the background's gold, the
    /// languages, the race's choices and expertise, under them what the selected one gives (else
    /// what the background gives).
    fn draw_creator_background(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let race = self.creator_race(c);
        let hero = self.creator_hero(c);
        let bg = self.creator_background(c);
        let bg_opts = self.bg_language_options(c, race.as_ref());
        let level = self.creator_level_rows(c);
        let method = self.creator_method(c);
        let choices = self.creator_choices(c);
        let base = if method.is_some() { c.base } else { self.project.config.rules.abilities };
        let before = self.creator_before_increase(c);
        let points = Self::increase_of(&self.creator_points(c));
        let three: Vec<Ability> = bg.map(|b| b.ability_scores.iter().copied().take(3).collect()).unwrap_or_default();
        let species = self.origin_species_column(c);
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let active = sel == Some(*row);
            match row {
                Row::Background => {
                    let name = bg.map_or_else(|| crate::lang::tr_ui_in("None (background)", "None"), |b| crate::lang::tr(&b.name));
                    Self::draw_choice_control(r, active, m, &format!("{}: {name}", crate::lang::tr_ui("Background")), None);
                }
                Row::Method => {
                    let mut text = method.map_or(String::new(), |m| crate::lang::tr_ui(m.label()).into_owned());
                    if method == Some(AbilityMethod::PointBuy) {
                        let left = abilities::POINT_BUY_BUDGET - abilities::point_buy_spent(&c.base).unwrap_or(0);
                        text = format!("{text} ({left})");
                    }
                    Self::draw_choice_control(r, active, m, &format!("{}: {text}", crate::lang::tr_ui("Scores")), None);
                }
                Row::Reroll => button(r, "Roll again", active, false, r.contains(m)),
                Row::BgIncrease => {
                    let text = Self::increase_text(&self.creator_points(c));
                    Self::draw_choice_control(r, active, m, &format!("{}: {text}", crate::lang::tr_ui("Increase")), None);
                }
                Row::BgGold => {
                    let text = if c.bg_gold { Self::format_cp(bg.map_or(0, |b| b.gold) * 100) } else { crate::lang::tr_ui("Equipment").into_owned() };
                    Self::draw_choice_control(r, active, m, &format!("{}: {text}", crate::lang::tr_ui("Take")), None);
                }
                Row::BgLanguage(slot) => {
                    let picks = Self::bg_picked(c, self.language_count(c), bg_opts.len());
                    let lang = picks.get(*slot).and_then(|k| bg_opts.get(*k)).map_or(String::new(), |id| crate::backgrounds::language_label(id));
                    Self::draw_choice_control(r, active, m, &format!("{}: {lang}", crate::lang::tr_ui("Language")), None);
                }
                Row::Choice(ci, slot) => {
                    let Some(ch) = race.as_ref().and_then(|r| r.choices.get(*ci)) else { continue };
                    let picked = choices.get(&ch.id).and_then(|v| v.get(*slot)).cloned().unwrap_or_default();
                    Self::draw_choice_control(r, active, m, &self.choice_text(ch, &picked), None);
                }
                Row::Level(k) => self.draw_level_row(c, &level, *k, r, active, m),
                _ => {}
            }
        }
        // The six abilities: base, the race's bonus, the background's increase = total (modifier).
        for (i, r) in Self::origin_scores(self.origin_scores_top(c)).into_iter().enumerate() {
            let a = Ability::ALL[i];
            let active = sel == Some(Row::Ability(i));
            Self::draw_row_label(&a.shown(), p.x + 30.0, r, active);
            let control = Rect::new(r.x, r.y, 120.0, r.h);
            if method.is_some() {
                Self::draw_choice_control(control, active, m, &base.score(a).to_string(), None);
            } else {
                let t = base.score(a).to_string();
                let tw = measure_plain(&t, 22.0).width;
                draw_plain(&t, control.x + (control.w - tw) / 2.0, r.y + r.h / 2.0 + 7.0, 22.0, skin::normal());
            }
            let own = before.score(a) - base.score(a);
            if species && own != 0 {
                draw_plain(&abilities::signed(own as i64), r.x + 132.0, r.y + r.h / 2.0 + 6.0, 18.0, skin::highlight());
            }
            let chip = Self::origin_chip(r, species);
            if three.contains(&a) {
                let n = points[i];
                button_plain(chip, &format!("+{n}"), false, n > 0, chip.contains(m));
            }
            let total = hero.abilities.score(a);
            let t = format!("= {total}");
            let x = chip.right() + 12.0;
            draw_plain(&t, x, r.y + r.h / 2.0 + 8.0, 22.0, skin::normal());
            let x = x + measure_plain(&t, 22.0).width + 8.0;
            draw_plain(&format!("({})", abilities::signed(abilities::modifier(total) as i64)), x, r.y + r.h / 2.0 + 6.0, 16.0, skin::dim());
        }
        let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
        // Under the left column: where the class wants its best scores.
        let left_bottom = self.origin_left(c).iter().map(|(_, r)| r.bottom()).fold(Self::origin_scores(self.origin_scores_top(c))[5].bottom(), f32::max);
        if let (Some(cl), Some(_)) = (self.creator_class(c), method) {
            let order: Vec<String> = ability_order(Some(cl)).iter().take(3).map(|a| a.shown()).collect();
            let line = crate::lang::tr_ui("Placed for the {}: {} first").replacen("{}", &crate::lang::tr(&cl.name), 1).replacen("{}", &order.join(", "), 1);
            wrapped(&line, p.x + 30.0, left_bottom + 22.0, 380.0, 16.0, skin::dim(), room(left_bottom + 22.0, 16.0).min(2));
        }
        // The right column, under its rows: what the selected row gives, else the background.
        let (x, w) = (p.x + 430.0, 400.0);
        let right_bottom = choice_rows.iter().zip(&l.rows).filter(|(r, _)| !self.origin_left(c).iter().any(|(x, _)| x == *r)).map(|(_, r)| r.bottom()).fold(p.y + 80.0, f32::max);
        let mut y = right_bottom + if right_bottom > p.y + 80.0 { 24.0 } else { 20.0 };
        let langs: Vec<String> = hero.languages.iter().map(|id| crate::backgrounds::language_label(id)).collect();
        let languages = |y: f32| if langs.is_empty() { y } else { wrapped(&format!("{} {}", crate::lang::tr_ui("Languages:"), langs.join(", ")), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(2)) + 4.0 };
        match sel {
            Some(Row::Choice(ci, slot)) => {
                if let Some(ch) = race.as_ref().and_then(|r| r.choices.get(ci)) {
                    // (The trait the picked option gives, a lineage's, under its name; else the trait
                    // the choice belongs to under the choice's label.)
                    let picked = choices.get(&ch.id).and_then(|v| v.get(slot)).cloned().unwrap_or_default();
                    let own = format!("{}:{picked}", ch.id);
                    let option = race.as_ref().and_then(|r| r.traits.iter().find(|t| t.choice == own && t.level == 0));
                    let heading = option.map_or_else(|| crate::lang::tr(&ch.label), |t| crate::lang::tr(&t.name));
                    y = wrapped(&heading, x, y, w, 17.0, skin::highlight(), room(y, 17.0).min(1));
                    if let Some(t) = option.or_else(|| race.as_ref().and_then(|r| r.traits.iter().find(|t| t.id == ch.id))) {
                        y = scrolled(&self.windows.scrolls, "trait", &super::levelup::told(t.text_only, crate::lang::tr(&t.description)), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(8)) + 6.0;
                    }
                    if matches!(ch.kind, ChoiceKind::Skill | ChoiceKind::Tool) {
                        let opts = self.choice_options(c, ch);
                        Self::draw_skill_options(&opts, &self.race_picked(c, ci, ch, &opts), &self.held_for_race(c, ci), x, y + 6.0, w, l.start.y - 8.0);
                        return;
                    }
                }
                languages(y);
            }
            Some(Row::Level(k)) => {
                if let Some(cl) = self.creator_class(c) {
                    self.draw_level_option(cl, &level, c, k, x, y, w, &room);
                }
            }
            _ => {
                if matches!(sel, Some(Row::BgLanguage(_))) {
                    y = languages(y);
                }
                if let Some(b) = bg {
                    y = wrapped(&crate::lang::tr(&b.name), x, y, w, 18.0, skin::highlight(), room(y, 18.0).min(1));
                    if !b.description.is_empty() {
                        y = scrolled(&self.windows.scrolls, "background", &crate::lang::tr(&b.description), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(3)) + 4.0;
                    }
                    if let Some(f) = self.project.db.feat(&b.feat) {
                        y = wrapped(&format!("{} {}", crate::lang::tr_ui("Feat:"), crate::lang::tr(&f.name)), x, y, w, 16.0, skin::normal(), room(y, 16.0).min(1));
                        y = scrolled(&self.windows.scrolls, "background-feat", &crate::lang::tr(&f.description), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(3)) + 4.0;
                    }
                    let profs: Vec<String> = b.proficiencies.iter().map(|id| crate::lang::tr_ui(&abilities::proficiency_name(&abilities::proficiency_id(id))).into_owned()).collect();
                    if !profs.is_empty() {
                        y = wrapped(&profs.join(", "), x, y, w, 16.0, skin::normal(), room(y, 16.0).min(2)) + 4.0;
                    }
                    let gear: Vec<String> = b.equipment.iter().filter(|s| !s.item.is_empty()).map(|s| if s.count > 1 { format!("{} x{}", self.item_name(&s.item), s.count) } else { self.item_name(&s.item) }).collect();
                    if c.bg_gold && b.gold > 0 {
                        y = wrapped(&format!("{} {}", crate::lang::tr_ui("Gold:"), Self::format_cp(b.gold * 100)), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(1)) + 4.0;
                    } else if !gear.is_empty() {
                        y = wrapped(&format!("{} {}", crate::lang::tr_ui("Equipment:"), gear.join(", ")), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(3)) + 4.0;
                    }
                }
                if !matches!(sel, Some(Row::BgLanguage(_))) {
                    languages(y);
                }
            }
        }
    }

    /// The feats page: the background's feat and the race's (a human's Versatile) with their
    /// choices on the right; the feats and their texts on the left.
    fn draw_creator_feats(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let race = self.creator_race(c);
        let choices = self.creator_choices(c);
        let bg_rows = self.creator_feat_rows(c, FeatFrom::Background);
        let race_rows = self.creator_feat_rows(c, FeatFrom::Race);
        let row_text = |rows: &[ChoiceRow], picks: &[Option<usize>], k: usize| -> String {
            let Some(row) = rows.get(k) else { return String::new() };
            let label = super::levelup::tr_any(&row.label);
            let value = row.options.get(Self::feat_pick(picks, rows, k)).map_or(String::new(), |o| super::levelup::tr_any(&o.1));
            let value = value.strip_prefix(&format!("{label}: ")).map_or(value.clone(), str::to_string);
            format!("{label}: {value}")
        };
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let active = sel == Some(*row);
            match row {
                Row::BgFeat(i) => Self::draw_choice_control(r, active, m, &row_text(&bg_rows, &c.bg_feat, *i), None),
                Row::RaceFeat(i) => Self::draw_choice_control(r, active, m, &row_text(&race_rows, &c.race_feat, *i), None),
                Row::Choice(ci, slot) => {
                    let Some(ch) = race.as_ref().and_then(|r| r.choices.get(*ci)) else { continue };
                    let picked = choices.get(&ch.id).and_then(|v| v.get(*slot)).cloned().unwrap_or_default();
                    Self::draw_choice_control(r, active, m, &self.choice_text(ch, &picked), None);
                }
                _ => {}
            }
        }
        let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
        let (x, w) = (p.x + 30.0, 380.0);
        let mut y = p.y + 100.0;
        for from in [FeatFrom::Background, FeatFrom::Race] {
            let Some((f, _)) = self.creator_feat(c, from) else { continue };
            if room(y, 17.0) < 2 {
                break;
            }
            let whence = match from {
                FeatFrom::Background => self.creator_background(c).map(|b| crate::lang::tr(&b.name)).unwrap_or_default(),
                FeatFrom::Race => race.as_ref().map(|r| crate::lang::tr(&r.name)).unwrap_or_default(),
            };
            y = wrapped(&format!("{} ({whence})", crate::lang::tr(&f.name)), x, y, w, 18.0, skin::highlight(), 1);
            let boxed = if from == FeatFrom::Background { "feat-background" } else { "feat-species" };
            y = scrolled(&self.windows.scrolls, boxed, &crate::lang::tr(&f.description), x, y, w, 15.0, skin::dim(), room(y, 15.0).min(7)) + 10.0;
        }
        // Under the rows: what the row leaves out, the selected option's text (a spell's).
        let held = match sel {
            Some(Row::BgFeat(i)) => bg_rows.get(i).map(|r| self.feat_row_held(c, FeatFrom::Background, r)),
            Some(Row::RaceFeat(i)) => race_rows.get(i).map(|r| self.feat_row_held(c, FeatFrom::Race, r)),
            _ => None,
        }
        .unwrap_or_default();
        let pick = match sel {
            Some(Row::BgFeat(i)) => bg_rows.get(i).and_then(|r| r.options.get(Self::feat_pick(&c.bg_feat, &bg_rows, i))).cloned(),
            Some(Row::RaceFeat(i)) => race_rows.get(i).and_then(|r| r.options.get(Self::feat_pick(&c.race_feat, &race_rows, i))).cloned(),
            Some(Row::Choice(ci, _)) => race.as_ref().and_then(|r| r.choices.get(ci)).and_then(|ch| choices.get(&ch.id).and_then(|v| v.first()).map(|id| (format!("{}{id}", crate::feats::PICK), ch.option_name(id)))),
            _ => None,
        };
        if let Some((id, name)) = pick {
            let below = l.rows.iter().map(|r| r.bottom()).fold(p.y + 80.0, f32::max) + 24.0;
            let text = id
                .strip_prefix(crate::feats::SPELL_PICK)
                .and_then(|s| self.project.db.spells.iter().find(|x| x.id == s))
                .map(|s| crate::lang::tr(&s.description))
                .or_else(|| self.feat_text(&id))
                .unwrap_or_default();
            let name = self.project.db.feat(id.strip_prefix(crate::feats::PICK).unwrap_or("")).map_or_else(|| super::levelup::tr_any(&name), |f| crate::lang::tr(&f.name));
            let below = self.draw_held(&held, p.x + 430.0, below, 400.0, room(below, 15.0).min(3));
            let yy = wrapped(&name, p.x + 430.0, below, 400.0, 17.0, skin::highlight(), room(below, 17.0).min(1));
            if !text.is_empty() {
                scrolled(&self.windows.scrolls, "pick", &text, p.x + 430.0, yy, 400.0, 15.0, skin::dim(), room(yy, 15.0).min(8));
            }
        }
    }

    /// The spells page: the checklist on the left, the selected spell on the right.
    fn draw_creator_spells(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let list = self.creator_spell_list(c);
        let (nc, ns, _, _) = self.creator_spell_choices(c);
        let (pc, ps) = self.creator_spell_counts(c);
        let mut counts = Vec::new();
        if nc > 0 {
            counts.push(crate::lang::tr_ui("Cantrips: {} of {}").replacen("{}", &pc.to_string(), 1).replacen("{}", &nc.to_string(), 1));
        }
        if ns > 0 {
            let what = if self.creator_class(c).is_some_and(|cl| cl.id == "wizard") { "Spellbook: {} of {}" } else { "Spells: {} of {}" };
            counts.push(crate::lang::tr_ui(what).replacen("{}", &ps.to_string(), 1).replacen("{}", &ns.to_string(), 1));
        }
        let held = self.held_cantrips(c);
        draw_plain(&fit_plain(&counts.join("   "), 18.0, 400.0), p.x + 30.0, p.y + 100.0, 18.0, skin::highlight());
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let Row::Spell(i) = row else { continue };
            if r.w <= 0.0 {
                continue;
            }
            let Some((id, cantrip)) = list.get(*i) else { continue };
            let active = sel == Some(*row);
            // (A cantrip the hero has from elsewhere can't be picked: greyed, with where from.)
            let whence = held.iter().find(|(h, _)| *cantrip && h == id).map(|(_, w)| w);
            let on = c.spells.contains(id) && whence.is_none();
            if active {
                skin::cursor(r, Color::new(1.0, 0.86, 0.45, 1.0));
            } else if r.contains(m) {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, 0.08));
            }
            // The check box, the name and its level.
            let b = Rect::new(r.x + 6.0, r.y + 6.0, r.h - 12.0, r.h - 12.0);
            draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.5, skin::line(if whence.is_some() { 0.3 } else { 0.9 }));
            if on {
                draw_rectangle(b.x + 3.0, b.y + 3.0, b.w - 6.0, b.h - 6.0, skin::highlight());
            }
            let d = self.project.db.spell(id);
            let name = d.map_or(id.clone(), |d| d.name.clone());
            let tail = if let Some(w) = whence { crate::lang::tr_ui("already yours ({})").replacen("{}", w, 1) } else if *cantrip { crate::lang::tr_ui("cantrip").into_owned() } else { crate::lang::tr_ui("level {}").replacen("{}", &d.map_or(1, |d| d.level).to_string(), 1) };
            let tw = measure_plain(&tail, 15.0).width;
            draw_plain(&fit_plain(&name, 19.0, r.w - b.w - tw - 30.0), b.right() + 10.0, r.y + 20.0, 19.0, if whence.is_some() { skin::disabled() } else if on { skin::highlight() } else { skin::normal() });
            draw_plain(&tail, r.right() - tw - 8.0, r.y + 19.0, 15.0, if whence.is_some() { skin::disabled() } else { skin::dim() });
        }
        // A list longer than the page: which rows show.
        let shown = Self::creator_list_shown(c.page);
        if list.len() > shown {
            let t = crate::lang::tr_ui("{}-{} of {}").replacen("{}", &(c.scroll + 1).to_string(), 1).replacen("{}", &(c.scroll + shown).min(list.len()).to_string(), 1).replacen("{}", &list.len().to_string(), 1);
            let tw = measure_plain(&t, 15.0).width;
            draw_plain(&t, p.x + 430.0 - tw, p.y + 100.0, 15.0, skin::disabled());
        }
        // The selected spell.
        let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
        let Some(Row::Spell(i)) = sel else { return };
        let Some(d) = list.get(i).and_then(|(id, _)| self.project.db.spell(id)) else { return };
        let (x, w) = (p.x + 460.0, 370.0);
        let mut y = p.y + 110.0;
        y = wrapped(&d.name, x, y, w, 22.0, skin::highlight(), 1) + 2.0;
        let kind = if d.level == 0 { crate::lang::tr_ui("Cantrip").into_owned() } else { crate::lang::tr_ui("Level {}").replacen("{}", &d.level.to_string(), 1) };
        let school = if d.school.is_empty() { String::new() } else { format!(" - {}", crate::lang::tr_ui(&d.school)) };
        y = wrapped(&format!("{kind}{school}"), x, y, w, 16.0, skin::normal(), 1) + 2.0;
        let mut facts = vec![crate::lang::tr_ui(&d.casting.label()).into_owned(), match d.range {
            crate::skills::SpellRange::Feet(f) => crate::lang::feet(f as f32),
            r => crate::lang::tr_ui(&r.label()).into_owned(),
        }];
        if let Some(a) = d.area {
            facts.push(a.label());
        }
        if d.concentration {
            facts.push(crate::lang::tr_ui("concentration").into_owned());
        }
        y = wrapped(&facts.join(" - "), x, y, w, 16.0, skin::dim(), room(y, 16.0).min(2)) + 6.0;
        scrolled(&self.windows.scrolls, "creator-spell", &d.description, x, y, w, 15.0, skin::dim(), room(y, 15.0).min(14));
    }

    /// The store page: the stock on the left (price, how many bought, - / +), the purse, the
    /// cart and the selected item on the right.
    fn draw_creator_store(&self, c: &Creator, choice_rows: &[Row], l: &Layout, sel: Option<Row>, m: Vec2) {
        let p = l.panel;
        let stock = self.creator_store(c);
        let (gold, spent) = self.creator_purse(c);
        let profs = self.creator_profs(c);
        let has = |p: &str| profs.iter().any(|x| x == p);
        let proficient = |d: &crate::defs::ItemDef| {
            let weapon = d.weapon.as_ref().is_none_or(|w| crate::srd::equipment::weapon_proficient(has, w, &d.srd));
            let armor = d.armor.as_ref().and_then(|a| a.category).is_none_or(|cat| crate::srd::equipment::armor_proficient(has, cat));
            weapon && armor
        };
        // (Dearer than the gold alone, the class's whole equipment is the SRD's option A: said, for a part put back ends it.)
        let kit = gold > self.creator_class(c).map_or(0, |cl| cl.starting_gold_cp());
        let line = crate::lang::tr_ui(if kit { "Class equipment and gold, {} left of {}" } else { "Gold left: {} of {}" }).replacen("{}", &Self::format_cp(gold.saturating_sub(spent)), 1).replacen("{}", &Self::format_cp(gold), 1);
        draw_plain(&fit_plain(&line, 18.0, 470.0), p.x + 30.0, p.y + 100.0, 18.0, skin::highlight());
        super::shop_ui::draw_tabs(&self.creator_store_tab_rects(c), c.store_tab, m);
        if stock.is_empty() {
            draw_text("Nothing here.", p.x + 42.0, p.y + 170.0, 20.0, skin::disabled());
        }
        for (k, row) in choice_rows.iter().enumerate() {
            let r = l.rows[k];
            let Row::Item(i) = row else { continue };
            if r.w <= 0.0 {
                continue;
            }
            let Some((id, price)) = stock.get(*i) else { continue };
            let Some(d) = self.project.db.item(id) else { continue };
            let active = sel == Some(*row);
            if active {
                skin::cursor(r, Color::new(1.0, 0.86, 0.45, 1.0));
            } else if r.contains(m) {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, 0.08));
            }
            self.assets.draw_icon_in(&d.icon, Rect::new(r.x + 4.0, r.y + 2.0, r.h - 4.0, r.h - 4.0), WHITE);
            let (minus, plus) = Self::cart_buttons(r);
            let n = c.cart.get(id).copied().unwrap_or(0);
            let price_t = Self::format_cp(*price);
            let pw = measure_plain(&price_t, 16.0).width;
            let count_t = if n > 0 { format!("x{n}") } else { String::new() };
            let room = minus.x - r.x - 44.0 - pw - 52.0;
            let col = if !proficient(d) { skin::dim() } else if n > 0 { skin::highlight() } else { skin::normal() };
            draw_plain(&fit_plain(&d.name, 19.0, room), r.x + 36.0, r.y + 20.0, 19.0, col);
            draw_plain(&count_t, minus.x - 48.0 - pw - 8.0, r.y + 20.0, 17.0, skin::highlight());
            draw_plain(&price_t, minus.x - pw - 8.0, r.y + 20.0, 16.0, if spent + price > gold { skin::disabled() } else { skin::dim() });
            button(minus, "-", false, false, minus.contains(m));
            button(plus, "+", false, false, plus.contains(m));
        }
        let shown = Self::creator_list_shown(c.page);
        if stock.len() > shown {
            let t = crate::lang::tr_ui("{}-{} of {}").replacen("{}", &(c.scroll + 1).to_string(), 1).replacen("{}", &(c.scroll + shown).min(stock.len()).to_string(), 1).replacen("{}", &stock.len().to_string(), 1);
            let tw = measure_plain(&t, 15.0).width;
            draw_plain(&t, p.x + 500.0 - tw, p.y + 100.0, 15.0, skin::disabled());
        }
        // The right column: the selected item, then the cart.
        let room = |y: f32, size: f32| (((l.start.y - 8.0) - y) / (size + 2.0)).max(0.0) as usize;
        let (x, w) = (p.x + 530.0, 300.0);
        let mut y = p.y + 110.0;
        if let Some(d) = match sel {
            Some(Row::Item(i)) => stock.get(i).and_then(|(id, _)| self.project.db.item(id)),
            _ => None,
        } {
            y = wrapped(&d.name, x, y, w, 21.0, skin::highlight(), 1) + 2.0;
            if let Some(stats) = super::ui::item_stats_line(d) {
                y = wrapped(&stats, x, y, w, 16.0, skin::normal(), room(y, 16.0).min(2));
            }
            if d.weight > 0.0 {
                y = wrapped(&crate::lang::pounds(d.weight), x, y, w, 15.0, skin::dim(), 1);
            }
            if !proficient(d) {
                y = wrapped(&crate::lang::tr_ui("Your class isn't trained with it."), x, y + 2.0, w, 16.0, skin::text(skin::Text::Negative, Color::new(1.0, 0.55, 0.45, 1.0)), room(y + 2.0, 16.0).min(2));
            }
            y = scrolled(&self.windows.scrolls, "store-item", &d.description, x, y + 4.0, w, 15.0, skin::dim(), room(y + 4.0, 15.0).min(5)) + 10.0;
        }
        if !c.cart.is_empty() && room(y, 17.0) > 1 {
            y = wrapped(&crate::lang::tr_ui("Bought:"), x, y, w, 17.0, skin::normal(), 1);
            let bought: Vec<String> = c.cart.iter().map(|(id, n)| if *n > 1 { format!("{} x{n}", self.item_name(id)) } else { self.item_name(id) }).collect();
            wrapped(&bought.join(", "), x, y, w, 15.0, skin::dim(), room(y, 15.0));
        }
    }
}
