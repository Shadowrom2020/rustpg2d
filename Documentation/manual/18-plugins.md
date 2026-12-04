# 18. Plugins

A **plugin** is an add-on for a game: its own scripts, [script hooks](08-scripting.md#script-hooks),
menu entries, HUD elements, settings and assets, kept in a folder of its own. Unlike assets from
the [asset library](11-asset-library.md), which are copied into the project and become its own,
a plugin stays apart: switch it off and it is gone from the game, add a newer version and it
replaces the old one, keeping your settings.

## Using plugins

The **Scripts & plugins** page (under *Game* in the Project browser) lists the project's plugins at
its top, in the order the game loads them.

- **Add a plugin**: *From a file…* adds the plugins of a pack someone shared (`.r2dpack`), or a
  plugin file of 0.35 (`.r2dplugin`); below it the plugins of
  your asset library are offered (*Add*, or *Update to …* when the library has a newer version). A
  plugin the project already has is replaced when the new one has the same or a newer version; an
  older one is refused (remove the plugin first to go back).
- The **tick** switches a plugin on and off. Plugins that are off stay in the project with their
  values, but the game doesn't load them.
- **^** and **v** change the load order: plugins load after the project's own scripts, in this
  order; their hooks run by priority like the project's.
- **Parameters**: the plugin's settings, each with a field that fits it (a number, a text, on /
  off, a sprite sheet, a sound, an item, a map, a colour). *Default* goes back to the plugin's own
  value.
- **Keys**: the plugin's [keys](#keys), each with its name, a tick (off: the binding is turned
  off in this game, players don't see it) and its key in this game: type another one (`m`, `f6`,
  `alt+q`, `ctrl+shift+m`; empty = no key, players may bind one) and press Enter. *Default* goes
  back to the plugin's own key. A key that clashes with one of the game's own keys or another
  plugin's says so beside it (*clashes with Journal*). Players change the keys again in their
  Options › Controls.
- **Remove** takes it out of the project (its files are kept under `editor/backup`).

