# 12. Languages

A game is written in one language and can offer translations. Players choose the language in
*Options › Gameplay › Language*; by default the game starts in the system's (in a browser: the browser's)
language when the game offers it.

## Translating a game

1. On the **Languages** page (under *Game* in the Project browser), set the language the game is
   **written in** (a code like `en`).
2. **Add a language** by its code (`de`, `fr`, `pt-br`…) and *Add*. It writes `lang/<code>.ron` into
   the project with every text players see, each with an empty translation: names and descriptions
   of items, props, characters, quests and their stages, spells (with their components and duration,
   `V, S, M` and `Instantaneous`: German `V, G, M`, `Unmittelbar`), classes (with their subclasses and
   features) and achievements, the game's name,
   the maps' titles, shops' titles, the menus' own entries and the credits text, the lines and
   choices of every trigger, the lock, container and furniture messages, and the texts scripts (the
   project's and its enabled [plugins'](18-plugins.md)) pass to `say`, `choice` and `text`. A script text is found only as one string: write `say("You have {coins} coins.")`
   after `set_var("coins", item_count("coin"))`, not `say("You have " + n + " coins.")`, whose
   pieces can't be translated. The page lists the languages with how far each is translated; the
   engine's own languages are offered with a click.
3. **Translate…** opens the language's **table**: every text beside its translation, typed in
   place; *Only what isn't translated* and a search narrow it; the language's own name is at the
   top. *Save* (or *Save all*, Ctrl+S) writes the file. The file is plain text
   too, for any text editor:

   ```
   (
       name: "Deutsch",
       texts: {
           "Apple": "Apfel",
           "Welcome to Emberbrook, {player}.": "Willkommen in Glutbach, {player}.",
           "Halt, traveller!": "",
       },
   )
   ```

   Keep the placeholders (`{player}`, `{variable}`); `{sir|madam}` gets the pair of the new language.
   Keep a dialog's [message codes](07-events.md#message-codes) too, around the words they belong to
   in the new language (`{c:gold}Schlüssel{/c}`); *Problems* lists translations that lost one.
   An empty or missing translation shows the original text.
4. After changing the game, **Update from the game** adds new texts and keeps every translation
   already made; texts no longer used are listed (*Take them out*).
5. **Play in it** starts the game from its title screen in that language; *Play-tests start in*
   picks the language play-tests keep starting in. *Take off the list* stops offering a language
   (its file stays).

Exported games carry the translation files.

## Translations from the asset library

Library assets bring the translations of their own texts. Taking an asset from the library (*Add N to the
project* on the Library tab, dragging it onto a map, *In this project* after an update) adds its
texts' translations into the language files the project already has: a project translated into German gets the German of
the new chest, item or character at once, and the asset's texts don't show up as untranslated. A
translation the project already has is never replaced: change one in the table and taking the
asset again keeps yours. Languages the project doesn't offer are left out; adding a language later
(*Add*, or *Update from the game* on its table) fills the empty translations of the assets the project took
from the library with the library's, and says how many (`41 translated from the asset library`).

*Send to library* carries the asset's translations back with it, from every language file of the
project, into the library's own `lang/` folder; packs carry them too. The starter library comes
with **German** for all its assets (items, spells, classes, characters, props and the rest), so a German game made from it starts translated. The starter's update shows a changed
translation as a change of the asset, and keeps a translation you changed as your edit.

## The engine's own texts

R(ust)PG2D's menus, windows, HUD and messages come translated for **German** (`de`), **French**
(`fr`), **Spanish** (`es`), **Brazilian Portuguese** (`pt-br`, also used for `pt`), **Italian**
(`it`), **Polish** (`pl`), **Russian** (`ru`), **Japanese** (`ja`) and **Simplified Chinese**
(`zh-hans`, also used for `zh` and `zh-cn`). A project that offers one of these languages only
translates its own content. A game **written in** one of them (a German game: *written in* `de`)
shows these texts in its language too, its own texts as written. All but German are drafts made with AI help: corrections from native
speakers are welcome (the files are `crates/engine/lang/<code>.ron` in the repository).

The game's built-in fonts draw these texts in all nine languages (since 0.37). A project's own
texts in Japanese, Chinese or Korean need a font with their characters (below): the starter library's
Noto Serif CJK fonts have them. The project check (Problems) checks the built-in texts of each language the project
offers along with its own.

A project's `lang/<code>.ron` can add or replace the engine's texts in a `ui` section, where `{}`
stands for a value (`{0}`, `{1}` pick values by position, to change their order):

```
ui: {
    "Lv {}": "St. {}",
}
```