Every change is saved at once. The project check (Problems) lists plugins whose folder is missing, that
need a newer R(ust)PG2D (their **script API** is newer than this version's: the game leaves them
out), hooks, menu entries and keys that run a function nobody has, keys whose default clashes with
the game's own keys or another plugin's key (*The plugin key 'quest_glance/glance' (j) clashes
with the game's 'Journal'*), and keys that aren't keys.

[Exported games](14-publishing.md) carry the plugins that are on.

## Making a plugin

A plugin is the folder `plugins/<id>/` of a project (the id: letters, digits, `_`, `-`):

```
plugins/hard_mode/
  plugin.ron            what it is and brings
  scripts/hard_mode.rhai its functions
  defs/sounds.ron       its own definitions (optional): sheets, sounds, items, …
  sounds/roar.ogg       their files, relative to the plugin's folder
```

`plugin.ron`:

```ron
(
    name: "Hard mode",
    version: "1.0",
    author: "Your name",
    description: "Enemies hit harder.",
    api: "0.27",
    parameters: [
        (name: "times", label: "Damage ×", kind: Number, default: Some(2.0), min: 1.0, max: 5.0,
         help: "How much harder enemies hit"),
    ],
    hooks: [(hook: "damage", function: "hard_mode_damage", priority: 10)],
    pause_entries: [Custom(label: "Hard mode", function: "hard_mode_info")],
    hud: {"badge": (kind: Text(text: "Hard mode"), anchor: TopRight, x: 10.0, y: 40.0,
                    hide_flag: "hard_mode_badge_off")},
    keys: [
        (name: "badge", label: "Hard mode badge (show / hide)", key: "alt+h",
         function: "hard_mode_badge"),
    ],
)
```

| Field | What it is |
|---|---|
| `name`, `version`, `author`, `description` | Shown in the plugins' list. `version` is dotted numbers (`1.2.0`): a higher one is an update. |
| `api` | The [script API](08-scripting.md) version the plugin needs, like `0.27`; empty = any. A plugin needing a newer API than the editor's and game's isn't loaded. |
| `parameters` | Settings the project fills in: `name` (what scripts ask for), `label`, `kind` (`Number`, `Text`, `Flag`, `Sprite`, `Sound`, `Item`, `Map`, `Color`), `default`, for numbers `min` / `max`, and a `help` sentence. |
| `hooks` | [Script hooks](08-scripting.md#script-hooks): hook, function, priority. |
| `title_entries`, `pause_entries` | [Menu entries](05-database.md#title-screen-and-menus) added to the title screen (before *Exit*) and the pause menu (before *Save and quit*), usually `Custom(label, function, detail)`. |
| `hud` | HUD elements shown while the plugin is on, by id, like the ones scripts set with `hud_text` / `hud_image` / `hud_bar` / `hud_minimap` (`kind`: `Text(text)`, `Image(sheet, frame)`, `Bar(…)`, `Minimap(tiles)`; `anchor`, `x`, `y`: how far in from the anchor's edges, `size`, `color`). They aren't saved. A text's placeholders (`{coins}`, a text variable `{name}`) are filled in every frame. `hide_flag`: a flag that hides the element while it is set (a key of the plugin switches it with `set_flag`; flags are saved). |
| `keys` | [Keys](#keys) the plugin binds: `name`, `label`, `key`, `function`, `when`, `held`. |

**Scripts**: every `.rhai` file in the plugin's `scripts/` folder. All functions of the project and
its plugins share one name space, so start a plugin's function names with its id
(`hard_mode_damage`). A plugin reads its settings with `plugin_param("hard_mode", "times")`:

```rust
fn hard_mode_damage(m) {
    if m.target == "player" {
        m.amount *= plugin_param("hard_mode", "times");
    }
    m
}
```

**Definitions**: `defs/*.ron` in the plugin's folder, in the project's format, with files named
relative to the plugin's folder. The game adds the ones the project doesn't have; a definition the
project has with the same id stays the project's. The editor doesn't list them among the project's
definitions: they belong to the plugin. Sprite sheets, sounds, materials and fonts find their files in the
plugin's folder; 3D models aren't supported in plugins yet.

### Keys

A plugin can bind **keys of its own** (keyboard only), so players can switch or open what it
adds. Each entry of `keys`:

| Field | What it is |
|---|---|
| `name` | What scripts ask for (`plugin_key_down("badge")`) and the player's settings remember it by (as `plugin/name`). |
| `label` | What the player reads in Options › Controls, under the plugin's name; empty = the name. Translated like the plugin's other texts (through the game's translations). |
| `key` | Its key unless the project or the player changes it: a key's name (as autoplay writes them: `n`, `f6`, `space`, `kpplus`) with `ctrl+`, `shift+`, `alt+` before it (`alt+q`, `ctrl+shift+m`); empty = no key (the player may bind one). A key without modifiers counts while Ctrl and Alt are up (Shift, which runs, may be held); with them it needs them held. Escape and the modifier keys alone can't be a plugin's key. |
| `function` | The script function it calls: once when the key is pressed, or with `held` every frame while it is held and once more when it is let go. Empty = none: scripts ask `plugin_key_down(name)`. |
| `when` | Where it counts: `Exploring` (the default: walking around, not in a fight, no window open), `Fights` (also in a fight), `Always` (also while a window is open: the character window, the journal, the map screen, a script's window). Never in the pause menu, a dialog or a cut-scene, or while typing. |
| `held` | `true`: the function runs every frame while the key is held, and once more when it is let go (or stops counting), when `plugin_key_down(name)` is `false`: what a "hold to look" key needs. |

```rust
// The badge's key: hides and shows it (its HUD element has hide_flag: "hard_mode_badge_off").
fn hard_mode_badge() {
    set_flag("hard_mode_badge_off", !flag("hard_mode_badge_off"));
}
```

**For the player:** Options › Gameplay › Controls lists the plugins' keys below the game's own,
under each plugin's name; they are rebound (Enter, then the key with its modifiers), cleared (Del)
and reset like the others, and saved with the other controls (`plugin_keys` in the settings file).
A key that does something else where the plugin's key counts shows orange there (*N is also
Minimap (show / hide)*), on the plugin's row and on the other one.

**For the creator:** the *Scripts & plugins* page shows each plugin's keys; the project can give
one another default or turn it off (`PluginRef.keys` in `project.ron`), and the project check names
defaults that clash (above). `plugin_key_label(name)` says what the key is called now, for a hint;
`plugin_key_down(name)` whether it is held.

**Translations:** what an enabled plugin's scripts show players (`say`, `choice`, `text`, its
windows' lines…) is part of the project's translations, as the project's own scripts' texts are.
**Not covered yet**: its keys' labels, its HUD texts and its parameters' values aren't (the game
looks the labels and HUD texts up in the translations, so a translator may add them by hand).

## The starter plugins

The starter asset library brings five plugins (offered on the *Scripts & plugins* page), each a small example of what
plugins can do:

| Plugin | What it does | How |
|---|---|---|
| **Calendar** | The weekday and the season under the clock: "Moonday, Spring 3". Parameters: days per season, the seasons' and weekdays' names (comma-separated), show the year. Each name is shown in the player's language (`text()`): the names it comes with are in the translation templates. | A `map_enter` hook sets the flag `calendar_on`; its own common event (`defs/common_events.ron`, *Parallel while flag*) refreshes the text variable `calendar_text` every two seconds; a HUD text shows `{calendar_text}`. |
| **Hard mode** | The player and their companions take more damage (×2) and get less healing (×0.75). Parameters: both factors. A red *Hard mode* under the clock. | `damage` and `heal` hooks (priority 100, after the project's own) and a HUD text. |
| **Minimap** | A small map in the bottom right corner, drawn in ink on parchment like the map screen, with the fog of war, the quests' flags and the player's pin; a small map (a room) shows whole. N hides and shows it (kept in the save). | A `Minimap` HUD element with `hide_flag: "minimap_hidden"`; change its size, corner or tiles across in its `plugin.ron`. Its key *Minimap (show / hide)* (N) calls `minimap_toggle`, which flips the flag. |
| **Quest glance** | Hold O to see the active quests and their goals at the left of the screen, newest first, without opening the journal; let go and they are gone. Works while walking around and in fights. Parameter: how many quests at most (5). | A held key (`held: true`, `when: Fights`) calling `quest_glance`, which puts HUD lines up from `quest_log()` while `plugin_key_down("quest_glance/glance")` and takes them away once it is let go; a `load` hook clears lines a save may have caught. |
| **Damage number styles** | The numbers over hits: *bold* (bigger, critical hits with "!"), *comic* ("POW!", "OUCH", colourful) or *quiet* (small, soft). Parameters: the style, a minus on damage taken. | A `damage_number` hook. |

The example game uses the Calendar, the Minimap and the Quest glance.

## Sharing

A plugin travels in a **pack** ([The asset library › Packs](11-asset-library.md#packs)): a pack
holds plugins beside its assets (the command `packs.share FOLDER TITLE VERSION … plugin:ID`), and
installing it puts them into your asset library, where every project is offered them. A pack
holding only a plugin (tagged `plugin`, its id `plugin.<id>`: what a plugin shared on its own is
now) and a `.r2dplugin` file of 0.35 (the `data.pack` format with the folder's files under `<id>/`)
are both added with *From a file…* too. Raise `version` when you change a plugin, so projects
that have it can update.