Where one English word is said two ways in a language, its entries carry the place in brackets:
`"Light (weapon)": "Leicht"` beside `"Light": "Licht"`, and `"None (piece)"`, `"None (background)"`,
`"None (conditions)"` for the creator's pieces, its background and the sheet's conditions (German
*Ohne*, *Keiner*, *Keine*). English players read the word without the bracket.

### Feet or metres

English shows lengths, weights and distances as the SRD writes them: feet, pounds and miles.
**Every other language shows them metric**, as the SRD's metric editions do: 5 ft = 1.5 m (a tile
is 1.5 m by 1.5 m, 30 ft = 9 m), 1 lb = 0.5 kg, 1 mile = 1.5 km. This covers the game's own
texts: the speed and the carried weight on the character sheet, the fight's movement line, spell
ranges and areas, weapon ranges, darkvision, a fall. The rules keep counting in feet and pounds
(and scripts get feet: `npc_stat(target, "speed")` is `30`); only what players read changes. A
project's language file can choose otherwise with `units: Imperial` (or `units: Metric` for a
game written in English that wants metres); the words come from `ui` entries such as
`"unit:m": "м"` and `"unit:decimal": ","` (the decimal mark of every number the game's own texts
show: `0,35s`, `Zoom 1,2x`). Dice take the language's letter the same way
(`"unit:die": "W"`: `1W10` in German), and the abbreviations of the abilities, the armor class, hit
points and challenge are `ui` entries too (`"STR": "STÄ"`, `"AC": "RK"`). So are the short badges
of conditions and boons over heads and on the HUD (`"badge:PSN": "GIF"` for *Poisoned*,
`"badge:SPD": "TMP"`); a badge made from a damage type, a skill or a spell is the first three
letters of its name in the player's language (*Feuer*: `FEU`).

The texts of a game's own content are translated as written: write metres into a translation
(the starter library's German does, `9 m`, `0,5 kg`).

## Fonts for other scripts

The built-in fonts ([Definitions › Fonts](05-database.md#fonts)) have Latin with every accent,
Greek and Cyrillic, and the Japanese and Chinese characters of the game's own texts. For a game's
own Japanese, Chinese or Korean texts, and other scripts, add a font that has them and choose it
on the *Look & feel* page, as the font of a role or as a **fallback**: each character comes from
the first font that has it (the role's font, then the fallbacks, then the built-in fonts; a role
without a font of the project keeps its built-in font for the letters that one has, so a CJK font
added only as a fallback draws the CJK characters and leaves the Latin text as it was), so one
line can mix one font's Latin letters with a CJK font's characters. The project check lists the
characters of each language that no font covers. The starter library has **Noto Serif CJK** in
four forms, each cut to its language's common characters: `noto_serif_cjk_jp` (Japanese, JIS X
0208), `noto_serif_cjk_sc` (Simplified Chinese, GB 2312), `noto_serif_cjk_tc` (Traditional
Chinese, Big5 level 1) and `noto_serif_cjk_kr` (Korean, KS X 1001); and **Fusion Pixel** (a pixel
font) in its Korean and Traditional Chinese forms, which has every CJK character. Chinese,
Japanese and Korean write many of the same characters in slightly different shapes: the first
fallback that has a character draws it, so put the font of the game's main CJK language first.

Lines wrap at spaces and, in Chinese and Japanese, between characters, following the usual rules
(*kinsoku*): a line never starts with a closing mark (、。」！？ ー, small kana) and never ends
with an opening one (「（). Korean wraps at its spaces. Lines in other scripts that use no spaces
(Thai, for one) still need line breaks (`\n`) where a line should end; right-to-left scripts
(Arabic, Hebrew) aren't supported yet.

The *Language* option shows each language by its own name (*Deutsch*, *日本語*, *Русский*),
from the `name` of its `lang/<code>.ron` or a built-in list. Players can type names in any
script the fonts have (the character creator), but not through an input method (IME): letters
typed directly arrive, composed Japanese or Chinese input does not.

The editor draws with its own font, which has no Chinese, Japanese or Korean characters. When a
language's **table** has letters that font lacks, the editor looks for a font that has them: one of
the project's fonts first (those the game's roles name before the others), else one of this
computer's (the usual font folders: on Linux `~/.local/share/fonts` and `/usr/share/fonts`, which
holds the Noto CJK fonts on most systems; `C:\Windows\Fonts` on Windows; `/System/Library/Fonts` and
`/Library/Fonts` on macOS). Above the table it says which font draws them; only letters the
editor's own font lacks are drawn with it. When no font has them they show as boxes, and the table
says so. Elsewhere in the editor (forms, lists) such texts show as boxes until a table has found a
font. The game always draws them with the project's fonts.

The example project offers German for all of its texts.
