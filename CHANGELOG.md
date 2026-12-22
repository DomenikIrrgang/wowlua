# Changelog

All notable changes to wowlua. Each minor version closes a milestone of the [roadmap](spec/roadmap.md).

## Unreleased

### Fixed

- Tests (WoW Forever): the player always has a last name, as every WoW Forever character does: `UnitName("player")` returns `"Player", "Lastname"`, and `UnitPVPName("player")` `"Player Lastname"`. It returned no last name while `RegionalUniqueNamesEnabled()` was true, so an addon that joins the two names while its file loads (Syndicator) failed to load. A world profile's character or `mock.setPlayer` without `lastName` gets "Lastname" too, and `mock.player:setName(name)` keeps it. A new snapshot (`/wl snapshot`, then `wowlua profile snapshot`) records your character's last name, written as `Lastname` like your name and realm.

## 0.13.18 (2026-12-22)

### Changed

- `wowlua test` is over three times as fast for an addon with many test files and `test.blizzard-ui` (SuuUI's 509 files: 1:47 instead of 6:27 with 8 jobs). Blizzard's UI and your addon load, and the player logs in, once per job, and each test file starts from a copy of that client instead of doing it all again. Each file still starts fresh and sees nothing of the files before it. Files whose `config` names another profile, platform or screen than most load their own client, as before.
- **Test files load after the login** (breaking): a test file's top-level code now runs with the player already in the world; before, it ran just before the login. If a file prepares something your addon must find while it logs in (saved variables, an `@onLogin` or `PLAYER_LOGIN` handler of its own), give it `config({ lifecycle = "manual" })` and call `mock.login()` when it is ready, or move what every file needs to `tests/mocks/`. `lifecycle` is read before anything loads, so write it as a literal.

### Fixed

- Tests (WoW Forever): in a dungeon, raid, encounter or PvP match, who an enemy targets is secret, as in the game. A token reached through a unit outside your group (`targettarget` through the enemy you target, `focustarget`, `party1targettarget`) answers `UnitClass`, `UnitClassBase`, `UnitGUID` and `UnitName` with secrets and `C_Secrets.ShouldUnitIdentityBeSecret` true even when it names your party member, whose own `party1` stays readable. `UnitIsUnit` with such a token is a secret boolean against `"player"` and answers nothing (nil) against any other token, as `C_Secrets.CanCompareUnitTokens` says; `UnitIsUnit("target", "player")` of the enemy itself is a plain boolean again. `UnitIsPlayer`, `UnitReaction`, `UnitInParty` and `UnitIsFriend` stay readable. A target-of-target frame that read the class to colour itself got a plain class in tests and a secret one in the game: paint with the secret instead (`C_ClassColor.GetClassColor(token)` gives a colour with secret channels that `SetVertexColor`, `SetStatusBarColor` and `SetTextColor` take, and `SetAlphaFromBoolean` takes the secret `UnitIsUnit`).
- Tests (WoW Forever): calling `SecureGroupHeader_Update` or `SecureGroupPetHeader_Update` from your addon's code leaves your taint in tables every group header shares, as in the game. The next update of any header that lists fewer units (a pet gone, a member left) is then refused in a fight (its buttons' `Hide()`, `ClearAllPoints()` and `SetAttribute()`, its `SetWidth()` and `SetHeight()`), Blizzard's own headers too. Your tests of that case passed before. Never call a header's update yourself: set an attribute of your own per layout (`header:SetAttribute("myaddon-layout", n)`), and the header updates itself securely. Behind it, `wipe(t)` now leaves each cleared slot with the taint of whoever wrote it last, `#t` (and `table.insert` and the other functions that count a list) takes the taint of the empty slot where counting stops, and `table.insert` stores your value as yours. A refused method of a named frame is reported as `Name:Method()`, as in the game.
- Tests (WoW Forever): `C_LFGList.Search` from your addon's code while the group finder opens for the first time after login (a hook on its `OnShow`) is refused (`ADDON_ACTION_BLOCKED`), even when the player opened it, as in the game. The window's later openings allow it, and so does the first one once anything has searched since login. Your addon's "the game said no" path for that first search now runs in tests.

## 0.13.17 (2026-11-21)

### New

- `wowlua:hooks`: `hook(target, name, fn, { isolate = false })` (and `hookScript`) installs a hook as it is, for hot paths that can't fail. Isolated hooks are cheaper too: the isolation is set up once, not per call.
- Bag families in tests: `mock.defineItem(id, { family = 1 })` gives an item its family (`C_Item.GetItemFamily`), `mock.setBag(bag, { family = 1 })` makes a special bag (a quiver, a soul bag) that `GetContainerNumFreeSlots` reports and that takes only items of its family, first.
- E1006 (W1006 in basic mode): a function that uses a file-level `local` declared further down the file is reported when a global of that name exists. The function can't see the local yet, so it read the game's global instead, silently (`GLYPHS` is the client's string "Glyphs"). Move the local above the function, or write `_G.GLYPHS` to mean the global. When no such global exists, E1001 now says the local is declared further down.
- An addon can extend a class of an addon it depends on: give the class `@global("Name")` and write `class Plugin extends Name`.
- A class re-exported by another module (`export const Base = base.Base`) can be extended when imported by name (`import Base from "./api"`), as it already could through `import * as api`.

### Changed

- `wowlua:chat`: `whisper` and `whisperBnet` no longer open the chat line from your code. They aim it: the player's next Enter opens the whisper, and an open line switches to it; they return `true` when the line is open. Opening it from an addon made the game's chat state the addon's, and on WoW Forever every message the player sent in a fight was blocked until `/reload`. `insertLink` returns whether a line took the link and no longer opens one. `chat.open` is documented as safe only from the player's own click or key.
- `mock.click(frame)` clicks what a player's click on the frame's middle would: a frame your addon or test shows over it in a higher strata (an overlay, a dim, a click catcher, a first-run window) takes the click, as in the game. Otherwise the frame you name is clicked as before.

### Fixed

- Tests: a frame with one anchor and no size (or a size of 0, or only a width, or left and right anchors and no height) has no place, as in the game: `GetLeft()` and `GetRect()` return nil, `IsRectValid()` false, and frames anchored to it get no place and no `OnSizeChanged`. It had a 0-wide place at its anchor, so a window that waits for its body's first `OnSizeChanged` was sized in tests and stayed 0 x 0 in the game. Give such a frame a size, or anchor two opposite edges.
- Tests: `C_ChatInfo.SendChatMessage` from addon code in combat is blocked (`ADDON_ACTION_BLOCKED`, nothing sent), as on WoW Forever.
- Tests: a frame script your code sets off (`SetFocus` → `OnEditFocusGained`, `Click` → `OnClick`, `SetValue` → `OnValueChanged`) runs as your addon's code, as on WoW Forever, on secure frames too. Whatever Blizzard's script writes is then your addon's: focusing the chat line from your code makes `ACTIVE_CHAT_EDIT_BOX` yours (`issecurevariable` says so), which in the game blocks the player's chat in a fight until `/reload`. Your `Click()` of a secure handler button now fails as in the game ("Invalid 'self' frame handle"). These scripts ran as Blizzard's code. `OnShow` and `OnHide` still run as Blizzard's, whoever shows the frame.
- Profiles with the monitor on: a test file's own scripts and timers no longer run under the monitor's wrapper, and the wrapper shows as `[wowlua] wowlua/runtime.lua` in `--profile-out` reports instead of a file of your addon. Your addon's cost per frame is no longer inflated by the test's own work.
- Tests: `TakeInboxItem` with no room in the bags is refused as in the game ("Inventory is full.", then `MAIL_FAILED` with the item), and the item stays in the letter. It was lost. Taking an item from a COD letter now pays the COD.
- Tests (WoW Forever): `C_AuctionHouse.PlaceBid` from addon code is refused (`ADDON_ACTION_BLOCKED`) unless it runs in the player's click or key press, as in the game, so an addon's "the game said no" path runs in tests too.
- Tests: a `C_Timer.After(0, …)` set inside a timer's callback runs a frame later, so within the same `mock.advanceTime(1)`, as on the game's next frame, and at the latest in the next `mock.advanceTime`, however short. It always waited for the next advance.
- A frame's screenshot (`wowlua screenshot --frame`, `toMatchScreenshot`, `mock.screenshot`) is cropped to the frame and what is drawn of it. An empty container inside it (an aura row with no aura) no longer widens the image with the screen behind it. Stored images of such frames need `wowlua test -u` once.
- The `C_UnitAuras` getters (`GetAuraDataByIndex`, `GetPlayerAuraBySpellID`, …) and `C_TooltipInfo`'s aura functions return a plain `AuraData?` (`TooltipData?`): read `a.spellId` after `if a then`, no secrecy test first. The game gives addon code a plain table, or an error while auras are restricted, never a secret table.
- `C_CurveUtil.EvaluateColorFromBoolean` with a colour that has no alpha, such as `C_ClassColor.GetClassColor`'s, is reported by `wowlua check` (E2001) and fails in tests with the game's "Usage: …" error. The game refuses it; wowlua took it and used alpha 1. A `ColorMixin`'s `a` is now optional (`number?`), since a class colour has none.
- WoW Forever (camelot): `UnitAura`, `UnitBuff` and `UnitDebuff` are no longer declared, so `wowlua check` reports them (E1001 / W1001): the client has none of them and the call fails in the game. Use `C_UnitAuras`. The classic flavors keep them.
- Tests (WoW Forever): `C_CVar.GetCVarInfo` tells whether a CVar is stored per account or per character for the CVars recorded so far (`miniWorldMap` per character, `lockActionBars` per account, …). It said neither for every CVar.
- Tests: `GetMacroInfo` of a macro left on the question mark gives the icon of the spell (or item) it casts, as in the game. It gave the question mark.
- Tests: `fontString:SetFontObject(font)` gives the text the font object's colour, as in the game. A colour set before with `SetTextColor` stayed.
- Tests: `SelectTrainerService(i)` no longer fires `TRAINER_DESCRIPTION_UPDATE`, as on WoW Forever, so Blizzard's trainer frame keeps its own row and its Train button follows that row, not your addon's choice.
- `--manifest <file>` works in a workspace: at a root that is a package too, and in a member, `wowlua build`, `test` and `perf run` read that file instead of the folder's `wowlua.json`. So `wowlua perf run --manifest wowlua.perf.json` can measure without runtime checks while `wowlua test` keeps them.
- Tests and `wowlua perf`: a `C_Timer` timer that has fired its last time or is cancelled no longer stays in memory. Each one kept 125 to 210 bytes for the whole run, counted as your addon's memory.
- Tests: `frame:SetPropagateKeyboardInput(…)` from addon code in combat is now blocked (`ADDON_ACTION_BLOCKED`) on any frame, as on WoW Forever, so a key-capturing frame that switches it in a fight fails in tests too. It was allowed.
- Tests: a frame that hides while the mouse is over it now gets its `OnLeave` during the `Hide()`, and one hidden in the middle of a drag its `OnDragStop`, as in the game. `OnLeave` never ran, and `OnDragStop` ran only when the mouse came up.
- Dev builds (the monitor): `frame:GetScript(name)` gives back the function your addon set, so `frame:GetScript("OnSizeChanged") == fitter` is true as in a release build. It gave the monitor's wrapper, so such a check was never true in a dev build.
- `type(v) == "number"` no longer makes a secret value plain: `UnitHealth("player")` stays `number | Secret<number>` after it, so `hp + 1` is still E2040. In the game a secret number's `type()` is "number" too, and the arithmetic fails in combat.
- Runtime checks (`"exports"`, the dev build's default): the constructor of an exported class now checks its arguments (`bad argument #1 'name' to 'Gadget.new'`). A function written inside the constructor, or the first function after the class, was checked instead, as if it were exported, under the constructor's name.
- A generic subclass without its own constructor (`class Sub<T> extends Box<T> end`) now infers its type argument: `Sub.new(5)` is a `Sub<number>` and a wrong argument is reported. It was `Sub<any>`, unchecked.
- `class X extends api.Alias`, where `api.Alias` is only a type alias of a class, is now E3008 like the by-name form. It passed the check and extended nil when the addon ran.

## 0.13.16 (2026-11-19)

### New

- `mock.setNoReagentCost(recipeID)` makes a recipe cost no reagents, as `C_TradeSkillUI.HasNoReagentCost` then answers (false for every recipe otherwise); `mock.setCODEnabled(false)` turns cash on delivery off for `C_Mail.IsCODEnabled` (on otherwise). Both on WoW Forever.

### Fixed

- WoW Forever 1.60.1 70959: Blizzard's professions window and send mail frame work again in tests that load Blizzard's UI from the installed client. They call `C_TradeSkillUI.HasNoReagentCost` and `C_Mail.IsCODEnabled`, new in that build, and failed with "attempt to call a nil value".
- Dev builds with the script monitor: a slow call whose stack the game gives as a secret value no longer breaks the monitor ("attempt to compare field 'stack' (a secret string value)" when a recording stopped). The call is kept, without its stack.

## 0.13.15 (2026-11-14)

### New

- A group member can have a pet: `mock.setPet(pet, { owner = member })` (and `mock.setPet(nil, { owner = member })` to dismiss it). The group's pets have their tokens as in the game, `partypet1` to `partypet4` and `raidpet1` to `raidpet40` (with `playerpet` for your own), so `UnitExists("partypet1")`, the game's secure pet group headers and `RegisterUnitWatch` on a pet button work in tests; `UNIT_PET` fires with the owner's tokens.
- Hovering a unit button (a frame with a `unit` attribute) makes its unit the mouseover unit, as in the game: `UnitExists("mouseover")` and `[@mouseover]` macros now see it after `mock.hover(frame)`.

## 0.13.14 (2026-11-14)

### New

- `mock.player:setStats` takes `specGroups` and `activeSpecGroup`, typed, so a test can switch to the other spec (`ACTIVE_TALENT_GROUP_CHANGED`) without a cast: `mock.player:setStats({ specGroups = 2, activeSpecGroup = 2 })`.
- `chat.sendToGroup(text)` in `wowlua:chat` writes a line in your group's chat: raid chat in a raid, party chat in a party, instance chat in a dungeon finder group. In fights where the game locks addon chat messages, the line waits and goes out once the lock lifts. `chat.groupChannel()` tells you which chat that is.

## 0.13.13 (2026-11-14)

### Changed

- A size you give a frame or texture (`SetWidth`, `SetHeight`, `SetSize`) reads back as the game keeps it, a 32-bit float: `SetWidth(10.1)` then `GetWidth()` answers 10.100000381469727, not 10.1. Code that compares a size it set with `==` now sees what it sees in the game, where that check never matches and can make a layout run again every frame. Compare with a small tolerance instead.

## 0.13.12 (2026-11-13)

### New

- `toBeCloseTo` works on secret numbers, and the new `toBeGreaterThan` and `toBeLessThan` do too: `expect(bar:GetStatusBarTexture():GetWidth()).toBeCloseTo(45)` measures a bar showing a secret value (its size reads back secret, as in the game). Only how the numbers compare comes out; tests still never read a secret's value.

- **Play in VS Code**: the wowlua: UI panel has a *Play* switch. With it on, the mouse and keyboard go to the game as when you play: the mouse hovers frames (their `OnEnter` and tooltips), clicks and drags them, and the wheel scrolls them; keys run their key bindings while you hold them (`W` walks, the arrows turn), and what you type goes into the focused edit box, such as the chat's. Off, a click in the panel is a click, as before.

- **Tagged mobs**: `UnitIsTapDenied` answers true for a mob tagged by a player outside your group, as in the game, so you can test how your nameplates and unit frames grey such mobs. Spawn one tagged with `mock.spawnUnit({ ..., tappedByOther = true })` (also in a world profile's units and `unit:update`), tag it with `unit:tap()` (or `unit:tap(otherPlayer)`), and free it with `unit:untap()`; `UNIT_FACTION` fires for the mob when its tap becomes denied or free again. The first player to hit an untagged mob (`unit:hit`, `unit:swing`, `unit:kill({ by = … })`) tags it. A mob you or your group tagged, a player and your pet are never tap-denied. Before, `UnitIsTapDenied` was always false.

- `secret.showWhen(region, shown[, alpha])` in `wowlua:secret` shows or hides a region by a boolean that may be secret, such as another region's `IsShown()`. `SetShown` refuses a secret from addon code; `showWhen` shows the region and sets its alpha from the secret instead.

### Fixed

- A status bar's fill answers `IsShown()` and `IsVisible()` with a secret while the bar shows a secret value, as in the game, and passing that answer to `SetShown` fails with the game's error, now worded as the game words it when called as a method: "MyAddon/main.lua:12: bad argument #1 to 'SetShown' (Usage: self:SetShown([show]). Secret values are only allowed during untainted execution for this argument.)". Before, the fill answered a plain `true`, so code that copied it to another region broke in game but passed its tests. Use `secret.showWhen` to copy it.
- A status bar showing a secret value, such as another unit's health (`bar:SetValue(UnitHealth("target"))`), makes the size and place of its fill texture secret, as in the game, and of everything anchored to the fill, however many anchors lie between: the incoming heals bar at the health fill's right edge, a texture set over that bar. Their `GetWidth`, `GetHeight`, `GetSize`, `GetRect`, `GetLeft`, `GetRight`, `GetTop`, `GetBottom`, `GetCenter` and `GetPoint` answer secret numbers, `IsAnchoringSecret()` answers true, and comparing such a height (`if h > 0`) fails with the game's "attempt to compare local 'h' (a secret number value, while execution tainted by 'MyAddon')". The bar itself, and frames anchored to the bar rather than its fill, keep plain sizes. Before, wowlua answered plain numbers there, so code that broke in game at login passed its tests. Read the size from the bar or the frame holding the fill instead, or check with `issecretvalue` first.
- Profiles (`wowlua test --profile-out`), dev builds' error messages and the debugger name each class method at its own line. In a class whose constructor came before fields with a default value further down (`clickHooked: boolean = false` among the methods), every method above that field was reported at the field's line.
- Raid target markers work in tests: `SetRaidTarget` puts the marker on the unit (moving it off any other unit, 0 takes it off), `GetRaidTargetIndex` answers it and `RAID_TARGET_UPDATE` fires, so the game's target frame shows the icon. On WoW Forever an addon can no longer mark in combat: as in the game, its `SetRaidTarget` is refused with `ADDON_ACTION_FORBIDDEN` ("SetRaidTarget()") and the test fails, also when the addon's changes taint the game's unit menu. The game's own menu, untouched by addons, still marks in combat.
- The aura buttons of your own aura container (`CreateFrame("AuraContainer", nil, parent, "CustomAuraContainerTemplate")`) are off limits to your addon in combat, as in the game: while `C_Secrets.ShouldAurasBeSecret()` is true, any call on a button, such as `button:SetSize(…)`, fails with "calling 'SetSize' on bad self (Attempt to access forbidden object from code tainted by an AddOn …)" (through `pcall(button.SetSize, button, …)`: "bad argument #1 to '?' (…)"), and `GetParent()` on a frame you put on the button fails the same way. `button:IsForbidden()` still answers false, as in the game. Out of combat, and in `initializeFrame`, the button is yours to use. Before, wowlua let addon code use the buttons in combat, so code that broke in game passed its tests. Set up the button itself inside `initializeFrame`, and keep your own frames on it for changes in combat.
- Nameplates draw at the game's scale. When `NAME_PLATE_UNIT_ADDED` fires, the plate's frame (`C_NamePlate.GetNamePlateForUnit(unit)`) is still at scale 1, as in the game; from the next frame (`mock.nextFrame()` in a test) it draws at UIParent's scale times the game's nameplate settings: `nameplateSelectedScale` for your target, `nameplateMinScale` for a unit farther than `nameplateMinScaleDistance` (`mock.spawnUnit({ distance = 30 })`), `nameplateMaxScale` for a near one. On WoW Forever at a UI scale of 0.64 that is 0.512 far and 0.768 for your target. The plate follows the UI scale, your target, the unit's distance and those settings as they change. Before, wowlua drew plates at scale 1, so lines and sizes laid out for the plate's scale came out at another size than in game.
- A status bar's fill answers `GetWidth`, `GetHeight` and `GetSize` with the part its value fills, as its edges do. Before, it answered 0 while `GetLeft` and `GetRight` gave the filled part.
- An anchor that would make a loop fails as in the game: when the region you anchor to is itself placed by the one you're anchoring, through any number of anchors (`b:SetPoint("TOP", a, "BOTTOM")` and then `a:SetPoint("TOP", b, "BOTTOM")`), `SetPoint` and `SetAllPoints` fail with "Action[SetPoint] failed because[Cannot anchor to a region dependent on it]: attempted from: Button:SetPoint.", and the region keeps its points. Before, wowlua anchored it, so code that broke in game passed its tests.

## 0.13.11 (2026-11-11)

### New

- **Group loot rolls**: start a roll for the group in a test with `mock.startLootRoll({ item = 19019, group = { "Thrall", "Jaina" } })`. `START_LOOT_ROLL` fires and `GetLootRollItemInfo`, `GetLootRollItemLink` and `GetLootRollTimeLeft` answer for the roll, counting down with the clock. `RollOnLoot` chooses as in the game: Need or Greed on a Bind on Pickup item asks first (`CONFIRM_LOOT_ROLL`, the game's popup, `ConfirmLootRoll`), and your choice shows in chat ("You have selected Need for: [item]"). `mock.lootRollChoice(rollID, "Thrall", "greed", 87)` makes another member's choice. When everyone has chosen or the time runs out, the roll ends: the rolls, the winner or "Everyone passed" in chat, `LOOT_ROLLS_COMPLETE`, the loot history (`C_LootHistory`), and the item in your bags if you won. `mock.cancelLootRoll` takes rolls back. The game's own roll frames work with it. WoW Forever has no Disenchant roll. Some details aren't checked against the game yet, such as the exact order of the result's lines.

### Changed

- WoW Forever 1.60.1.70888: its API and data. `PARTY_INVITE_REQUEST` has a new value, `isCrossShard`, after `isNativeRealm`, so a test that fires the event gives it nine values now: `mock.fireEvent("PARTY_INVITE_REQUEST", name, isTank, isHealer, isDamage, isNativeRealm, isCrossShard, allowMultipleRoles, inviterGUID, questSessionActive)`. With the eight of before, wowlua stops the test with "`allowMultipleRoles` is bool, got string".

### Fixed

- A secure button (any protected frame) can't be anchored to a frame that is itself anchored to a font string or a texture, as in the game: `SetPoint` and `SetAllPoints` raise the game's "Action[SetPoint] failed because[Cannot anchor protected frames to regions]" error, however many frames lie between. Before, wowlua only refused a font string or texture as the direct anchor, so such code passed its tests and failed in game. `secure.overlay`'s `show()` now works over such a target: it places the secure button at the target's place on screen instead of anchoring it.

## 0.13.10 (2026-11-11)

### New

- `GetAddOnMemoryUsage("MyAddon")` measures your addon's own memory after `UpdateAddOnMemoryUsage()`, as in the game: what its code made that is still alive, the frames and tables the game's functions made for it included. Before, it answered the whole emulated client's. `collectgarbage("count")` stays the whole client's.
- Profiles show what the game's own functions cost: `CreateFrame`, `SetPoint`, `SetText`, textures, aura queries and every other call get an estimated cost in instructions' worth, shown as "native cost (estimated)", so building frames no longer looks free. The weights are estimates, not measured in the game.
- `wowlua test --profile-out` also writes a small summary of every game frame (`….frames.json`): instructions, the native estimate, memory allocated, garbage collections, events fired, the costliest functions, your addon's part, the frames each test ran and your addon's memory at the end. It covers every frame, so a minute of play fits.
- **Perf scenarios**: a test file with `config({ perf = true })` is a perf scenario. `wowlua test` leaves it out, and `wowlua perf run` plays it and measures each of its tests per frame: your addon's instructions, the game's functions' estimated cost and the memory it allocates (mean, 95th percentile, worst frame), garbage collections, and each addon's memory afterwards. `wowlua perf baseline` writes the numbers to `tests/perf-baseline.json`; `wowlua perf run` compares against it and fails when a measure got more than 2% worse (`--threshold`). The numbers are the same on every machine and run.
- `wowlua test --profile-frames <n>` sets how many of the newest frames keep their call trees in the speedscope file (600 by default); `0` keeps the file small.
- Recordings always name their worst calls: besides the newest 200 slow calls, the dev window and `wowlua prof report` keep each recording's 100 slowest (at most 3 per function, so one function that is slow hundreds of times can't push out the rest) and every slow call summed per function and per root, with when the slowest happened. Each second of the frame time chart names its worst call, and the report numbers the worst seconds on the chart. Exports also got smaller: each stack is saved once. Recordings exported by older versions still open.
- **Beast Training**: as in WoW Forever, the hunter's Beast Training is a spell. Give its list with `mock.defineBeastTraining({ services = { … } })`, then cast it (`mock.player:useSpell(5149)`) with a pet out: the game's trainer window opens for your pet and `C_Trainer.GetTrainerType()` answers `Enum.TrainerType.Pet`. The services cost your pet's training points (`mock.setPet(wolf, { trainingPoints = 10 })`, `C_PetInfo.GetPetTrainingPoints()`, `UNIT_PET_TRAINING_POINTS`) and need your pet's level. As in the game, your addon's `BuyTrainerService` is forbidden there; a secure click on the game's Train button teaches the pet: the ability shows up in the pet's spellbook and `C_SpellBook.IsSpellKnown(id, Enum.SpellBookSpellBank.Pet)` is true for it. Dismissing the pet closes the trainer. The details of the list and the events are not yet checked against the game.

### Fixed

- Unit frames follow the game's click bindings (`C_ClickBindings`), as in the game: by default only a plain Left click targets and a plain Right click opens the menu, so on a frame with `*type1 = target`, Shift-Left or Alt-Left does nothing, and so does a click whose spell is for friends only (`ctrl-helpbutton1` without a `ctrl-type1`). `C_ClickBindings.SetProfileByInfo` moves them (Target on Shift-Left targets with Shift-Left), `GetProfileInfo` reads them and `ResetCurrentProfile` puts them back. `MakeModifiers()` answers the keys held in a test (`mock.setModifiers`: Shift 3, Ctrl 12, Alt 48, Cmd 192) and `GetStringFromModifiers` names them. Before, the click bindings were stubs and such clicks went through in wowlua but not in the game.
- A mount, a battle pet or a toy can be dragged onto an action bar, as in the game: `C_MountJournal.Pickup(index)` puts the journal's displayed mount on the cursor (`GetCursorInfo()` answers `"mount"` and its mount ID), `C_PetJournal.PickupPet(guid)` the pet (`"battlepet"` and its GUID), and `C_ToyBox.PickupToyBoxItem(itemID)` a toy you have (a plain `"item"` with its ID and link). Placed on a slot (`PlaceAction`, or `mock.dragTo` onto an action button), `GetActionInfo(slot)` answers `"summonmount"` with the mount ID, `"summonpet"` with the GUID, or `"item"` for the toy, and `GetActionTexture` their icons. Before, the three pickups did nothing. Using such a slot doesn't summon anything yet.
- Cmd (the Mac's Meta key) is a modifier, as in the game: hold it in a test with `mock.setModifiers({ meta = true })`. `IsMetaKeyDown()` and `IsModifierKeyDown()` answer true, the macro conditions `[mod:meta]` and `[mod]` match (also in secure snippets), and a key pressed with Cmd held runs its `META-` binding (`mock.pressKey`). Before, Cmd could not be held and `IsMetaKeyDown()` was always false.
- On the Mac, a Cmd+Left click is a right click, as in the game while Options › Mac › "Use Command + Left Click as Right Click" is on (the default): `mock.click(frame)` with `mock.setModifiers({ meta = true })` arrives as `RightButton`, and Cmd isn't held during it. Turn it off in a test with `C_CVar.SetCVar("MacUseCommandLeftClickAsRightClick", "0")` to click with Cmd+Left. Tests on Windows (`test.platform = "windows"`) click as given.
- Animations follow the clock: time passed with `mock.advanceTime` plays them on (they finish at the next frame), `GetProgress()` and `GetElapsed()` read where they are now, and a `wowlua screenshot` draws them there, so a window's fade-in no longer looks missing after a test waited with `mock.advanceTime`. Time before an animation's `Play` and while it is paused doesn't count.
- `Button:Click()` on a disabled button does nothing, as in the game: no `OnClick`, so a secure button's `click` action on a disabled button does nothing either. `Click(button, isDown)` passes `isDown` on, and a button's `Click()` inside its own click does nothing. A `CLICK` key binding on a disabled button does nothing too.
- `SelectTrainerService` sends `TRAINER_DESCRIPTION_UPDATE` when the choice changes, so Blizzard's trainer window follows a choice your addon makes. An index past the list clears the choice, and a trainer's list comes with its first available service already chosen, as the game's trainers showed.
- `C_SpellBook.IsSpellKnown(id, Enum.SpellBookSpellBank.Pet)` is true for every spell in your pet's spellbook (`mock.setPet`'s `spells`), not only for spells a test defined as known.
- Text in your addon's own fonts (a `.ttf` in its folder) is measured with that font, as in the game: `GetStringWidth`, wrapping and truncation match the game, and screenshots draw its words without gaps inside them ("SILVE RMANE", "M ana"). Before, such text was measured as Friz Quadrata. This works without `--game-data` too.
- A font string with no width of its own (one anchor, no `SetWidth`) keeps each line whole, as in the game. Before, a label could break before its last character ("Health" over ":").
- In the 3D world (`--world`), `mock.moveTo` with a map position puts the player on the highest floor there, so Stormwind's streets work: before, the player stood on the ground under the city and the screenshot showed the city's underside. Give `world = { y, x, z }` to stand somewhere lower, such as inside a building.
- A frame whose level you set to a new one (`SetFrameLevel`) is drawn above the frames already at that level, as in the game, and setting it back within the same frame changes nothing. A tab's label now shows over a selection marker made at that level before the tab's level was set.
- `wowlua prof report` and `wowlua profile snapshot` find your exported recordings and snapshot where WoW saves them: in your addon's own SavedVariables file (`SavedVariables/<YourAddon>.lua`), also per character. Before, they only looked for a `WowluaDevDB_<YourAddon>.lua` that WoW never writes, and said nothing was exported. When there really is nothing, the message now says to choose **Mark for export** before `/reload` or logging out.
- Walking away from an open mailbox closes it, as in the game: past 5 yards (`unit:setDistance`, or the player moving away) the mail ends with `SECURE_TRANSFER_CANCEL` and `PLAYER_INTERACTION_MANAGER_FRAME_HIDE`, and `C_PlayerInteractionManager.IsInteractingWithNpcOfType(17)` turns false. There is no `MAIL_CLOSED`, as in the game.
- A frame anchored to a panel whose `OnSizeChanged` resizes the panel is lost as in the game also when nothing asks for its place before the frame ends, and when the panel was built hidden and shown later; before, wowlua placed it.
- `IsRectValid()` answers true once a frame has been laid out (its size or place asked for, or the next frame), not always false.
- `GetPoint(i)` lists a frame's points in the game's order (`TOPLEFT` first), not the order they were set in.
- `EditBox:Insert` tells `OnTextChanged` with `userInput` true, as the game does, and `HighlightText(start, end)` with the end before the start selects to the text's end.
- A button's `ClearNormalTexture` (and the other states') leaves the texture shown, and `ClearModel` makes `GetModelFileID` answer nil, as in the game.
- A frame given `OnMouseUp`, `OnMouseDown`, `OnEnter` or `OnLeave`, or `EnableMouse(true)`, also answers true to `IsMouseClickEnabled` and `IsMouseMotionEnabled`.
- A button's `SetNormalFontObject`, `SetHighlightFontObject` and `SetDisabledFontObject` refuse an unknown font name with the game's message.
- `GetBindingText("SHIFT", 1)` gives `s` and `GetBindingText("META")` gives `CMD` on a Mac: a modifier key alone is named as the game names it.
- `C_AddOns.GetAddOnInfo` answers a load-on-demand addon as not loadable with `"DEMAND_LOADED"`, also after it is loaded.
- The PvP ranks 11 to 13 need the reputation the game says (16600, 19100, 21750), and ranks 2 to 6 have their "Rank N Rewards".
- `C_MountJournal.GetMountInfoByID(6)` answers the Brown Horse, not collected.
- A heal prediction calculator's incoming heals overflow 1.05 by default, as in the game, so `GetMaximumIncomingHeals` matches the game's.
- `C_AuraContainerUtil.ProcessAuraTooltipBackdropOptions` keeps a `backdropInfo` you give as you gave it.
- `GetTextureFilePath()` answers an atlas's file ID, and nil for an addon's texture that isn't there.
- `C_UIColor.GetColors()` gives `COMPACT_UNIT_FRAME_FRIENDLY_HEALTH_COLOR` an alpha of 1 on camelot, as the game does.
- A texture path ending in `.jpg` finds the game's `.blp` file, as `.tga` and `.png` already did.

## 0.13.9 (2026-11-09)

### New

- **Arena opponents**: `mock.setArenaOpponent(slot, unit)` puts a unit on `arena1` to `arena5` and fires `ARENA_OPPONENT_UPDATE` (`"seen"`, `"unseen"` with `nil`, `"cleared"` from `mock.clearArenaOpponents()` or leaving the instance); `mock.prepareArena(specs)` sets the opponents' specializations for `GetArenaOpponentSpec` and fires `ARENA_PREP_OPPONENT_SPECIALIZATIONS`. `GetNumArenaOpponents` counts them, and unit events such as `UNIT_HEALTH` fire for the `arenaN` tokens.
- **The pet's spellbook**: `mock.setPet(pet, { spells = { … }, icon = … })` gives the pet its spells. `C_SpellBook.HasPetSpells` counts them, the spellbook functions read them in the pet's bank (`GetSpellBookItemInfo(i, Enum.SpellBookSpellBank.Pet)` and the others), Blizzard's spellbook switches their autocast (on the pet bar too; an addon calling `ToggleSpellBookItemAutoCast` or `SetSpellBookItemAutoCastEnabled` gets ADDON_ACTION_FORBIDDEN, as in the game, so right-click the game's pet bar button instead: `/click PetActionButton4 RightButton` works in combat too), `PickupSpellBookItem(i, Enum.SpellBookSpellBank.Pet)` picks up the pet's spell instead of yours, and `GetPetIcon` answers the pet's icon. `PetHasSpellbook` and `GetPetIcon` are now typed.
- **`wowlua mcp` in any addon**: registered once (`claude mcp add --scope user wowlua -- wowlua mcp`), it works in an addon that has no `wowlua.json`, with no setup: the addon is adopted in memory as `wowlua init` would, its files staying where they are and nothing written in its folder. Sessions run it over Blizzard's UI with the libraries in its `libs/` folder, and its builds go to `~/.wowlua/adopted/`.
- World profiles accept `renown`, a map of faction IDs to numeric renown levels, applied before the addon loads.
- **More for AI agents in `wowlua mcp`**: an agent can now check, format, build and test your package (`check`, `fmt`, `build`, and `test` with the failures' messages and lines, and coverage on request), see which frame is at a point (`pick`) and everything about one frame (`inspect`: anchors, scripts, events, the line that made it), list the world's units (`units`), log the game events (`events`), change the screen size (`set_screen`), save the running world as a world profile (`save_world`) and list the breakpoints with their hits (`breakpoints`). A stop at an error, a blocked action or taint now tells its details.
- An agent can read wowlua's docs and the standard library's reference through `wowlua mcp` (`wowlua_docs`, `wowlua_reference`): the docs and modules of exactly the wowlua it runs, with no web access needed.
- `test.blizzard-ui` reads Blizzard's UI code and global strings from your WoW installation when the flavor's game is installed, so tests run against exactly your client's UI. Without the game (in CI) it still downloads them; `WOWLUA_UI_FROM=upstream` downloads them anyway.
- **The game's Graphics settings**: setting a Graphics option's level (Shadow Quality, View Distance, …) or the overall quality sets the settings it stands for, as the game does, and a session starts with them as the game's defaults fill them in.
- **Zooming in on a character**: with `--world`, a character the camera comes very close to fades, and is gone with the camera inside it, instead of showing its insides.
- **Shadows in the 3D world**: with `--world`, the sun (the moon at night) casts the shadows of characters, buildings, trees and hills, as far and as sharp as the game's Shadow Quality says. At its lowest, every character and creature has the game's round shadow under its feet, and on the Classic clients the ground shows its trees' and buildings' shadows from your installation's terrain.
- **Ambient occlusion and bounce light in the 3D world**: with `--world`, creases, corners and the feet of walls and trees darken as the game's SSAO setting says (`SSAO` and its `assao…` values), and surfaces take the sky's light from above and the ground's from below as `giQuality` says.
- **WoW Forever's water**: with `--world`, the camelot flavor's rivers and lakes ripple, reflect the sky, glint in the sun, show their bed in the shallows and foam along their shores, close to the game's own water.
- **Spells in the 3D world**: with `--world`, spells look as in the game. A caster's hands glow while it casts, a Fireball flies to its target and bursts on it, and auras show their glow on the unit while they are up, for the spells your tests cast (`unit:castSpell`) and apply (`unit:applyAura`).
- With `--world`, rain, snow and sand no longer fall inside buildings, and shadows cost less to draw.
- **A far horizon in the 3D world**: with `--world`, distant hills show past the view distance, as far as the game's horizon setting says (`horizonClip`).
- **Sharper ground in the 3D world**: with `--world`, textures stay sharp at a distance as the game's texture filtering setting says (`textureFilteringMode`), and the ground shines in the sun where its textures say (`specular`).
- **Smoother edges in the 3D world**: with `--world`, edges are smoothed as the game's Anti-Aliasing settings say: its image-based smoothing (`ffxAntiAliasingMode`, on by default) and multisampling (`MSAAQuality`).
- **Weather**: `mock.setWeather("rain", 0.5)` and a world profile's `"weather"` make it rain, snow or blow sand. `C_Weather.GetCurrentWeather` answers it, and with `--world` it falls around you while the sky turns stormy, as the game's does. A saved world profile keeps the weather and the time of day.
- **Ground clutter in the 3D world**: with `--world`, the ground grows its grass, flowers and stones from your installation's terrain, as far and as dense as the game's settings say (`groundEffectDist`, `groundEffectDensity`).
- **Moving props in the 3D world**: with `--world`, the props near you that move in the game (banners, lanterns, mills, birds, fountains, flowing textures) play their animations, each in its own rhythm, and the props and units show their particles: flames, smoke, sparkles.
- **Water in the 3D world**: with `--world`, lakes, rivers, the sea and lava are drawn with their animated surfaces, the ground and units under the water showing through.
- **Daylight in the 3D world**: with `--world`, the sky with its clouds and stars, sunlight, ambient light and fog come from your installation's light tables for the place and the realm's time of day, each game version its own. A session starts at 12:00; `mock.setTimeOfDay(hour, minute)` and a world profile's `"time": "21:30"` set the time, which `GetGameTime` now answers instead of always 12:00.
- The Classic flavors' engine knows the game's colors (`C_UIColor.GetColors`, `NORMAL_FONT_COLOR` and the others Blizzard's code makes from them) and the enums and `LE_*` constants their clients define, so much more of Blizzard's UI loads on vanilla, tbc and mists. There, `GetMaxPlayerLevel` and `GetMaxLevelForPlayerExpansion` answer the flavor's max level (60, 70 and 90).

### Changed

- `frame:Raise()` no longer changes the frame's level, and clicking a top-level frame no longer brings it to the front, as in the game.
- The camelot, vanilla, tbc and mists API declarations come from the games' current clients (WoW Forever 1.60.1.70862, Classic Era 1.15.9.70576, Anniversary 2.5.6.70577, Mists Classic 5.5.4.70631), with their global strings. A Classic flavor now declares only the UI globals its own game loads, not those of the other Classic games.
- WoW Forever 1.60.1.70862: `C_BattleNet.GetDefaultTitleWhisperTarget` is declared, and `BNGetDisplayName`'s result may be nil, so check it before using it as a string.

### Fixed

- A scroll frame's `GetVerticalScrollRange()` and `GetHorizontalScrollRange()` are secret values while something in its scroll child shows a text set from a secret, such as Blizzard's character stats in combat, as in the game: `math.max(0, scroll:GetVerticalScrollRange())` now fails in your tests as it did for SuuUI in the game ("attempt to perform numeric conversion on a secret number value"). The scroll frame's and its child's sizes and its scroll stay plain numbers. Check the range with `issecretvalue` before doing math with it.
- Frames are laid out as in the game: `OnSizeChanged` runs when a frame's place is asked for (`GetLeft`, `GetSize`, …) and otherwise before the next frame, no longer always a frame later. A frame anchored to one whose `OnSizeChanged` resizes the frame it hangs on (a panel that fits its height to its body) gets no place if it is laid out then for the first time: `GetLeft` answers nil and it is not drawn until you anchor it again, as SuuUI's keybind mode's Done button did in the game, so your tests catch it now. Let the body's script fit the panel a frame later (`C_Timer.After(0, fit)`), or anchor the frame again once the panel has its size.
- The world map's quest details on WoW Forever show every reward: the rewards box is tall enough for its XP, money and items, as in the game. Before, it came out too short and the Abandon, Share and Track buttons covered the reward row. A font string that your XML leaves without anchors is now placed by its first `SetPoint` alone, as Blizzard's code expects, instead of also keeping its parent's bottom right corner.
- A test's UI scale (`config({ screen = { uiScale = 0.8 } })`, the manifest's `test.screen.uiScale`, a world profile's `screen`) and `start_session`'s now take effect on camelot: UIParent always came out at the fresh character's recorded 0.66. A world profile's own `uiScale` CVar applies only when the screen asks for no UI scale.
- A secure button's macro runs its lines, as in the game: `type = "macro"` with `macrotext` (or `macro`, a saved macro) runs `/click PetActionButton4 RightButton`, `/cast` and the game's other slash commands, in combat too. Before, it did nothing. An addon calling `C_Macro.RunMacroText` itself gets ADDON_ACTION_FORBIDDEN.
- `GetCurrentKeyBoardFocus()` may return nil, as it does while nothing has the keyboard's focus: `expect(GetCurrentKeyBoardFocus()).toBe(nil)` compiles.
- On case-sensitive file systems, Blizzard's barber shop functions (`ShowBarberShopFrame`, `HideBarberShopFrame`, `BarberShopFrame_LoadUI`) exist as in the game: wowlua now finds a Blizzard addon's TOC whatever the case of its name, as Windows does.
- The LibStub that `mock.provideLibrary` sets up has a minor version, so a real LibStub loaded after it upgrades it instead of failing with "attempt to compare nil with number".
- `wowlua mcp` started in a folder without an addon no longer quits (which agents' clients show only as a closed connection); its tools say why there is nothing to run.
- An asset under `libs/`, such as a library's textures, no longer fails the build with E4311 when no dependency writes the same file.
- A texture with several masks (`AddMaskTexture`) shows wherever any of them shows it in screenshots, as in the game, not only where its first does. A texture takes three masks, as in the game: a fourth `AddMaskTexture` is an error, with the game's message.
- Regions made or set on a draw layer named in lowercase (`CreateTexture(nil, "background")`) are drawn on that layer, not all on `ARTWORK`, and `GetDrawLayer` answers the name in capitals.
- A top-level frame (`SetToplevel(true)`) is drawn above the rest of its strata when it is shown, its frame level unchanged, as in the game: SuuUI's bags open in front of its damage meter with their slots in front of their background.
- A scroll frame's scroll child moves with its scroll (`SetVerticalScroll`, `SetHorizontalScroll`): its rows scroll on the screen, not only its scroll bar, as SuuUI's settings window's did.
- The mouse wheel reaches a frame that takes only the wheel (`EnableMouseWheel`, an `OnMouseWheel` script) over a frame that takes the mouse: SuuUI's settings navigation scrolls again in wowlua Studio's game, instead of the camera zooming.
- The mouse wheel reaches the topmost frame under the mouse that takes the wheel even when a frame that takes only the mouse is above it, as in the game; before, the camera zoomed.
- On camelot, the races' racial spells follow WoW Forever 70707 with the server's changes: the Orcs' Command (was Savage), the Dwarves' Artisan's Precision (was Earth Fury). Once the game has reached its login screen, the 3D world, talents, spells and atlases read from your installation follow the server's changes too.
- With WoW Forever's latest update (1.60.1.70707) installed, `test.blizzard-ui` loads Blizzard's UI again, and spell descriptions read from your installation show their durations again.
- Blizzard's global strings read from your installation have their line breaks, trailing spaces and backslashes: chat lines read "says: ", not `says:\32`.
- `wowlua publish` with a missing or wrong token now shows the registry's reason on Windows, not a connection error.
- Aura containers (`CustomAuraContainerTemplate`, `aura.container`) on WoW Forever show only the auras the unit has: every one of their buttons showed, empty, so a player without debuffs looked as if they had Magic, Curse, Poison and Disease debuffs.
- `GetNumRegions()` counts a frame's current regions, including hidden regions, rather than returning a fresh frame's recorded count.
- `DisableDrawLayer` and `EnableDrawLayer` hide and restore a frame's draw layers without changing its regions' shown state or its child frames' layers.
- Clearing texture artwork with file ID `0` no longer draws missing-texture placeholders.
- `ClearNormalTexture` and a button's other `Clear…Texture` methods empty and hide the texture but leave it the button's, so `GetNormalTexture` still answers it afterwards: Blizzard's professions UI on WoW Forever loads again without an error.
- A frame's `OnUpdate` follows `SetOnUpdateMode`: `Enum.OnUpdateMode.Disabled` stops it, `RunWhenVisibleOnce` and `RunOnce` run it once, and `RunOnce` and `RunAlways` run it while the frame is hidden too. Before, every shown frame's `OnUpdate` ran each frame, whatever its mode.
- An aura filter with a negated category, such as `HARMFUL|!CROWD_CONTROL`, no longer matches every aura, so rows split by a category and its negation show each aura once. `unit:applyAura` takes `crowdControl`, `raidInCombat`, `important`, `bigDefensive` and `externalDefensive` to put an aura in those filters, and `DISPELLABLE` finds auras with a dispel type.
- A texture tiled with `SetHorizTile(true)` or `SetVertTile(true)` is drawn as in the game: set with `SetTexture(file, "REPEAT", "REPEAT")` its image repeats at its own size across the texture, and without `"REPEAT"` the image shows once and its edge pixels stretch over the rest. Before, the image was stretched once over the whole texture. This holds for a status bar's fill texture too.

## 0.13.8 (2026-11-01)

### New

- **Units have places**: a unit's `world = { y, x, z }` and `facing` in `mock.spawnUnit`, `unit:update` and world profiles. When your character has a place, a unit's distance follows the two places: a unit given only a distance stands that far in front of you, `mock.moveTo` and a unit's new `world` change the distances your range checks see (`CheckInteractDistance`, `UnitInRange`, spell ranges), and `unit:setDistance` moves the unit. `UnitPosition` answers a unit's height too.
- **Your character moves**: the game's movement functions the key bindings call (`MoveForwardStart`, `TurnLeftStart`, `ToggleRun`, `ToggleAutoRun`, …) move and turn your character each frame at the game's speeds, telling `PLAYER_STARTED_MOVING` and `PLAYER_STOPPED_MOVING`; the units' distances follow. A debug session can hold a key down and let it go (`wowlua/input`'s `keyDown` and `keyUp`).
- A debug session can turn the 3D world on and off while it runs (`wowlua/showWorld`), and its input turns the camera and your character with the mouse (`look`), zooms (`zoom`) and targets the unit you click in the world (`clickWorld`); `wowlua/worldPoint` tells the place of the world under a point of the screen.
- **Units as NPCs**: a world profile's unit can be a vendor (its items, prices, limited counts, repairs), a class trainer, have gossip, or be a banker, mailbox, auctioneer or flight master; `attack`, `threat` and `loot` set how it fights and what it drops. Talking to a vendor opens its window directly, as in the game (`mock.defineVendor`), and in a debug session a right-click on a unit in the world talks to it.
- **Units in the 3D world**: with `--world`, your character and the units stand in the world as their models, walking, running or lying dead; a unit shows its data's `displayID` (or `npcID`'s creature).
- **Trees and props in the 3D world**: with `--world`, the zone's trees, rocks, fences and props stand where the game places them, outside and in the buildings.
- With `--world`, your character's model moves as it goes: it runs turned toward a strafe, walks backwards, and shuffles as it turns in place. While the right mouse button is held over the world, the turn keys strafe, as in the game.
- **Playing in a debug session**: the mouse and keyboard work as in the game at once (`wowlua/input`'s `mouseMove`, `mouseDown`, `mouseUp`, `wheel` and `text`): frames under the mouse are hovered, clicked, dragged and scrolled; over the world, the unit under the mouse is moused over (`mouseover`, its tooltip), clicked to target, right-clicked to talk to, a drag turns the camera and the wheel zooms; text goes into the focused edit box, with Backspace and Delete.
- Edit boxes, sliders and the other kinds of widgets the game lets take the mouse do so without `EnableMouse`, as in the game; before, only buttons did.
- **Names over units**: with `--world`, a unit's name floats over it in its reaction's color, an NPC's title under it (a profile unit's `"title"`), as the game's name settings say (`UnitNameInteractiveNPC`, `UnitNameHostleNPC`, …). Units get their nameplates from the game's nameplate settings (`nameplateShowEnemies`, `nameplateShowFriendlyNpcs`, `nameplateShowFriendlyPlayers`), and a unit with a nameplate shows no name.
- **A test world in Northshire**: the world profile `northshire` comes with wowlua (WoW Forever). Name it with `config({ profile = "northshire" })` or `test.profile`, and your character starts at Northshire's start among test NPCs: vendors of gear with the game's own items and stats, repairs, a trainer of each class, a banker, an auctioneer, a postmaster, a flight master, gossip, and things to fight.
- **Solid trees and props**: with `--world`, the zone's fences, posts, crates, trees and the props in buildings stop your character and the units, hold them up and block line of sight, by each model's own collision shape. Your character and the units are as wide as their models: you stop with your shoulder at a wall.
- **Solid buildings**: with `--world`, your character and the units stand on buildings' floors and are stopped by their walls, the camera stays in front of walls, and a spell at a target behind a wall or a hill is refused ("Target not in line of sight").
- **Buildings in the 3D world**: with `--world`, the zone's buildings (the abbey, inns, towers) stand on the terrain where the game places them.
- **The 3D world's terrain**: `wowlua screenshot --world` draws the zone's terrain from your WoW installation behind the UI, as far as the game's view distance reaches, and `wowlua test --world` stands your character and the units on its ground. Off by default.
- **The camera**: `CameraZoomIn`, `CameraZoomOut`, the `MoveView…` functions, `FlipCameraYaw` and the saved views move a camera behind your character, from the client's camera settings; `GetCameraZoom` tells its distance.
- **Nameplates follow their units**: a unit's nameplate shows while the camera sees it within 45 yards, sits where the unit is and moves with it (`NAME_PLATE_UNIT_ADDED` and `NAME_PLATE_UNIT_REMOVED` as it comes and goes).
- **Ranges and facing**: the action bars' hotkeys turn red as the target walks out of a spell's range, and a spell pressed out of range ("Out of range.") or, for one that needs it, at a target behind you is refused, as in the game.
- **Units act**: a unit's `actions` in a world profile or `mock.spawnUnit` make it attack you while in reach, cast a spell every few seconds or turn to you when you come near (`{ at = 0, ["do"] = "attack", damage = 50 }`, `{ every = 8, ["do"] = "cast", spell = 133 }`, `{ within = 10, ["do"] = "face" }`).
- **Units walk**: `unit:patrol(path)`, `unit:follow()`, `unit:approach()`, `unit:flee()`, `unit:moveTo(place)` and `unit:stop()`, or a unit's `movement` in a world profile, make it walk on its own, its distance to you following.
- A debug session tells what the game's chat windows show (`wowlua/chatLines`: each line's text and colour, your addon's prints too) and sends a chat message as the player would type it (`wowlua/input` with `chat`: your addons get its `CHAT_MSG_SAY`, `CHAT_MSG_PARTY`, …), for wowlua Studio's chat tab.
- **The game's graphics settings**: a debug session runs as fast as `maxFPS` lets it (`maxFPSBk` while wowlua Studio is in the background) and, with `vsync` on, at most the display's rate (your monitor's own in wowlua Studio), and `GetFramerate` answers the frames a second it really runs at. With `--world`, the 3D world is drawn at the render scale (`RenderScale`, 0.33 to 2) and stretched to the screen, the UI sharp over it.
- A debug session's `units` tell whether you can see each unit (`sight`) and where it faces (`facing`), and its scene tells which items stand over units (nameplates, names), for views of the world from other cameras.

### Changed

- **A faster 3D world**: frames with many units, names and nameplates draw many times faster (Northshire among its test NPCs: 50 ms to about 2 ms a frame), the units' models are posed on the graphics card, and a debug session's frames take far less time with a large UI: hidden frames cost nothing each frame, and what didn't change since the last frame isn't laid out again (SuuUI with Blizzard's UI: 13 ms to 1.2 ms a frame).
- In a debug session, each frame moves time as far as it really took: your character runs at its speed however fast the frames come. Before, every frame counted 1/60 s, so a slow frame rate slowed the game down.

### Fixed

- A debug session in real time keeps to the game's frame limit: at `maxFPS` 120 it runs at 120 frames a second, not about 110.
- A creature the client's cache knows from a newer client now shows its model (its displays were missed).
- A world profile's units' `npcId` was ignored; it now names the creature, as `npcID` does in a test.
- `GetRealmName` and `GetNormalizedRealmName` always gave `Realm` in a test; they now give your character's realm from the world profile or `mock.setPlayer`, as `UnitFullName` and chat already did (`GetNormalizedRealmName` without spaces and hyphens).

## 0.13.7 (2026-10-30)

### New

- **World profiles from the game**: `/wl snapshot` records your character's world in a dev build (gear, bags, action bars, auras, target, settings), and `wowlua profile snapshot <name>` writes it as `tests/profiles/<name>.json`, without your character's name and realm.
- A world profile's `trained` lists the spells your character has trained, by ID: they are known in the test (`IsSpellKnown`, `IsPlayerSpell`), and `/wl snapshot` records your spellbook into it. `mock.player:learn` and `mock.player:unlearn` change them in a test. A profile's `spells` is only for changing a spell's data now.
- `unit:update(data)` changes a unit's data in place, any field `mock.spawnUnit` takes: its level, name, reaction, class, health, distance and so on. The unit stays the same unit, and each change fires the event the game fires for it (`UNIT_LEVEL`, `UNIT_FACTION`, `UNIT_NAME_UPDATE`, …).
- Completion offers the functions, classes, values and enums your other files export, and adds their `import` when you pick one.
- Editors can choose when the language server checks (while typing, when you pause, on save), which build profile its diagnostics follow, and how many threads it uses, in its initialization options or `workspace/didChangeConfiguration`.
- Each flavor has its max level (WoW Forever 60, Classic Era 60, TBC Anniversary 70, Retail 90): a world profile's character above the max level of your flavors is E4401, and `GetMaxLevelForLatestExpansion` answers it in tests.
- A world profile's unit can have `"level": -1`, a boss's "??" level: `UnitLevel` answers -1.
- The world profile schema describes `position.world` (`{ y, x, z, instanceID }`, where `UnitPosition` places your character) and the fields of `channels` (`joined` channels, `groupChannels`, `regionalService`), so editors complete them.
- `addon.toc-extra` documents the TOC directives you can add there (`AddonCompartmentFunc`, `AllowLoadGameType`, …) in its schema and the manifest reference.
- A function breakpoint can name where a function is defined: `src/Threat.wowlua:560` stops in every call of the function defined on that line, local functions too.
- `mock.setHardcore(true)` makes the test's realm a hardcore realm on `vanilla` (Classic Era): `C_GameRules.IsHardcoreActive()` answers true.
- **Every power of a class**: in tests a unit has all the powers its class has, not just one. A druid has mana, rage, energy and combo points, a rogue energy and combo points, a death knight runic power and runes, a monk energy, mana and chi. `UnitPower(unit, Enum.PowerType.ComboPoints)` and `UnitPowerMax` answer each one; without a type they answer the power the unit shows, as before.
- `mock.spawnUnit`, `mock.setPlayer`, `unit:update` and a world profile's units take `powers`, by token: `powers = { RAGE = { current = 30 }, COMBO_POINTS = { current = 2, max = 5 } }`. A changed power fires `UNIT_POWER_UPDATE` and `UNIT_MAXPOWER` with its token, and `unit:setPower(n, { powerType = "COMBO_POINTS" })` sets any of them. A key that isn't a power token is E4401 in a profile.
- Each flavor lists its classes with their powers and its races, so wowlua and wowlua Studio show the same ones (WoW Forever's nine classes and its races, the Skyborne among them; MoP Classic's Death Knights, Monks and Pandaren; Retail's thirteen classes).
- **Racial spells**: your character knows its race's racial spells in tests without listing them (`IsPlayerSpell`, `C_SpellBook.IsSpellKnown`), taken from the game's own data for WoW Forever, Classic Era, TBC Anniversary and MoP Classic, by class where they differ (an Undead's Touch of the Grave). WoW Forever's Skyborne know Walk on Air, Elemental Insight and Wind Blessed, plus Read Leyline as the Alliance's High Order Skyborne or Skysight as the Horde's Windshaper Skyborne.
- A world profile's character can only be a race and class the game pairs in your flavors (the game's own data): a Classic Era Orc priest or an Alliance Skyborne shaman is E4401. The flavor table lists each race's classes, so wowlua Studio offers only those.
- Each race in the flavor table has its faction (Alliance, Horde, or either for the Pandaren, Dracthyr, Earthen, Haranir and Skyborne), so wowlua Studio offers a faction choice only where the player picks one.

### Changed

- `test.screen.uiScale` and a world profile's `screen.uiScale` take the game's UI Scale slider's values, 0.65 to 1.15 in steps of 0.01: another value is E4002 in `wowlua.json` and E4401 in a profile.
- Coverage minimums in `test.coverage` are percentages from 0 to 100, and `stdlib.log.history-size` is at least 1: other values are E4002 (a history size of 0 made every log call fail).
- wowlua's flavors are camelot (WoW Forever), standard (Retail), vanilla (Classic Era), tbc (TBC Anniversary) and mists (MoP Classic). camelot is supported everywhere: tests, the emulated client and the debugger run it. The others are coming soon: wowlua checks and builds them, but doesn't run them yet.
- `mists` stays a flavor, now named MoP Classic: it is coming soon like Retail, Classic Era and TBC Anniversary, and a world profile's character on it goes up to level 90.
- `cata` and `wrath` (and the alias `titan`) are no flavors anymore: a `wowlua.json` naming one gets E4004. `wowlua init` reads no `_Cata` or `_Wrath` TOC, and a packager project's `--@version-wrath@`, `--@version-titan@` and `--@version-cata@` blocks are left out of every build.
- Watches and hovers in the debugger only read: they set nothing and call only functions that change nothing (the Lua library's, like `string.format`, and the game's queries, like `UnitHealth` or `frame:GetWidth()`). Anything else says so instead of running; the debug console still runs any code.
- A unit with a class shows its class's power unless you give `powerType`: a spawned warrior shows rage and a rogue energy (mana before), each at its default (rage 0 of 100, energy 100 of 100, combo points 0 of 5). Changing a unit's class with `unit:update` gives it the new class's powers and fires `UNIT_DISPLAYPOWER`.
- Mana starts full: a character's mana is its class's base mana for its level in the game's data (a level 1 mage 100, a priest 110 on WoW Forever), and a unit without one has 100 of 100 instead of 0 of 100.
- `UnitHasPowerType` is true for any power the unit has, and an item's mana only changes the mana of a character that has it.
- A character's or unit's faction follows its race: `UnitFactionGroup` of an Orc is "Horde" even if `faction` says otherwise, and a world profile giving a race another faction is E4401. `faction` is for races of either faction (a Skyborne's `UnitRace` then answers High Order Skyborne or Windshaper Skyborne) and for creatures. A player given only `faction = "Horde"` is an Orc instead of a Human.
- `wowlua test --profile-out` and the MCP server's `profile_stop` keep the whole profile in the speedscope file: each function's calls, the events and scripts, and the call trees of the last 600 game frames. speedscope still opens it.

### Fixed

- A world profile's unit with `"nameplate": true` no longer stops Blizzard's nameplates with an error (`bad argument #2 to 'SetSize'`): its nameplate appears once your character enters the world, as in the game.
- camelot's client is found in `_forever_`, where WoW Forever installs it: `wowlua install`, `wowlua dev`, the game's art in screenshots and the game data read from the client work with it again (`_classic_beta_` still works for a beta client).
- On `standard`, `mists`, `tbc` and `vanilla`, functions the game client has but Blizzard does not document exist, as on `camelot`: `GetQuestLogTitle` on Classic Era, `GetGlyphSocketInfo` on Mists, `GetReadyCheckStatus` everywhere. Without a behaviour they raise "not mocked", so a test can mock them; before they were nil, even though the type checker knew them. A function only some clients have still exists only on theirs.
- `C_ActionBar.GetBonusBarOffset`, `C_ActionBar.HasOverrideActionBar`, `C_ActionBar.HasVehicleActionBar`, `C_PetBattles.IsInBattle`, `IsTargetLoose`, `UnitIsMinion`, `UnitNameplateShowsWidgetsOnly`, `UnitIsTapDenied`, `GetRaidTargetIndex`, `GetNumArenaOpponentSpecs`, `GetArenaOpponentSpec`, `GetReadyCheckStatus`, `C_TTSSettings.GetSpeechRate` and `C_TTSSettings.GetSpeechVolume` answer on every flavor as the client does with nothing there, instead of "not mocked" or nil. `GetExpansionLevel`, `GetServerExpansionLevel`, `GetClassicExpansionLevel`, `GetAccountExpansionLevel`, `GetMaximumExpansionLevel` and `GetMinimumExpansionLevel` answer what each client does (the server's expansion only after login).
- `C_ClassColor.GetClassColor` answers each class's colour on every flavor, as the game does (Classic Era's Shaman in pink), and nothing for a class the client doesn't have.
- On `mists`, `tbc` and `vanilla`, `GetTalentGroupRole` raises the client's "API unsupported in this version of World of Warcraft." error, as do `GetNumTalentTabs`, `GetNumTalentGroups` and `GetUnspentTalentPoints` on `mists` and `GetNumSpecGroups` and `GetTalentTierInfo` on `tbc` and `vanilla`. `GetRuneType` answers each rune's type as the game does (1, 1, 3, 3, 2, 2), and nothing for another rune.
- `Kiosk.GetCharacterTemplateSetIndex` exists on `standard`, `mists`, `tbc` and `vanilla` (as on `camelot`), and `C_SocialRestrictions.IsAgeVerificationRestricted` on `standard`.
- On `mists`, `tbc` and `vanilla`, `C_CombatLog.GetCurrentEventInfo()` answers the payload of the last `COMBAT_LOG_EVENT_UNFILTERED` a test fired, `C_GameRules.IsHardcoreActive()` answers false unless the test set a hardcore realm, and `GetWeaponEnchantInfo()` answers no enchant with the client's number of values (8 on Mists, 12 on TBC and Classic Era).

## 0.13.6 (2026-10-28)

### Fixed

- W4337 also warns about a `build.load-order` entry that differs from its file only in case (`src/Core.lua` for `src/core.lua`), and names the file's spelling: the build matches your own files by their case, so such an entry ordered nothing.
- `compat.localization` fills `@localization(…)@` lines without `compat.packager-keywords` too; before, it did nothing unless that was on.
- A nameplate shown with `unit:showNameplate()` is anchored to `WorldFrame`, its parent, instead of `UIParent`.

## 0.13.5 (2026-10-28)

### New

- **Shields and heal prediction**: `unit:setAbsorb`, `unit:setHealAbsorb` and `unit:setIncomingHeal` put absorb shields, heal absorbs and incoming heals on a unit in tests. Damage uses up a shield before health, and healing uses up a heal absorb. `UnitGetTotalAbsorbs`, `UnitGetIncomingHeals` and a heal prediction calculator (`CreateUnitHealPredictionCalculator`) answer them, so shield and heal prediction bars can be tested.
- An adopted addon's `@localization(…)@` lines can be filled from its own locale files: `"compat": { "localization": "locales/{locale}.lua" }` puts each locale's file in place of its keyword, and a locale without a file stays a comment. Before, the keyword was always W4030.
- `mock.unitAt(index)` is the unit at that place of the world's units (0 the player), for a test that goes through the units a world profile brings.

### Fixed

- A secure group header (`SecureGroupHeaderTemplate`) runs its `initialConfigFunction` for buttons made from your own template that has an `<OnLoad>`, as the game does; before, the header skipped it.
- `GetTotemInfo` answers an empty slot for every slot `GetNumTotemSlots()` counts (8 on WoW Forever), not just the first four; slots 5 to 8 answered nothing.
- An aura button's `SetDurationText(fontString, {})` keeps its default text: options you leave out, such as `textColor`, stay out, as in the game; before, Blizzard's code errored with "a color curve expected".
- A group member moved in or out of range with `unit:setDistance` fires `UNIT_IN_RANGE_UPDATE`, so unit frames that fade out-of-range members (Blizzard's raid frames among them) react in tests; before, only `UnitInRange` changed.
- A status bar given `SetTimerDuration` fills (or drains) with its duration, in `GetValue` and in screenshots, so cast bars that run on a timer show their progress, with or without a range set first; before, the bar stayed where it was.
- Nameplates shown with `unit:showNameplate()` have a size and a place on the screen, so what nameplate addons build on them shows in screenshots; before, nothing on them was drawn.
- E5001 for a file whose main chunk is over Lua's 200 locals with the locals the build adds (`__wl` in a plain Lua file's dev and test builds) names them, and says which profile settings leave them out; before, it told you to split your own code.
- `wowlua mcp` and `wowlua debug` in a package that doesn't load (a dependency that can't be installed, say) show its errors, as `wowlua build` does; before, they said no `wowlua.json` was found.
- W4337 warns about a `build.load-order` entry that names no file of the build (a typo, or a file outside `build.src`), which the build leaves out; before, it was dropped without a word.
- A frame anchored to a status bar's texture (`bar:GetStatusBarTexture()`), such as a heal prediction or heal absorb bar at the health fill's edge, is placed and drawn, and follows the bar's value.
- `WorldFrame` covers the screen as in the game: 768 units high at any resolution and UI scale, its width following the screen's aspect ratio. Before, it had no size, and frames anchored to it weren't drawn.
- Pausing a running addon session in VS Code stops it: the pause button was answered and did nothing until a breakpoint hit.

## 0.13.4 (2026-10-28)

### New

- A world profile can set the screen the client draws on: `"screen": { "width": 2560, "height": 1440, "uiScale": 0.8 }` in `tests/profiles/<name>.json`, over `test.screen` in `wowlua.json`.

### Changed

- The game's settings change the screen while it runs, as in game: the window size (`C_VideoOptions.SetGameWindowSize`) and "Use UI Scale" with its slider (the `useUiScale` and `uiScale` CVars) resize UIParent, and your addon gets `DISPLAY_SIZE_CHANGED` and `UI_SCALE_CHANGED`.

## 0.13.3 (2026-10-28)

### Fixed

- The reference count above an exported function or class method showed twice.

## 0.13.2 (2026-10-27)

### New

- **The registry's new pages** (https://registry.wowlua.dev), in wowlua.dev's design: search with filters by kind and flavor, a page per package with its install command, a usage example, its README, versions, dependencies and the packages that depend on it, and the account and reserved-name pages. A reserved name's page links a form to claim it.
- `wowlua new` takes `--check strict` (or `basic`, `nocheck`) for the check mode, `--world-profile` for a starter world profile in `tests/profiles/default.json` that every test starts in, and `--no-git` to skip the Git repository.
- `wowlua init --no-pkgmeta` adopts an addon from its TOC files only, leaving its `.pkgmeta` as it is.
- **Editor colours, folds and hints**: the language server colours names by what they are (types, functions, parameters, fields, decorators, and `class`, `import` or `type` only where they are keywords), folds functions, blocks, tables, comments and imports, shows the types of locals declared without one, offers a warning's fixes as quick fixes (`Ctrl`/`Cmd` + `.`), and counts each function's references above it. VS Code shows all of them. Editors also learn when a check begins and ends (`wowlua/checking`).

### Changed

- Hovering a function with overloads, like `CreateFrame`, shows each overload on a line of its own instead of one long type joined by `&`.

## 0.13.1 (2026-10-27)

### New

- `"check": { "secret-widget-results": true }` types every widget getter Blizzard documents as possibly secret (`GetText`, `GetWidth`, `IsShown`, `GetPoint`, …) as `T | Secret<T>`, as 0.13.0 did for everyone.

### Changed

- Widget getters are typed plainly again (`GetWidth()` is a `number`): in 0.13.0 every one Blizzard documents as possibly secret was `T | Secret<T>`, which turned whole addons red although only widgets a setter gave a secret return one. `wowlua test` still returns secrets where the game does.

### Fixed

- The install scripts find the latest release without GitHub's API, which refuses requests without a token after 60 an hour (`curl: (56) … error: 403`, then a download of `wowlua--<target>`). Without a version found they stop and ask for `WOWLUA_VERSION`.
- `mock.partial` fakes pass runtime checks: a library's tests no longer fail with `bad argument … expected, got table` when a fake reaches one of its exported functions.
- `wowlua fmt` reports `Finished 11 of 12 files changed` instead of `11 of 12 12 files changed`.
- A closure sees what a local holds where the closure is made again: after `local f = self.frame` and `if not f then f = make() end`, `f:Show()` in a callback is no longer E2005.
- Empty tables in a value assigned to a local take the local's element types: `cards = { { title = "…", lines = {} } }` for a `{ title: string, lines: string[] }[]` is no longer E2001.

## 0.13.0 (2026-10-27)

### New

- **wowlua registry**: depend on libraries by version (`"lib-tooltip": "^1.2"`, or `wowlua add lib-tooltip@^1.2`), from https://registry.wowlua.dev or another registry. Versions are locked with their checksums, `wowlua update` and `wowlua outdated` know them, and a yanked version your lockfile has keeps working with W4322.
- `wowlua publish` publishes `library`, `lua-library` and `types` packages to the registry, and `wowlua package --registry` writes the archive without uploading it. Sign in with GitHub at https://registry.wowlua.dev/login for a token, then save it with `wowlua login registry` or set `WOWLUA_REGISTRY_TOKEN`.
- `wowlua search <words>` finds registry packages by name, description and keywords.
- `wowlua yank <name>@<version>` yanks a version you published (`--undo` takes it back), and `wowlua owner list|add|remove` manages a package's owners.
- **Faster release builds**: release builds reshape the Lua they write for WoW's Lua 5.1. Fields such as `self.config.scale` are read once before a loop that can't change them, and once for repeated reads; `ipairs` over arrays becomes a numeric loop and `table.insert(t, v)` becomes `t[#t + 1] = v`; outer locals read in loops are copied into locals; closures made in a loop that need nothing from it are made once; locals holding a constant become the constant. The type-based ones apply in strict-mode files only, plain `.lua` stays as it is, and each has a switch under `optimize`.
- **`wowlua bench`**: `@bench` functions in test files are benchmarks. `wowlua bench` runs them optimized and unoptimized and shows both times and the speed-up (`--profile`, `--samples`, `--batch-ms`, `--json`).
- **Performance report**: `wowlua prof report` turns the recordings you marked for export in the dev window into one HTML page: hints, functions, time by event, call tree and flame graph, the frame timeline against the frame budget, slow calls with their stacks mapped to your source, and garbage. It finds them in your WoW installation's SavedVariables, asks which account or client when several have some (`--account`, `--client`), and opens the page in your browser (`--no-open`, `--out`, `--recording`).
- **Performance tab**: recordings of every combat and boss pull, `/wl record`, eight views (functions, tree, flame, by event, timeline, slow, garbage, bench) and comparing recordings per minute.
- **Hints**: P7101, P7102, P7201 and P7301 in the dev window and in `/wl hints`, explained by `wowlua explain P7301`.
- `wowlua explain` explains every error and warning: what triggers it, how to fix it, an example that reports it and one that compiles, and related codes. The same explanations are on each code's page on wowlua.dev.
- Every WoW event and many more API functions now have a description, which the editor shows on hover and wowlua.dev's new WoW API reference shows on each entry's page with how far `wowlua test` emulates it.
- W8301 warns when a standard-library function does less on a flavor you build for: Item, Spell and Unit tooltip hooks on the classic flavors, `launcher.register` without the Addon Compartment.
- E2053, E2054, E2056, E2058 and E2059 are reported: recursive aliases, conflicting merged interface fields, misplaced type packs, an event and a message with the same name, defaults in event and message parameters.
- In strict mode a misspelled field of a table you fill in (`stats.deths`) or of a `setmetatable` object's methods is E2003.
- `implements` checks the class where it is declared (E3006).
- Decorators are type-checked: their arguments (E2001, and E1003 for undefined names), whether the decorator accepts the declaration (E3022), and a decorator that returns a function gives the function its result type.
- `@script` checks the script name and the handler's parameters against the frame type.
- W3021 when a built-in decorator's name (`@profile`, …) hides a function of yours.
- In optimized builds, `@inline` private methods are inlined where their class calls them, like `@inline` local functions.
- In `--!strict` files, backtick strings skip `tostring` for strings and numbers, `??` compiles to `or`, and `?.` compiles to `and`/`or` where the types allow it.
- `wowlua check --watch` checks again after every change.
- `wowlua types sync` moves wowlua.lock's interface numbers to your wowlua's flavor table and warns (W4313) when a client alias such as `anniversary` now names another flavor.
- `-v` shows the git and svn commands wowlua runs and the requests `wowlua publish` makes.
- `--features a,b` and `--no-default-features` choose a build's features, and `wowlua add --no-default-features` turns a dependency's defaults off.
- `wowlua test` runs a library's tests, and `wowlua check` checks `lua-library` and `types` packages.
- `@wowlua/web`: the worker has an `advance` call, `play(null, onOutput)` runs the game without drawing it, and `check()` diagnostics carry `text`, the diagnostic as `wowlua check` prints it.
- `wowlua data pull` reads your WoW installation's game data into wowlua's cache, so `wowlua test --game-data` works without the installation.
- `wowlua build --watch` builds again after every change.
- `wowlua build --reproducible` takes `build.time` from `SOURCE_DATE_EPOCH` or the commit time instead of the clock.
- The HUD (`/wl hud`), the error toast, `/wl bench`, and exporting recordings for `wowlua prof report`.
- The dev window shows the addon's own garbage rate next to all addons'.
- Profile settings `profile-call-paths`, `profile-garbage`, `frame-budget` and `slow-call`.
- The monitor also times slash commands.
- `optimize.inline` also inlines functions and `@inline` private methods whose body is statements, where they're called as a statement.
- E4231: a package for the registry depends on a `git`, `svn`, `path` or `archive` source.

### Changed

- With your WoW installation, atlases (`C_Texture.GetAtlasInfo`, `C_Texture.GetAtlasExists`, `SetAtlas` sizes) come from your client's game tables.
- With your WoW installation, trainer services' tooltips, descriptions and icons come from your client's spell data, and spell tooltips show combo points, melee and minimum ranges, passive, next-swing and channeled spells, and the forms, weapons, tools and reagents a spell needs.
- With your WoW installation, profession recipes (`C_TradeSkillUI.GetRecipeSchematic`, `GetRecipeInfo`, `GetRecipeRequirements`, `GetCategoryInfo`) come from your client's game tables; what the character knows stays as recorded.
- With your WoW installation, item class and subclass names (`C_Item.GetItemClassInfo`, `C_Item.GetItemSubClassInfo`) come from your client's game tables.
- With your WoW installation, achievements' names, descriptions, points, icons, categories and series come from your client's game tables (`GetAchievementInfo`, `GetCategoryInfo`, `GetCategoryList`, …); whether the character earned them stays as recorded.
- With your WoW installation, the world map's data (`C_Map.GetMapInfo`, `GetMapChildrenInfo`, `GetMapRectOnMap`, `GetMapWorldSize`, the map art and its tiles) comes from your client's game tables.
- With your WoW installation, the world map's flight paths (`C_TaxiMap.GetTaxiNodesForMap`) come from your client's game tables.
- With your WoW installation, every transmog source and appearance answers from your client's game tables (`C_TransmogCollection.GetAppearanceSources`, `GetSourceInfo`, `GetAllAppearanceSources`, …), not only those wowlua recorded.
- With your WoW installation (`wowlua test --game-data`, `wowlua data pull`, the playground), camelot's talent trees come from your client's game tables: nodes, entries, connections, costs and "Spend N more points" requirements match the build you play, and such a requirement counts only the points spent in its own tab.
- `if flavor == …` branches count for E8300, E8310 and E8330: a call is checked only for the flavors that run it.
- The router's help and `Usage:` lines start with the slash command (`/mya scale <number>`).
- Using a possibly secret value as a table key is E2040 (W2040 in basic mode).
- In strict mode a table returned from a function is sealed: adding a new field to it is E2051 and reading an unknown one is E2003.
- Extending an interface, a type alias, an enum or a plain table is E3008.
- Two types with one name in one scope (an interface, a type alias, a class or an enum) are E1031; before, only two interfaces were reported, and otherwise the later one silently replaced the earlier.
- `ns.__wowlua = …` is E2003.
- `@inline` on a function that isn't local gives W3031.
- Widget getters Blizzard documents as possibly secret (`GetText`, `IsShown`, `GetWidth`, `GetAlpha`, `GetPoint`, …) are typed `T | Secret<T>`: check them with `issecretvalue` or `canaccessvalue` before computing with them. `mock.textOf` returns `string | Secret<string>`.
- `wowlua check` and dev builds report E3032 when a `@debugOnly` function is used as a value, as release builds already did; uses in code only debug builds keep are allowed.
- An XML file loading a file that `build.exclude` or a profile's `exclude` leaves out warns W5004 instead of failing with E5002.
- `wowlua new --ci github` writes a workflow that checks, tests and builds every push and publishes tags.
- `flavors.<id>.types` must accept the API version wowlua ships (E4318).
- `frames.movable` with `editMode` warns W8301 when you build for Cata Classic, which has no Edit Mode.
- Shared flavor mode checks members of Blizzard's utility tables per flavor: `ChatFrameUtil.SendTell` without a guard is E2030 when you build for cata.
- The dev window uses the wowlua design system and its fonts.
- `@event` handlers and the standard library's timers show in the monitor.
- A local declared with a value keeps that value's type: after `local count = 0`, `count = "none"` is E2001 (W2001 in a plain Lua file), as with `local count: number = 0`. Code that reuses a local for another type now reports E2001: annotate it (`local count: number | string = 0`) or use a second local.
- In strict mode `nil` no longer fits a local declared with a non-optional value: write `local timer: TimerHandle? = …` for one you clear later.
- `pcall` and `xpcall` results are typed as the game returns them: test the first result (`if ok then`) before using the others; until then the second value may be the error (`unknown`).
- W3031 now names the new reasons a function isn't inlined.
- `@inline` on a private method with a statement body is no longer W3031.
- `wowlua init` turns the new optimizations off in an adopted addon's release profile.
- Registry dependencies no longer stop with E4102 "not available yet"; E4102 now reports a package or version the registry doesn't have.
- `wowlua add <name>` without a source adds a registry dependency with `^` and its newest version.
- `wowlua update <name> --precise <version>` pins a registry dependency to a version.
- Publishing a library no longer needs an up-to-date `wowlua.lock`.

### Fixed

- `C_Texture.GetAtlasInfo` finds the atlases whose names contain a space (`Raid Frame`, `shop-virtual currency-menu-bg`).
- Function descriptions taken from old-style warcraft.wiki.gg pages no longer include the page's raw markup (`----`, `;''Returns''`).
- The router checks the types of `run`'s parameters against `args` and `flags` (E8112).
- `L.KEY({...})` reports a missing or unknown placeholder.
- `L["1ST"]` works for locale keys that start with a digit.
- The minimap button of `wowlua:launcher` follows profile switches.
- `print.to` accepts `ChatFrame3`, `chat.window(...)` and scrolling message frames.
- `local f = log.warn` and `Log.debug` are E8118, and `debug.assert` used as a value is E3045.
- W8430 finds yields inside metamethods.
- E8340 rejects store fields that aren't a `FramePosition?`.
- Two `launcher.register` calls in an if/else are no longer E8080.
- Assigning to a `const` reports one E2010 instead of two errors and an E2001.
- `interface` and `type` declared inside a function or `do` block can be used there.
- `setmetatable(o, C)` with `C.__index = C` gives `o` the methods of `C`, and their calls are checked.
- Comparing a possibly secret value in basic mode is only the warning W2040.
- Calls of a global function are checked against its `overload` signatures.
- `if r.maybe then` on a record no longer reports E2003 in strict mode.
- A misspelled method says "has no method", and messages name `self` in `function T:m()` as `T`.
- E4012 and E0101 (wowlua syntax in a `.lua` file) read as sentences.
- Assigning a private or protected field, or using a private static member, from outside the class is E2011.
- A subclass's inherited constructor no longer depends on file order (E2006 "expected 0").
- In a decorated function, recursive calls are checked against the decorator's result type.
- `wowlua:format`'s `duration`, `short`, `clock`, `money` and `date` work in `wowlua test` without `test.blizzard-ui`: the emulated client has the game UI's `SecondsToTime`, `SecondsToTimeAbbrev`, `SecondsToClock`, `GetMoneyString`, `FormatShortDate`, `FormatLargeNumber` and `COPPER_PER_SILVER`.
- `format.short` returns the time ("2 m") instead of a format string ("%d m").
- `SendChatMessage`, `DoEmote` and `CancelEmote` work in `wowlua test` without `test.blizzard-ui`.
- `NUM_BAG_SLOTS` and `NUM_TOTAL_EQUIPPED_BAG_SLOTS` are defined in camelot tests without `test.blizzard-ui`.
- A status bar's `OnValueChanged` and `OnMinMaxChanged` get a secret after a secret `SetValue` or `SetMinMaxValues`, and `HasSecretAspect(Enum.SecretAspect.BarValue)` reports it; their handler is `(self, value)`.
- `C_Container.GetContainerItemInfo` returns `nil` for an item without item data, and such an item in a world profile no longer makes Blizzard's UI raise an error.
- `mock.fireEvent` rejects a wrongly typed enumeration value (`mock.fireEvent("BAG_UPDATE", "x")`).
- `FormatShortDate`'s `year` is optional.
- Hover and completion show Blizzard's own descriptions where warcraft.wiki.gg has none.
- The example addons' tests pass on every flavor they list.
- Code removed by `@if` no longer warns W1001 about names of an import that `@if` also removes.
- A missing module reports one E1015, without the extra "imports need the package context" error, and its imported names no longer warn W1001.
- With `line-mode: "pretty"` or `"statement"`, trailing comments stay after the code of their line.
- A publish target that minifies differently from its profile (`minify: "max"`) gets its own build id, so `wowlua trace` decodes its errors with the right maps.
- `wowlua dev` started in the package folder no longer prints an empty folder name.
- `publish --dry-run` without a CurseForge token no longer contacts CurseForge or adds E4202.
- A new library package no longer warns W1003.
- A misspelled `--target` is E4006 instead of doing nothing.
- Path dependencies work in the browser playground.
- An asset a profile excludes or another flavor owns is E4307 where it is used, not a misleading E1038 or a missing texture.
- `@wowlua/web`: `check`, `build`, `run` and `format` read what `writeFile` wrote, also while the language server has the file open, and the language server checks again when the page writes, deletes or replaces files.
- `@wowlua/web`: the manifest's `check.lints` apply as in `wowlua check`: W2063 is off until set to `"warn"`, `"allow"` drops a warning and a `"deny"` lint stops a build or a run.
- `@wowlua/web`: a run through the worker without a canvas moves, and what it prints reaches `onOutput`.
- A file starting with `--!strict` (or another directive) no longer gets that directive as a comment after the generated first line.
- `unit.healthPercent` no longer answers 0 to 1 on a client with `UnitHealthPercent` but without `CurveConstants`.
- `frames.movable` with `editMode` no longer fails on Cata Classic; the option is ignored there.
- Tooltip hooks (`tooltip.hook`, `@onTooltip`) run on the classic flavors again, through the tooltips' scripts.
- `STANDARD_TEXT_FONT`, `GENERAL_CHAT_DOCK`, `LE_PARTY_CATEGORY_INSTANCE`, `LE_EXPANSION_LEVEL_CURRENT` and other client constants are declared for every flavor that has them.
- Messages show record keys that aren't identifiers as written: `{ ["1ST"]: string }`.
- `wowlua explain W2001` (and every plain-Lua warning form) no longer reports "unknown diagnostic code".
- `wowlua build --watch`, `check --watch` and `test --watch` no longer run twice for one save when the file watcher reports it twice under load.
- In strict mode, the fast forms (`??` as `or`, `?.` as `and`, interpolation without `tostring`) now also apply inside class methods, constructors and accessors.
- `wowlua publish` runs your tests before packaging, and stops when one fails; `--no-test` skips them. A `--tag` is created only once they pass.
- `wowlua build --watch`, `check --watch` and `test --watch` on Linux no longer run twice for each change: reading a file is not a change.
- `wowlua test` with `test.blizzard-ui` needs a flavor's UI code only when that flavor has test files to run.

## 0.12.0 (2026-10-26)

### New

- **wowlua in the browser**: wowlua's checker, language server, emulated client and debugger now run in a web page, the base for the playground on wowlua.dev. A package can be edited, checked, built and shared as a link, run against Blizzard's default UI and debugged with breakpoints, with the game's art from your own installation read in the browser and never uploaded. Each release has the package attached (`wowlua-web-<version>.tgz`).
- World profiles are checked with your package: `wowlua check`, the editor and `wowlua test` report an unknown part (a typo the world ignored before), a wrong type, and a `test.profile` or `config({ profile = "…" })` that names no profile (E4400, E4401, E4402). VS Code completes a profile's parts and fields from its schema (`schema/world-profile-0.1.json`).
- While debugging an addon session, `wowlua/world` (and the MCP tool `world`) changes the running world with the same controls tests use, such as `mock.player:setMoney(500)` or `mock.player:enterCombat()`.

### Fixed

- `Settings.OpenToCategory` opens Blizzard's settings panel in tests and the emulator (an addon's `/command` that shows its options, such as AdvancedInterfaceOptions' `/aio`); it did nothing.
- In tests, `loadstring` of code past Lua's limits gives the game's error message: "more than 199 variables in assignment" (not 200), an upvalue too many reported on the line the game reports, and "function or expression too complex near '…'" with the token it is near.

## 0.11.0 (2026-10-25)

### New

- **Find All References**: Shift+F12 (or *Go to References*) in VS Code lists every place in your workspace that uses a name: a local, a function, a class, a method or field (`self.count` too), a type, an import, a global; in every file, open or not, in your tests, and in the packages of your workspace that depend on it.
- **Rename Symbol**: F2 renames a name everywhere it is used, across files and the packages of your workspace, methods called with `:` and `self.` fields included; an `import a as b` keeps its alias. When a rename can't be done safely (the game's API or Lua's functions, an override or interface that would no longer match, a name already taken, a name an XML file uses), wowlua says why and changes nothing.
- When wowlua can't load a package (a broken `wowlua.json`, or a `"wowlua"` version this wowlua doesn't satisfy), the editor now shows an error saying so, such as "suuui can't be checked: this package requires wowlua ^0.9, but this is wowlua 0.10.1 (wowlua.json)", instead of silently checking nothing.
- **Spells from your WoW installation**: with your installation at hand (`wowlua test --game-data`, debug sessions, `wowlua screenshot`), a spell your test doesn't define is the game's: `C_Spell.GetSpellInfo` gives its name, rank, icon, cast time and range, `C_Spell.GetSpellPowerCost` its costs, and `C_Spell.GetSpellDescription` its text with the numbers for your test's character ("Burns the enemy for 7 to 9 Arcane damage and then an additional 12 Arcane damage over 9 sec."), in every flavor, and its tooltip shows its cost, range, cast time, cooldown and description. Spells and texts the server changed are read from the game's hotfix cache, as the game shows them, and the installation's current data wins over wowlua's recordings of older builds, for items too.
- With your WoW installation at hand, text in fonts and characters wowlua's recordings don't cover (accented letters, other alphabets, the game's other fonts) is measured with the game's own font files, so `GetStringWidth`, wrapping and truncation come close to the game's instead of treating each such character as a `?`.

### Fixed

- Screenshots and the UI panel show the spellbook's pages: a window raised as it opens (`frame:Raise()`) now raises its panes with it, as `SetFrameLevel` does, where the spellbook's pages were drawn under its background.
- A tooltip line added to wrap (`GameTooltip:AddLine(text, r, g, b, true)`, spell descriptions) wraps at the tooltip's width instead of stretching the tooltip across the screen.
- *Go to Definition* on a module's own function, class or enum, used in that module, now finds it, and leads into a library of your workspace at its real file instead of a copy.
- In the editor, a package of your workspace that uses a library or addon of the workspace now sees that library's unsaved edits, and saving a file of a workspace member checks the members that depend on it again.

## 0.10.1 (2026-10-25)

### Fixed

- A release build of a workspace on a tag no longer stops with E4319 for members of another version: the tag is the root package's, and the members (example plugins, libraries) are built as untagged builds (`0.1.0-alpha+<hash>`). The root package's version must still match the tag.

## 0.10.0 (2026-10-25)

### New

- **Debugger**: `wowlua debug` lets VS Code (or any editor that speaks the Debug Adapter Protocol) debug a test file or your addon running in the emulated client: line breakpoints with conditions, hit counts and log messages; breakpoints on functions, API calls (`C_Timer.After`), events (`event:PLAYER_LOGIN`), scripts (`script:MyFrame:OnClick`) and timers; stop on errors, on taint or on a blocked protected action. Step into event handlers, `OnUpdate` and timers, and out of one handler into the next. The call stack shows which event or script ran your code, variables show their taint and secret values what they hide, widgets their size, points and children, and watches can change locals. VS Code asks which flavor to debug when your launch configuration names none and the package has several, and the Debug Console says which flavor runs and shows chat lines as the chat frame does (no colour codes, "2 days" for `|4day:days;`). Debugging the addon itself (`"addon": true`), type slash commands in the Debug Console as in chat (`/wdemo`), and `/reload` loads the UI again with your SavedVariables, your breakpoints still set. A launch configuration's `"profile"` starts the session in that world profile (your character, its gear and bags). Errors in event and script handlers stop the debugger in tests too (they reach the error handler), a stop in Blizzard's UI code or another addon's opens that file at the line, and stopping the debugger ends the session at once.
- **VS Code**: the wowlua extension (`editors/vscode`) adds the `wowlua` debug type, so VS Code runs `wowlua debug` for you: breakpoints in `.wowlua` and `.lua` files, and launch configurations for the addon or a test file.
- **VS Code: the game's screen**: while you debug, the wowlua extension shows the UI beside your code, drawn as the game draws it with your installation's textures and fonts. It redraws at every breakpoint and step and about once a second while the addon runs, and a click in the picture is a click in the game, so your `OnClick` breakpoints stop. Zoom in with Ctrl or Cmd and the wheel (or a pinch), or pick a frame by name to zoom to it; zoomed in, the picture is drawn sharper. The new **wowlua Frames** view in the debug sidebar lists the frames on screen; select one to outline it in the picture, or zoom to it. Open the panel with *wowlua: Show UI*; `wowlua.ui.autoOpen` and `wowlua.ui.refreshInterval` set when it opens and how often it redraws.
- **Screenshots**: `expect(frame).toMatchScreenshot()` (or `expect(mock.screen)`) compares what the player would see with an image stored in `__screenshots__` next to the test; a missing one is written, `wowlua test -u` updates it, and a mismatch writes the new image and a diff beside it. `mock.screenshot()` and `wowlua screenshot tests/x.test.wowlua -o x.png` write images too. Drawn with your own WoW installation's textures and fonts when there is one (for camelot, retail and every classic client), never copied anywhere.
- **3D models in screenshots**: model frames and model scenes show their models, read from your WoW installation: `SetDisplayInfo`, `SetCreature`, `SetModel` with a file ID, and an actor's `SetModelByCreatureDisplayID` and `SetModelByFileID`, posed in their animation, turned by `SetFacing`, zoomed by `SetPortraitZoom`, placed by the scene's camera. Characters too (`SetUnit`, `SetModelByUnit`, `TryOn`): race, skin, face and hair, and what they wear, so the default UI's character sheet shows your character; humanoid NPCs wear their gear. With an installation at hand, `C_ModelInfo` answers from the client's model scene tables, so Blizzard's model scenes place their models: the character sheet, the dressing room (`DressUpItemLink`) and the wardrobe show your character. `SetPortraitTexture` draws the unit's head in 3D, as unit frames show it in game. `SetCreature` finds creatures you have met (the client's creature cache), `SetItem` shows an item's own model, and models show their particles (with their tails, falling and changing texture cells over their life), glows, reflections, trails behind moving parts (ribbons) and parts that always face the camera.
- **Minimap in screenshots**: the minimap shows the land around the player from your WoW installation's map tiles, at the minimap's zoom, through its mask, with the player's arrow in the middle. It follows the player: `mock.moveTo({ mapID = 1429, x = 0.42, y = 0.65 })` and `Minimap:SetZoom(2)` show Goldshire close up. `mock.moveTo({ facing = math.pi / 2 })` turns the player west (`GetPlayerFacing`): the arrow turns, or with the rotating minimap (`rotateMinimap`) the map and the compass around it do, as in game. Group members you place with `mock.spawnUnit({ …, world = { y, x } })` show as their class's dots, and `Minimap:PingLocation(x, y)` shows a ping (`GetPingPosition`). As in WoW Forever's client, `MINIMAP_PING` reaches only event callbacks (`frame:RegisterEventCallback`); `RegisterEvent` refuses it. Indoors the minimap stays empty for now.
- **Profiler**: `wowlua debug` and `wowlua mcp` profile calls, instructions run, memory allocated and time per function, event, script, `OnUpdate` and game frame, and write speedscope files (speedscope.app opens them); `wowlua test --profile-out prof` writes one for each test file.
- **For AI agents**: `wowlua mcp` is an MCP server: an agent can start your addon in the emulated client, look at it in screenshots, find frames, click, type, run slash commands, move time on, set breakpoints, step, read variables and profile it.
- **Language server**: `wowlua lsp` checks your addon as you type, with the edits you haven't saved, and the VS Code extension uses it: errors and warnings show in the Problems view a moment after you stop typing (and at once when you save), *Format Document* formats as `wowlua fmt` does with your `fmt` settings, and the outline and breadcrumbs list a file's functions, classes with their methods, locals, enums and types, hovering a name shows its type (a variable's as inferred where you read it, a function's parameters and results) with its `---` doc comment, *Go to Definition* (F12, or Ctrl or Cmd + click) takes you from a name to where it is defined: a local, an imported function or class in its module, a method or field in its class (also inherited ones), a type, a global function of your addon, or the game's API (`C_Timer.After` opens its declaration), and completion lists what you can write as you type: the locals in scope, your addon's and the game's globals (`GetSp` offers `GetSpellInfo`), after `.` and `:` the fields and methods of the value (`self.`, a frame's widget API, `C_Spell.`, a module you imported, an enum, `s:upper()`), type names in annotations, and in strings the names their type allows (event names in `frame:RegisterEvent("…")` with each event's payload, anchor points in `SetPoint("…")`, the values of a string union you declared, also after `event == "`), after `@` the decorators you can put on what follows (`@script` on a method, `@global`, `@inline`, … with what each does, your own decorator functions, `@events.event("…")` with event names), each with its type and doc comment; and inside a call's parentheses the function's parameters with their types and descriptions, the one you are typing highlighted (several forms for an overloaded function). It never writes your files or `wowlua.lock` and never reaches the network. It stays quick on large addons: errors in the file you edit show about a fifth of a second after you stop typing (first the file and what it imports, the rest of your addon once you pause), formatting, the outline and go to definition answer at once even while your addon is checked, a save checks the packages that depend on yours too, files changed outside the editor (a branch checked out) are checked again, and a check that fails or hangs is logged and stopped without taking the server down; the server itself uses little memory. Turn it off with `wowlua.languageServer`; *wowlua: Restart Language Server* restarts it, and it restarts by itself if it stops. Other editors can start `wowlua lsp` themselves.
- **VS Code: syntax colors**: `.wowlua` files are colored: keywords, strings with their `{…}` expressions, comments (doc comments apart), decorators, class, function and type names, base classes, and type annotations (with a type parameter's `extends`) as types. `Cmd+/` (or `Ctrl+/`) toggles `--` comments, brackets and quotes close by themselves, and blocks indent as you type. *Format Document* uses wowlua for `.wowlua` files even when another formatter is your default.
- **The API explained in the editor**: hovering or completing a game API function shows what it does, what its parameters and results mean and a link to its warcraft.wiki.gg page (`UnitHealth`, `C_Spell.GetSpellInfo`, `frame:SetPoint`), as the wiki and Blizzard's documentation describe them; for the functions neither describes, a sentence wowlua wrote from the function's name and signature, marked as such. Lua's own functions (`string.format`, `table.insert`, `pairs`) and every function of wowlua's modules are explained too.
- **VS Code: Testing view**: the extension lists your test files and their `@test`s in VS Code's Testing view, with "Run test" and "Debug" above each test in the editor (and "Run all tests" at the top of the file; `wowlua.testCodeLens` hides them), runs a file or a single test with a click, shows each result at the test, a failure at the line it failed on (with the flavor when several run), debugs a test in `wowlua debug`, and with Run with Coverage shows which of your addon's lines, branches and functions the tests ran (VS Code 1.88 or newer). The cases of a `@cases` test appear as they run. `wowlua test "tests/x.test.wowlua::adds two numbers"` runs exactly that test.
- **VS Code: the coverage report in the editor**: *wowlua: Show Coverage Report* opens the HTML coverage report in an editor tab, from your last Run with Coverage in the Testing view or the newest `coverage.html` `wowlua test --coverage --reporter html` wrote (right-click a `coverage.html` in the Explorer to open that one; the Test Coverage view has a button for it too). It follows your light or dark theme, and clicking a line's number opens that line of the source beside it.
- **Examples that run**: a ```` ```wowlua ```` code block in a `---` doc comment is a test now. `wowlua test` (and the Testing view) runs it as `add example` with `expect` and everything the module exports at hand, reports it under its source file, and points a failure or a type error at the comment's line; the editor shows an example's type errors as you type. Mark a block `wowlua norun` to only show it.
- **Other players in the world**: a world profile's `units` can be other players, online and not in your group (`"player": true`). `/invite` brings them in a moment later, as if they accepted, so you can fill a party or, after converting to a raid, a raid of up to 40 and see your party and raid frames with them. `/uninvite`, `/kick` and `/promote` work on them (with the game's errors: "Your party is full.", "You are not the party leader."), `/ginvite` adds them to your guild, and `/who` lists them. `mock.spawnUnit({ …, acceptsInvites = true })` does the same in a test. The widget demo's `camelot` profile has eight to try.
- `"fmt": { "exclude": ["src/Data/**"] }` leaves files out of `wowlua fmt`, such as data your tools generate. A file you name (`wowlua fmt src/Data/Quests.wowlua`) is still formatted.
- `SetPortraitTextureFromCreatureDisplayID` draws the creature's portrait in screenshots, and a model given `SetCreature(npcID)` reports its display through `GetDisplayInfo()` when the game's data has that creature.
- A profile can leave files out of its builds: `"profiles": { "release": { "exclude": ["src/Diagnostics/**"] } }` keeps developer tools in your dev builds and tests and out of the release players get. Guard an import of such a file in code you keep with `@if(build.debug)`.
- `mock.setPlayer(data, { events = true })` and `mock.setRenown(faction, level, { events = true })` fire the events a real change would (`PLAYER_LEVEL_CHANGED`, `UNIT_LEVEL`, `UNIT_HEALTH`, `MAJOR_FACTION_RENOWN_LEVEL_CHANGED`, …), so Blizzard's UI and your addon see the new level or renown. Without the option they stay quiet, as before.

### Changed

- The language server remembers your addon between VS Code sessions: the first check after opening VS Code reuses what the last session found out about the files you haven't changed since, so errors show sooner (SuuUI: about 0.3 s instead of 0.4 s). It is kept in `~/.wowlua/cache/check/` (`wowlua cache clean` removes what no session used for 30 days, `--all` everything); set `WOWLUA_NO_CHECK_CACHE=1` to turn it off.
- Class methods without a result annotation return what their body returns, as functions do: `obj:get()` is a `number` when `get` returns `self.count`, where it was `any`. Completion and hover show the results (`-> ()`, `-> number`), and code that used a method's results wrongly now gets the error. Generic methods still return `any` unless annotated.
- `wowlua check`, `wowlua build` and `wowlua test` type-check code that passes event names (`EventName`) to generic functions much faster: SuuUI's workspace checks in two thirds of the time.
- `wowlua test` uses your WoW installation's own data (item names, creatures, appearances) only with `--game-data`: by default a test sees only what it defines, so it gives the same result on every machine and in CI. Debug sessions and `wowlua screenshot` still show the game as your installation has it.
- `texture:GetTexture()` and `GetTextureFileID()` give the file's ID, as in game, instead of the path you set: `SetTexture("Interface\\Buttons\\WHITE8X8")` then `GetTexture()` is 130871 with your WoW installation, nil for a file that doesn't exist. A test that compared it with a path now compares with the ID (or reads `GetTextureFilePath()`). `SetTexture("")` and `SetTexture(0)` return false, and `SetAtlas` replaces a file set before.
- The HTML coverage report (`wowlua test --coverage --reporter html`) is a page to work from: the files to test next, a file table you can sort and filter, and one file at a time with the lines that never ran (jump between them with `j` and `k`), its functions and how often each was called, and its source with each branch's counts in words. It carries wowlua's mark and colours, and is less than half the size it was.

### Fixed

- `wowlua fmt` keeps a comment after a field of a table type (`color?: string, -- a class colour`) on that field; it moved one field down on every run.
- `wowlua fmt` breaks a function header that is too long one parameter per line, instead of in the middle of a parameter's type (`units: UnitToken` / `| UnitToken[]`), and puts the `end` of an empty function on its own line when the header and `end` together would be too long.
- `wowlua fmt` leaves a table on one line when a comment on its own line stands before it, where it used to spread `{ "0000" }` over three lines.
- In tests, `C_FriendList.GetWhoInfo(i)` for a row that isn't there answers nothing, `GetUICameraInfo` of an unknown camera nine zeros and `false`, and `C_TransmogCollection.GetAppearanceCameraID` of an unknown appearance `0`, as the game does. A character loaded from a snapshot keeps its own talent config.
- A frame with an `OnEnter`, `OnLeave`, `OnMouseDown` or `OnMouseUp` script takes the mouse, as in game, even without `EnableMouse(true)`: clicks reach it and `IsMouseEnabled()` is true (`OnMouseWheel` turns on the wheel). The side tabs of the character frame and the group finder can be clicked now.
- More of what you type gets the server's answer, as in game: `/roll` ("Player rolls 42 (1-100)"), `/played`, `/afk` and `/dnd` (with `UnitIsAFK` and `UnitIsDND`), `/ignore` and `/unignore` (a real ignore list), `/who`, and the game's errors for `/invite`, `/ginvite`, `/gpromote`, `/gremove` and `/gquit` when the name doesn't exist or the guild master would leave. Emotes (`/dance`, `/wave`) no longer print "Type '/help' for a listing of a few commands.", and plural words in game text ("1 day", "2 days") show as the game shows them.
- Chat you send gets the server's answer, as in game: what you say, yell and emote shows in chat, party, raid and guild chat shows when you are in one (else the game's error, "You aren't in a party."), and a whisper shows as sent, or "No player named '…' is currently playing." for a name nobody has. Before, `SendChatMessage` did nothing.
- `C_SkillInfo.SetSelectedSkill` selects the skill line, so the character window's skills tab shows the first skill's details when it opens, as in game.
- Addons that load their own modules on demand through `GetAddOnInfo`'s reason (AtlasLoot) load them: it is `"DEMAND_LOADED"` for a load-on-demand addon that isn't loaded yet.
- `GetFileIDFromPath` answers nil for a file that doesn't exist, such as one of an addon you haven't installed, so AtlasLoot no longer draws the Atlas addon's maps without it. With your WoW installation, a game file answers its own ID.
- With your WoW installation, `C_Map.GetAreaInfo` names every area (AtlasLoot's instance names), and `C_Item.DoesItemExistByID` is true for items the game ships without a name.
- `C_Item.GetItemInfoInstant` and `C_Item.GetItemIconByID` answer for every item in the game's item table, also those whose names WoW only gets from the server, as in game: addons' loot lists show the items' icons instead of question marks.
- `texture:SetColorTexture` replaces a file set before, and `SetTexture` a plain color, as in game: textures given a file and then a faint color were drawn as the file, solid white (the Forever Dungeon Journal's dungeon cards).
- Text in a scaled frame (`frame:SetScale`) is drawn at that scale in screenshots: it was drawn full size and cut off (the Settings list's "NEW" badge read "N...").
- The friends window shows your BattleTag and your online status icon: `BNGetInfo()` answers the account, inline atlases (`|A:name:…|a`) are read right, and a texture named `.tga` that the game stores as `.blp` is found.
- Texture gradients (`texture:SetGradient` and XML `<Gradient>`) are kept and drawn in screenshots: Blizzard's help tips are dark gold boxes again instead of white ones.
- The dressing room lists the outfit beside the model (each slot's item with its icon), as in game: an actor's `GetItemTransmogInfoList()` holds what it wears and tried on, and its model scene gets `OnDressModel` as it dresses. The panel was empty.
- Textures and atlases inline in text (`|T…|t`, `|A…|a`) are drawn in screenshots and take their width in the line, as in game: the quest log's "characters with a ! above their head" shows its icon.
- The character window's PvP tab shows your rank, rank points, the next rank's rewards and the season's cap, as in game (WoW Forever's PvP ranks, major faction 2800), with its rank ring: `texture:SetAtlas` with an atlas the game lacks leaves the texture as it was, as in game. Side panes show their descriptions (an XML font string without anchors fills its frame), and the atlas table follows the updated client (1.60.1.70532).
- `wowlua test` no longer crashes with "stale handle" when garbage is collected while a test waits (`mock.waitSeconds` and the like): the running test could be freed between its steps. Long tests hit it most.
- The world map shows the player's arrow where the player stands, turned as the player faces (`UnitPositionFrame:AddUnit`, which Blizzard's map pins use).
- `frame:SetFrameLevel(n)` moves the frame's children that have their own level along with it, as in game: Blizzard's dropdown and right-click menus show their entries over the menu's background (they were drawn faint underneath).
- Tooltips show in screenshots: a tooltip lays out its lines and sizes itself as the game's does, `mock.showTooltip` places it where the default UI places a tooltip, and a `|cAARRGGBB` color code ignores its alpha byte, as in game (a line written `|c00…` was invisible).
- A frame with `useParentLevel` is drawn together with its parent, layer by layer, as in game, and XML fonts keep their `justifyH`, `justifyV` and `spacing`: the gossip window shows its parchment and its options sit left beside their icons.
- `button:GetTextWidth()` measures the button's text in its font string's font, as in game: Blizzard's money displays show the amount beside each coin (a vendor's prices were drawn over the item icons).
- Text is drawn over the textures of its own layer, as in game: window titles on Blizzard's metal frames ("Options" on the Settings panel) show again.
- XML textures take their `<Color>` (a plain color without a file, a tint with one) and frames their `clipChildren`, as in game: the Settings panel has its background again (no more white corners or the world showing through), and its scrolling lists stop at their edges.
- A font string without a draw layer is drawn on `OVERLAY`, as in game, so a button's text shows over its background (the Legacy challenges' categories were empty rows), and `button:SetNormalFontObject("GameFontNormal")` and its highlight and disabled versions take a font's name, as `SetFontObject` does (the text was drawn a pixel high).
- `button:SetFormattedText(...)` shows the text on the button, as `SetText` does; it was kept but not drawn (the macro window's "Specific Macros" tab was blank).
- When two anchors set the same edge of a frame, the one WoW gives priority to wins (`TOPLEFT` before `TOPRIGHT` and so on), as in game: the default UI's dropdowns show their text inside the box instead of over its bottom edge, and window tabs sit side by side instead of overlapping ("Merchant" was cut off).
- The wardrobe shows each appearance from the camera WoW uses for your character's race and sex (`C_TransmogCollection.GetAppearanceCameraID`), read from your WoW installation; it used one Undead male's for everyone.
- Model frames framed with `Model_ApplyUICamera` (the wardrobe, the dressing room's slots) show the model as in game: `TransformCameraSpaceToModelSpace` scales by the frame's effective scale, as the client's does, and screenshots draw the shot at the client's field of view, with the model's pitch and roll turned as the client turns them.
- Models drawn with material blend 7 add their light, as in game (a totem's rune showed on a black square), and particles of the newer emitters draw no stray tails (a fire elemental showed long streaks).
- `Minimap:GetPingPosition()` gives the ping's place from the player in widths of the minimap's view, the ping staying where it was in the world, and `C_Minimap.GetViewRadius()` follows the zoom, as in game.
- Screenshots read your WoW installation after the client updates: a file the updated client's index lists twice is read from the entry that holds it (all textures were missing after today's camelot patch).
- `frame:RegisterEvent` refuses the events WoW Forever keeps for event callbacks alone, as the client does ("Attempt to register unknown event"): `MINIMAP_PING`, `TOOLTIP_SHOW_ITEM_COMPARISON`, `COMBAT_LOG_EVENT_INTERNAL_UNFILTERED`, `COMBAT_LOG_APPLY_FILTER_SETTINGS`, `COMBAT_LOG_REFILTER_ENTRIES` and `CLASS_TALENTS_SWITCH_TO_LOADOUT_BY_NAME`. `COMBAT_LOG_EVENT_UNFILTERED` still registers.
- An addon's `RegisterEventCallback` for `MINIMAP_PING`, `COMBAT_LOG_ENTRIES_CLEARED`, `COMBAT_LOG_APPLY_FILTER_SETTINGS` or `COMBAT_LOG_REFILTER_ENTRIES` is forbidden, as in game: `ADDON_ACTION_FORBIDDEN` fires, the callback is never called, and `frame:RegisterEventCallback` returns false. Only Blizzard's own code hears these events.
- Talent points follow the character's level: one a level from level 10 (earlier with Legacy's "Talented" ranks), at most 51, so the talent window and `C_Traits.GetTreeCurrencyInfo` show what a character of that level has.
- The default world's talent tree shows its talents: the player's talent config is the one the emulated client holds talents for (it named another, so Blizzard's talents tab drew only its backgrounds).
- With your WoW installation at hand, an item your test doesn't define is the game's own: `C_Item.GetItemInfo`, `DoesItemExistByID` and Blizzard's item loading answer with its name, quality, icon, class and description from the client's tables, so Blizzard's Legacy rewards panel no longer raises "invalid itemID". Items you define stay yours.
- Textures in XML without anchors fill their frame even when they have a size, sliders place their thumb by their value (anchored `LEFT` to the slider's `LEFT`, so `thumb:GetPoint()` answers as in game), and a texture's `rotation` attribute turns it: Blizzard's group finder, Settings' sliders and the group finder's divider look as in game.
- `C_SpecializationInfo.HasPlayerEarnedATalentPoint()` follows the player's level (from level 10, earlier with Legacy's "Talented" ranks), as in game: the talents button turns on once the character reaches it.
- `frame:GetScaledRect()` gives the rectangle times the frame's effective scale, as in game. Layouts built on it (Blizzard's action bars, `ResizeLayoutFrame`) came out too large by one over UIParent's scale, so the default UI's bars sat apart.
- A button's normal, pushed, disabled and highlight textures that `SetNormalAtlas` or `SetNormalTexture` makes fill the button, as in game; they had no size (the default UI's micro menu buttons showed no icons).
- `<MaskedTextures>` in XML masks the textures it names (`<MaskedTexture childKey="icon"/>`): action buttons' icons are masked and drawn over their slot art.
- `bar:SetStatusBarTexture("atlas-name")` takes an atlas by its name, as Blizzard's bars use it (the experience bar).
- A frame in XML with both `setAllPoints="true"` and its own `<Anchors>` is placed by its anchors and size, as in game: the player frame's resting "Z" sits at the portrait's top right instead of over the health bar.
- Textures snap to the pixel grid unless `SetSnapToPixelGrid(false)` or `snapToPixelGrid="false"` says otherwise, as in game: `IsSnappingToPixelGrid()` answers true and `GetTexelSnappingBias()` 0.3 at first, and screenshots draw their edges on whole pixels. XML's `horizTile`, `vertTile` and `texelSnappingBias` attributes are read too.
- Text with a named colour (`|cnNAME:text|r`, as chat links write it) shows and measures only its text; it showed part of the colour's name.
- `font:CopyFontObject(other)` copies the other font's file, height, colours and shadow, as in game: Blizzard's chat frames lost their font when they made it their own.
- An animation group with `setToFinalAlpha` keeps its alpha animations' end values when it finishes, so `GetAlpha` on their regions reads them, as in game; `flipBookRows`, `flipBookColumns` and `flipBookFrames` in XML are kept too.
- `GetBindingText(key, 1)` shortens the modifiers as the action bars show them (`s-1`, `c-2`), so Blizzard's hotkey labels in tests and screenshots read as in game.
- Textures from XML templates (`UIPanelButtonTemplate`'s and others') now get their `<TexCoords>` and `alphaMode`, as in game: `GetTexCoord` and `GetBlendMode` give what the template sets.
- The HTML coverage report of a workspace showed no source and took the name of the last addon in it: it now shows each file's source and the root package's name.
- Code in a branch your build removes (`if build.debug then … end` in a release, `if flavor == "vanilla" then … end` in another flavor) is no longer checked, as documented: it may use what that build doesn't have, such as an import under `@if(build.debug)`.

## 0.9.8 (2026-10-24)

### New

- **Function overloads**: a top-level function can declare several signatures before its implementation, as a class method can: `overload function find(id: number): Item?`, `overload function find(name: string): Item?`, then `function find(key: number | string): Item?`. Callers see only the overloads; `export overload function` exports them. A signature with no implementation right after it is E3047.
- A script handler set on an instance of your widget class gets that class: in `toggle:SetScript("OnClick", function(self) … end)` with `class Toggle extends Button`, `self` is a `Toggle`, so its fields are typed (it was a `Button`). The same goes for every method of the game's classes that takes or gives `Self`.
- `keyof T` and `T[K]` types, as in TypeScript: `function get<K extends keyof Defaults>(key: K): Defaults[K]` gives each setting its own type, and a key that isn't a field of `Defaults` is an error (E2014).
- `SetScript` and `HookScript` know what the game passes each script: in `frame:SetScript("OnUpdate", function(self, elapsed) … end)`, `self` is the frame and `elapsed` a number, for every script with known arguments (`OnClick`, `OnEnter`, `OnValueChanged`, `OnKeyDown`, …).
- W2063 reports values that are `any` without anyone writing it: a parameter nothing gives a type, or a local whose value is `any`. It is off unless you turn it on (`"check": { "lints": { "W2063": "warn" } }`), for projects that want `any` only where it is written. It also reports a generic type written without its type arguments (`Box` for `Box<T>`), which makes them `any`. And a field or method your widget class (`class Toggle extends Button`) doesn't declare: the game's frames take any field, so it passed as `any`.
- `EventArgs<E>` works in your own functions, not only in `wowlua:events`: `function on<E extends EventName>(event: E, fn: (name: E, EventArgs<E>...) -> ())` gives `on("UNIT_HEALTH", function(name, unit) … end)` the event's argument types, and `function send<M extends MessageName>(name: M, ...: EventArgs<M>...)` checks the values sent against `declare message`. Before, it was `any`.
- A widget class can extend `FontString`, `Texture`, `Line` or `MaskTexture`: build it on the region its frame makes with `MyLabel.adopt(frame:CreateFontString(), …)`.
- `MyButton.adopt(frame, …)` builds a widget class on a frame that already exists, such as the buttons a secure group header makes, instead of creating a new one: your constructor runs on that frame and your `@script` handlers are set.
- `@deferred` on an interface method's callback parameter (`function on(name: string, @deferred fn: Handler)`) tells the load-order check that every implementation calls it later, so a callback registered through that interface at load time no longer makes files depend on each other.
- `wowlua:reflect` is typed as documented: `reflect.isInstance(v, Dog)` narrows `v` to `Dog`, `reflect.classOf(dog)` gives `ClassOf<Dog>?`, and `reflect.enumFrom(Direction, raw)` gives `Direction?` (`reflect.enumEntries` gives the members as `Direction`). Before, they were `any` and `boolean`. Your own generic functions can do the same: a parameter `ClassOf<T>` now takes `T` from the class or enum passed.
- **Parameter properties**: a constructor's parameter can declare a field, as in TypeScript: `constructor(private sink: Sink = printer, public readonly name: string)` makes `self.sink` and `self.name` and sets them from the arguments. A field declared twice is now an error (E3046).
- The standard library reads what the game gives without trusting its type: `secret.asString`, `asNumber` and `asBoolean` read a value typed `unknown`; `errors.try(fn, ...)` and `errors.tryMethod(obj, name, ...)` call a game function a client may lack, quietly; `table.field(t, "a", "b")` reads through values that may not be tables; `table.weakKeys()` and `weakValues()` make typed weak tables; `frames.find(name)` and `frames.asButton(v)` (and the other widget kinds) find the game's frames; `frames.keepAway(frame)` keeps one out of sight while it stays shown. `format.money(c, { short = true })` gives "12g 5s 3c", and `mock.partial({ … })` makes a typed fake record for a stub.
- `errors.tryValue(fn, ...)` calls a game function a client may lack, quietly, as `errors.try` does, and keeps its result type: `errors.tryValue(C_TradeSkillUI.GetRecipeInfo, id)` is a `TradeSkillRecipeInfo?`, and its arguments are checked. `secret.isNumber(v)` and `secret.isString(v)` narrow a value to a number or string that isn't secret.
- `table.list(v)` walks a list the game gives as `unknown` without a cast (`for _, x in ipairs(table.list(v))`), and `format.ago(seconds)` says how long ago: "5 min ago", or with `{ long = true }` "3 days ago".
- `wowlua:chat` opens the player's chat line: `chat.whisper(name)`, `chat.insertLink(link)` (as a shift-click; a new line when none is open) and `chat.open(text)`, through the game's own chat code on every client. `unit.invite(name)` invites a player to your group.
- `secure.overlay(button)` puts a secure action button over one of your own buttons, for what only a secure click may do (a slash command, a click on one of the game's protected buttons): `overlay.set("type1", "macro")`, `overlay.show()` (or `overlay.show(row)` over another frame, such as the row under the mouse), `overlay.hide()`. It is anchored only while shown, so your window never turns protected and still opens in combat.
- Restyling the game's frames: `frames.textures(f)`, `frames.fontStrings(f)` and `frames.children(f)` give typed lists, `frames.stateTextures(button)` a button's state art, and `frames.rows(list)` the rows one of the game's lists shows (an object pool or a scroll box). `events.onRegistry(name, fn)` listens to Blizzard's `EventRegistry` callbacks, with error isolation and a subscription to cancel.
- `chat.whisperBnet(accountName)` and `unit.inviteBnet(gameAccountID)` whisper and invite Battle.net friends, and `chat.filter("CHAT_MSG_SYSTEM", fn)` hides the chat lines `fn` returns true for, through the game's own filters (an error in `fn` is reported and the line shows; cancel the subscription to remove it).
- `frames.mapPins(WorldMapFrame, "QuestPinTemplate")` lists the pins one of the game's maps shows of a template, as frames.
- `wowlua:chat` finds the game's chat windows, typed: `chat.windows()` (the numbered ones, then the whisper windows), `chat.docked()` (in the dock's order), `chat.window("ChatFrame3")`, `chat.editBox(w)`, `chat.isTemporary(w)` and `chat.conversation(w)` (a whisper window's chat type and player).
- `table.listAt(t, key)` and `table.recordAt(t, key)` give the list or record at `t[key]`, made and stored there when it is missing: `table.insert(tbl.listAt(saved, "errors"), text)` adds to a list kept in saved variables read as `unknown`, without a cast. `frames.keyed(frame)` gives the widgets a frame holds in its own fields, by key (`frame.ScrollBox`), for reading or restyling the game's frames.
- `mock.tooltipLines(tip?, right?)` gives the lines a tooltip shows in a test (its left texts, or the right ones), and `mock.sentAddonMessages()` is typed: each message's `prefix`, `message`, `chatType` and `target`.
- `mock.textOf(label)` gives the text a font string, button or edit box shows in a test, `""` when it has none.
- In tests, more of the game's widget methods do what they do in the game: `frame:Raise()` and `frame:Lower()` change the frame level, `editBox:HighlightText()` selects text that `editBox:Insert(text)` and `mock.type` then replace (typing used to append), `font:CopyFontObject(other)` copies the font, `AdjustPointsOffset` moves the anchors, and `ClearModel`, `ClearNormalTexture`, `ClearText`, `ClearParentKey`, `ResetTexCoord` and `StopAnimating` undo what was set. `SetMerchantFilter`, `SetGuildRosterSelection` and `TaxiRequestEarlyLanding` work too instead of failing as not mocked.
- Tests can target as the player does: a keybinding or secure button calling `TargetNearestEnemy`, `TargetNearestFriend` and the other tab-targeting functions cycles the units in range, nearest first; `TargetLastTarget`, `AssistUnit`, `FocusUnit`, `CancelUnitBuff` and `CancelSpellByName` work too. An edit box keeps the lines `AddHistoryLine` adds, and `mock.pressKey("UP")` brings them back; the arrow keys run `OnArrowPressed` and move the cursor.
- No game function fails as "not mocked" in tests anymore: auto attack (`StartAttack`, `StopAttack`), `SetPartyAssignment`, `SendSystemMessage`, money on the cursor (`PickupPlayerMoney`, `GetCursorMoney`), `TargetLastEnemy`, `Sign` and the rest have behaviour, and what the test client doesn't draw or keep (models' cameras, the browser, housing, movies) answers the game's empty values. `ClearAttributes`, `ClearScripts`, `RemoveAnimations` and `LockHighlight` work as in the game.

### Changed

- **The game's API is typed throughout**: the about 3,000 functions per game version that were `any` (Blizzard's UI functions such as `StaticPopup_Show` and `CreateDataProvider`, legacy C functions such as `C_Garrison.GetFollowers` and `C_PetJournal.GetPetInfoByIndex`, mixin methods) now have their parameters and results, from warcraft.wiki.gg's API pages and from Blizzard's own UI code; globals such as `NUM_BAG_SLOTS` and `ACHIEVEMENT_YELLOW_BORDER_COLOR` have their types. What no source tells is `unknown` instead of `any`: you can pass it anything, and check what it gives you before using it. A mistake in a call to one of them is now an error where it passed before.
- A class's `overload function` signatures are what callers see now (they saw the implementation), and the implementation must accept each one (E3044), as documented.
- More of the game's API is typed as the game answers: `GetAchievementInfo(categoryID, index)` gives the achievement's values (it gave none), its month, day and year can be nil, `GetChatWindowMessages` gives every message group, and `fontString:GetText()` and a button's `GetText()` are `string?`, because a fresh one has no text. Code that used their result as a string now has to handle nil.
- `CreateFrame("Browser")` gives a `Browser` (and `"Checkout"` a `Checkout`) on the game versions that have them; it gave a plain `Frame`. `frames.asBrowser(v)` reads one of the game's browsers (`HelpBrowser`) as a `Browser`.
- More game functions that were untyped have their types: `Clamp`, `Round`, `Lerp`, `CountTable`, `UnitAura`, `UnitBuff`, `FindBaseSpellByID`, `CombatLogGetCurrentEventInfo` and others, from warcraft.wiki.gg or from how another game version declares them.
- The game's own functions that nothing documents are typed from what the game itself answered when probed (`HasInboxItem(messageIndex, attachIndex)`, `GetPlayerTradeCurrency()` two numbers), or by their names (`IsChatAFK()` a boolean, `GetNumFlyouts()` a number); `CombatLogGetCurrentEventInfo()` gives the combat log's eleven base values typed.
- `UnitAura`, `UnitBuff` and `UnitDebuff` give their values typed (name, icon, count, …), and Blizzard's utility tables have all their functions: `AuraUtil.UnpackAuraData`, `AuraUtil.ForEachAura` and the others where only some were declared.
- `hook`, `hookScript` and the test decorators (`@test`, `@skip`, `@only`, `@flavors`, `@cases`, `@expectError`, `@beforeEach`, …) are typed instead of `any`: `hook(name, fn)` and `hook(target, name, fn, opts?)` take the function, `@hook(name)` gives the decorator, and a mistake in their arguments is an error. `jobs.start`'s function may return anything, and a function wrapped with `@outOfCombat` returns nothing (its call may wait for combat to end).
- The standard library takes and gives `any` in fewer places: `mock.click`, `script`, `hover`, `typeText`, `drag`, `slide`, `dragTo`, `sizeBy`, `wheel` and `protect` take frames (a `nil` frame fails the test with "mock.click: no frame"), `mock.frames()` gives `ScriptRegion[]` and `mock.defineTemplate`'s function gets a `Frame`; `serialize.decode` and `importString`, `reflect.getClass`, `superclass` and `classes` give `unknown` (check it before you use it); `debug.measure`, `errors.callIn` and `errors.callOwned` keep the function's argument and result types, and `debug.stats()` its entries' fields; values only passed on (`log.info(...)`, `events.send`, `errors.report`, `table.equal`, `mock.fireEvent`, an owner, …) are `unknown`.
- An addon that lists another addon of its workspace in `addon-dependencies` sees that addon's `@global` API with all its types, as that addon has them (a value without an annotation, a class or an enum was `any`): `wowlua check` reads the other addon's sources with yours, without building them into yours or reporting their problems. You can import its types (`import type UnitFrame from "suuui/UI/UnitFrame"`); importing a value from it is E1041, as its modules aren't part of your addon.
- A global made with `@global` has its value's type where your other files read it (it was `any`).
- A value typed `unknown` stays `unknown` inside once you check its kind: after `type(v) == "table"`, `v.name` is `unknown` (read it with `secret.asString` or check its type), and after `type(f) == "function"`, `f(...)` gives `unknown`. Before, both gave `any`, so a mistake there went unnoticed. `local ok, err = pcall(f)` with an `f` that returns nothing gives `err` as `unknown` too.
- Font strings in tests break text into lines as the game does (measured in the game): also after a hyphen, a word too wide for the line cut between characters, `GetNumLines()` counting every line (also with word wrap off or beyond `SetMaxLines`), and text held to fewer lines ending in an ellipsis, with `GetStringWidth()` the width of what shows. `IsTruncated()` answers. Kerning is known at more sizes.
- `local o = opts or {}` keeps the type of `opts` (an `Options?` gives an `Options`), as do `list or {}` and `x ?? {}`: the empty table no longer turns its fields into `any`.
- A class's fields and methods typed with a `typeof` alias (`type Api = { UnitClass: typeof(UnitClass) }`, `api: Api`) have its type inside the class's methods, where they were `any`.
- `select(n, …)` with a number written as the index gives the types of the values from that one on: `select(2, f())` is `f`'s second result, where it was `any`.
- A generic function's result type comes from a function you pass it when nothing else gives it: `local ok, name = pcall(function() return unit.name end)` types `name`, where it was `any`.
- `group:CreateAnimation("Alpha")` gives an `Alpha` (and each other animation type its own), so its methods are checked; it was untyped.
- Reading a record with a key typed `keyof` it (`colors[k]` with `k: keyof Colors`) gives that field's type, where it was `any`.
- In a generic function or class, a value whose type is a type parameter with a constraint has the constraint's fields and methods: with `B extends Frame`, `b:GetWidth()` is a `number`, where it was `any`.
- A generic function keeps the type of a value you pass it when that value already has one: `assert(tokens[k])` with `tokens: { [string]: Token }` is a `Token`, not a `string`. A literal written as the argument still widens (`id("x")` is a `string`).
- A value typed as two shapes at once, such as `number[] & { hex: string }`, reads `c.hex` as a `string` and `c[1]` as a `number`, where both were `any`.
- `local p = cache[key]; if not p then p = { seen = {} } end` gives `p.seen` the type of the cache's `seen` field, where the empty table made it `any`.
- Calling a method a record type doesn't declare, on a record with an indexer (`m:Setting("x")` with `{ Get: …, [string]: unknown }`), calls the indexer's value: an `unknown` there is an error until it is narrowed (E2004), where the call was `any`.
- A function passed where a function with `...` parameters is expected types its parameters from them: in `text:gsub("(%w+)=(%w+)", function(key, value) … end)`, `key` and `value` are strings, where they were `any`.
- W2063 (when turned on) also reports a field one of the game's frames doesn't declare, read or called (`button.owner`, `tooltip:AppendInfo()`): it is `any`. Give the value a type that has it (`Button & { owner: Frame? }`), or read it with `frames.keyed` or `table.field`.
- A script handler set on a frame typed with fields of your own (`local b = CreateFrame("Button") :: Button & { owner: Frame? }`) gets that type as `self`: `self.owner` is typed in `b:SetScript("OnClick", function(self) … end)`, where it was `any`.
- `pcall(CreateFrame, "ModelScene", nil, parent)` types the frame (the overload the arguments match), `select(i, ...)` with a variable `i` keeps the values' type, and `reflect.isInstance(SuuUI.GetModule("x"), MyModule)` narrows to `MyModule` though the module's declared type is unrelated; all three were `any` or unusable.
- `local p = x :: FramePoint` keeps `FramePoint` (and `local v = t?.field` the field's type), where the local widened it to `string`.
- A value typed `unknown` is `false` or `nil` where it is falsy: `x and true or false` is a `boolean`, and `if not x then` knows `x` is `false` or `nil`.
- The game's transmog info (`ItemTransmogInfo`, as `C_TransmogCollection.GetCustomSetItemTransmogInfoList` gives it) has its `appearanceID`, `secondaryAppearanceID` and `illusionID`.
- `typeof(x)` in a function's parameters and results has `x`'s type: `local function hex(k: keyof typeof(colors))` takes only the colours' names and `colors[k]` is typed, where both were `any`.
- `local w = cache[key]; if w == nil then w = false end` keeps `w` as the cache's `T | false`, where `false` became `boolean` and `cache[key] = w` was an error.
- A record type that refers to itself (`type Entry = { name: string, members: Entry[] }`) types what it holds: `entry.members[1].name` is a `string`, where it was `any`.
- A type parameter with a constraint keeps a literal argument: `function f<K extends "a" | "b">(k: K): K` gives `"a"` for `f("a")`, where it gave `string` and reported that `string` doesn't satisfy the constraint.
- An error naming a very long union (such as `EventName`) shows its first members and how many more there are, instead of all of them.
- A function in a table you pass to a generic function gets its parameter types from the rest of the table: in `segmented({ options = { { value = 5, label = "5" } }, onChange = function(v) … end })`, `v` is the options' value type. Before, `v` needed an annotation (E2050). And `print(f(x))` no longer turns the result of a generic `f` into `any`.
- A local without an annotation that a loop assigns keeps its type in the loop and after it, where it was `any`: `local found = nil` set to an index in a search loop is a `number?` after the loop. Code that used such a local as if the loop had always set it now gets an error there (check it, or use `assert`).
- A function you write in `hook(…)` or `hookScript(…)` gets the types of what it hooks: in `hook(GameTooltip, "SetUnit", function(tip, unit) … end)`, `tip` is the tooltip and `unit` a string, and `hookScript(frame, "OnSizeChanged", function(self, w, h) … end)` types `w` and `h`. They were `any`.
- `import internal` of a module's `export function` gives it its type, where it was `any`.
- W1004 also warns about a `local function` with the name of another local in the same block: calls meant for the first one reach the second, also from inside it.
- Strict mode: reading a named field of a list (`list.label`) or a number key a record doesn't have (`art[1]` of `{ atlas: string }`) is an error (E2003); both read as `any` before. A list with named entries needs its type written: `{ [number]: string, label?: string }`. Reading a table that has no indexer with a key (`t[k]`) is still `any`, and W2063 now reports it.
- A local without a type annotation that a function changes keeps a type inside functions: `local count = 0` read in a callback that does `count = count + 1` is a `number`, a forward-declared `local update` is the function assigned to it later, and a flag saved and restored is a `boolean`. Before, they were `any` there, so mistakes with them went unreported; now they are checked, and W2063 no longer reports them.
- In a class's method or constructor, a function whose parameter is named `self` (`frame:SetScript("OnEnter", function(self) … end)`) now warns (W1004): inside it, `self` is the frame, not your instance, and `self.field` reads the wrong table. Name the parameter differently. Plain `function M:m()` code is unchanged.
- `assert` returns every argument it was given, as Lua's does, so `return assert(x, "message")` in a function that returns one value is now reported (too many values returned): it also handed the message to the caller, as a second value. Write `return (assert(x, "message"))`.
- A parameter's default can't read that parameter or a later one: in the Lua it compiles to, every parameter is in scope there and not set yet, so `function f(conf: Conf = conf)` or `constructor(private settings: Store = settings.store)` read `nil`, not the outer value wowlua checked them against. That is now an error (E1004); give the parameter another name. A function in a default may still use any parameter.
- The load-order check follows `MyClass.new(…)`: what the constructor (its default arguments included) and the field initializers read while a file loads now orders the files. Before, a default instance built at load could run before the module it reads, inside an import cycle, and fail in game with no warning.
- The load-order check follows your classes: a method called on `self`, or on an instance you made with `MyClass.new(…)` in the same file, is that class's method (or a subclass's override), so callbacks passed through your own classes no longer count as called at load. Before, such calls were unknown and could report a dependency cycle (E1014) or W1034 that wasn't real.
- When a generic call's result doesn't fit where it goes, the error names the call's type alone: `local b: boolean = id(5)` reports `number?`, not `nil | boolean | number`.
- A `readonly` field can only be assigned in its initializer or in its own class's constructor, as documented: assigning it in a method, or in a subclass's constructor, is now an error (E2010).
- A method replaced on a widget class after it is defined (`MyButton.refresh = newRefresh`, as a plugin might) now reaches the frames the class builds afterwards, its subclasses' too, as a plain class's instances see it. Frames built before keep the method they were given.

### Fixed

- A value written with `::` keeps its type in a table: `{ corner = "TOPLEFT" :: FramePoint }` has a `FramePoint` field, where it was a `string`.
- `frames.children`, `frames.textures` and `frames.fontStrings` work on a frame with many children or regions, such as `UIParent`; they crashed the game there.
- `if b.owner then b.owner:Hide() end` narrows `b.owner` when `b` is typed as two parts (`Button & { owner: Frame? }`), as it does for a record; it stayed `Frame?`.
- A type predicate narrows one of the game's frames to its type: after `if canDisable(f) then` with `canDisable(f: Frame): f is Frame & Disableable`, `f:SetDisabled(true)` is checked; it was `any`.
- `Browser` and `OffScreenFrame` frames have a frame's methods (`SetPoint`, `SetScript`, …); they had only their own.
- A class field typed by another file's alias that uses `typeof` (`api: UnitApi`, with `UnitApi = { UnitHealth: typeof(UnitHealth), … }` in another file) is typed in the class's methods; it was `any` there.
- A function taking an `EventName` (or another type of many names) no longer stops the development build from loading ("chunk has too many syntax levels"): its argument check is now a single lookup.
- A value of several types at once fits a type of some of them: `A & B & C` is an `A & B`, where only a single `A` was accepted. The game's chat windows (`ChatFrame1`) now fit `ScrollingMessageFrameMixin & Frame`.
- `CreateFrame("ScrollingMessageFrame")` gives a message frame: `AddMessage`, `SetFading`, `ScrollToBottom`, `GetScrollOffset` and the rest are typed, and so are the same methods of the game's chat windows (`ChatFrame1:GetNumMessages()` is a `number`). It was a plain `Frame` without them, and the chat windows' methods took and gave `any`.
- `ItemLocation:CreateFromBagAndSlot(bag, slot)` gives an item location the game's functions take (`C_AuctionHouse.IsSellItemValid`, `C_Item.GetItemName`, …); it was a type of its own that none of them took.
- `date("*t")` gives the time's parts (`year`, `month`, `day`, `hour`, `min`, `sec`, `wday`, `yday`, `isdst`) and `date("%H:%M")` a string; both were `any`.
- W2062 warns about `local x, y = pos and pos:GetXY()`: an `and` or `or` keeps only one of the call's values, so `y` is always `nil`.
- In strict mode, a name the `string` library doesn't have (`s.message`, `s:nope()`) is an error (E2003); it read as `any`. So is a named entry in a table literal where a list is expected (`{ class = "X", "Y" }` for a `string[]`), which was dropped without a word.
- A class field typed with `typeof(…)` (`map: typeof(WorldMapFrame)? = nil`) has that type; it read as `any`.
- In tests, `GetItemInfo` gives an item defined with `mock.defineItem` its link (it gave none, so `item.get` found nothing for it).
- `wowlua fix` crashed before doing anything. It works again; migrating `wowlua.json` to the current schema is now `wowlua fix --migrate`, since `--manifest <path>` names the manifest for every command.
- A class extending a class you imported with `import type` (`class Slot extends ItemSlot`) is now an error (E3008): it checked clean and failed when the addon loaded. Import the class itself (`import ItemSlot from …`).
- `C_DurationUtil.CreateDurationTextBinding()` gives a typed binding (`DurationTextBindingObject`: `SetDuration`, `SetEnabled`, `SetFormatter`, …), where it was `any`, and the rule and abbreviated number formatters (`C_StringUtil.CreateNumericRuleFormatter()`, `CreateAbbreviatedNumberFormatter()`) are `NumericFormatter`s, so they can be passed as an aura button's text formatter or a binding's.
- The development build's argument check of a game object type (`DurationObject`, a colour) now takes the engine's objects: they are userdata, which it refused ("DurationObject? expected, got userdata").
- Using `self` in the arguments of `super(…)`, also inside a function written there, is now reported (E3001): such a function may run before `self` is your new instance (a widget class's frame doesn't exist yet), so it read the wrong table.
- `fontString:SetFormattedText(format, ...)` accepts secret values among its arguments, as the game does (a target's name in a dungeon).
- A field added to a table inside another (`API.UI.Button = button` after `API.UI = { … }`) is now part of the table other files import: they read it typed, where they got `any`, and a misspelled field there is an error.
- `for k, v in pairs(t)` over a record type with an `unknown` indexer (`{ name?: string, [string]: unknown }`) is no longer refused (E2001).
- Strict mode: a field your constructor sets in every branch of an `if … else … end` counts as set (E2052 said it wasn't), as does one set in a `do` block.
- Strict mode: after `self.icon = parent:CreateTexture()`, calling a method on the field (`self.icon:SetTexture(…)`) no longer makes the next line's `self.icon` "may be nil" again. A call that gets a field's table can't replace the field; only calls that get the table holding it forget what you set.
- A WoW function with several forms (`SetTexCoord`) accepts a last argument that gives several values, as Lua passes them: `tex:SetTexCoord(unpack(coords))` was refused (E2012).
- `Texture:GetTexture()` can give a number, the file ID of a texture set by one, as in the game; it was typed as a path only.
- A cast of an optional value to a supertype of what it holds (`w.tabs :: Button[]` for a `TabButton[]?`) is no longer refused (E2015): a cast now also compares the value's type with its `nil` left out.
- E2052 (a field not assigned in the constructor) says so when the field is assigned, but only after a call of one of the class's own methods on `self`, and names that call; before, it said the field was not assigned at all.

## 0.9.7 (2026-10-23)

### New

- A new warning, W2062: reading more values than a function of yours can give, which are always `nil`. wowlua counts what each of its `return`s gives, even when it is declared `...any`, and warns on `local a, b, c = f()` or `select(5, f())` past that. It checks your `local function`s, your module functions, the functions you import from your other files, and the methods of a file-level table (`function M:Load()`) called as `M:Load()`, `M.Load()` or `self:Load()`, wherever in the file they are defined. A common case is a `pcall` helper that returns `a, b, c, d, e, f, g, h`: values 9 and up are lost. To pass every value on, return them through `...`. It found two such bugs in SuuUI.
- Tests: `mock.drag(frame, dx, dy, frames)` drags over that many frames, so code that follows the mouse in `OnUpdate` while dragging runs as it would in the game. The mouse now starts on the dragged frame and moves with it (`GetCursorPosition`).
- Tests: `anything` and `ofType("table")` from `wowlua:test` match any value (but `nil`), or any value of a type, inside `toEqual` and `toHaveBeenCalledWith`: `expect(onShow).toHaveBeenCalledWith(anything, "TOOLTIP")`.
- Tests: the encounter timeline keeps your addon's timers (`C_EncounterTimeline.AddScriptEvent`), as WoW Forever does even with its own timeline off: they are listed, readable (`GetEventInfo`, `GetEventState`, `GetEventTimeRemaining`), can be paused, resumed, finished or cancelled, and end when their time runs out, with the timeline's events.
- Tests: `mock.postLFGListing(createData)` lists your character in the group finder, as the game's own listing panel does (the listing arrives a moment later with `LFG_LIST_ACTIVE_ENTRY_UPDATE`), and `mock.delistLFG()` takes it down again. Your addon's own `C_LFGList.CreateListing` is blocked, as in the game.
- Tests: put a group member or a pet on a creature's threat list with `mob:setThreat(value, member)`. `UnitThreatSituation` and `UnitDetailedThreatSituation` then give each of them their status and percentages as the game does: the one the creature attacks holds it, and someone above them is about to pull. `UNIT_THREAT_SITUATION_UPDATE` tells each change. Before, only your own threat could be set, always as the holder.

### Fixed

- Tests: a frame anchored upside down (its top below its bottom, or its right edge left of its left one) has a size of 0, as in the game, instead of a negative size.
- Tests: a part stack dropped on a full stack of the same item swaps places with it, as in the game; before, nothing happened.
- Tests: an accepted quest is watched only while the "auto quest watch" setting (`autoQuestWatch`) is on, as in the game, and a watch you remove stays removed.
- Tests: `C_GuildInfo.GetMOTD()` (also named `GetGuildRosterMOTD()`) from your addon in combat is blocked, as in the game ("Interface action failed because of an AddOn"). Read the message of the day before the fight, or from `GUILD_MOTD`.
- Tests: chat windows keep what Blizzard's chat code or your addon sets (`SetChatWindowName`, `SetChatWindowSize`, colour, alpha, shown, locked, docked, saved position and size), and `GetChatWindowInfo` answers it, as in the game. Before, the setters did nothing.
- A function with two parameters of the same name and types (`function(_: number, _: string)`) no longer fails its runtime check on correct calls: the first `_` was checked against the second's value.
- `wowlua test --coverage` no longer reports the closing line of a multi-line `return f({ … })` as not run.
- `GetCursorInfo()` gives the cursor's kind (`"item"`, `"spell"`, …) and its details to the checker. It was declared without results, so strict code had to read it through `any`.
- Tests: `ClearPoint("TOPLEFT")` removes just that point, as in the game. Before, it did nothing, so a Blizzard dropdown menu that opens upward near the bottom of the screen kept both points and came out upside down.
- Tests: `IsMouseOver` measures the mouse against the frame, as in the game: its offsets (`IsMouseOver(12, -12, -24, 24)`) grow or shrink the area, and a child sticking out of its parent is not over the parent. `mock.hover(frame)` and `mock.click` put the mouse on the frame (`GetCursorPosition` follows), and `mock.hover(nil)` takes it off every frame. Before, `IsMouseOver` only asked whether the hovered frame was the frame or one of its children.
- Tests: an item put on a part stack of the same item in your bags (`C_Container.PickupContainerItem` onto it) stacks onto it, as in the game; whatever doesn't fit stays where it was. It used to stay on the cursor, so a bag sort that puts part stacks together failed in tests.
- Tests: a frame that holds a secure (protected) frame is protected too, as in the game: `IsProtected()` gives `true, false`, showing, hiding or moving it from your addon in combat is blocked, and your secure snippets may resize or move it in combat (Blizzard's spells window among them). It used to count as a plain frame.
- Tests: `C_SpellBook.PickupSpellBookItem` from your addon in combat is blocked ("Interface action failed"), as in the game; out of combat it still picks the spell up. To let players drag spells in combat, pick them up through Blizzard's secure drag template (`SecureHandlerDragTemplate` with an `_ondragstart` that returns `"spell", spellID`).
- Tests: anchoring a secure (protected) frame to a texture or a font string fails with the game's error ("Cannot anchor protected frames to regions"), as it does in the game even out of combat. It used to work in tests.
- Tests: a frame whose alpha was set from a secret value keeps reading its alpha back as a secret, as in the game, even after you set a plain alpha. Code that reads `GetAlpha()` again later (a fade from the current alpha) now fails in the test as it does in the game.
- `wowlua test --coverage` with a filter (`wowlua test --coverage Units/Threat`) no longer fails on the coverage minimums in `wowlua.json`: they are for the whole suite, and a filtered run's totals still count every file. It used to fail even when all its tests passed.
- Tests: a group member logging in or out (`member:setOnline(false)`) now sends `UNIT_CONNECTION`, for their target token too, as the game does. Only the roster update came before.
- Tests: a spell your character learns from a trainer is known afterwards, as in the game: `IsPlayerSpell` and `C_SpellBook.IsSpellKnown` say so. They kept answering as before the training.
- Tests: your addon's tooltips show in combat, as in the game. `GameTooltip:SetUnit`, `SetSpellByID`, `SetItemByID` and the other setters gave an empty tooltip in a fight because `C_RestrictedActions.CheckAllowProtectedFunctions` refused your addon on any frame; it now refuses only on a protected one (a secure button, UIParent).
- Tests: an edit box lets go of the keyboard when it is hidden (or a parent of it is), as in the game. It kept the focus, so keys pressed later in the test went into the hidden box instead of opening windows with their key bindings.

## 0.9.6 (2026-10-22)

### New

- **Collections in tests**: `mock.setMounts`, `mock.setToys` and `mock.setAppearances` give the account its mounts, toys and collected appearances, and a world profile can hold them (`mounts`, `toys`, `appearances`). The mount journal, the toy box and the wardrobe then answer from them as the game does (their filters, search, favourites and events, recorded from the game), so a collections window can be tested without stubbing every journal call. `/stdtest snapshot` records them from your character.
- Tests: choose the machine the game runs on with `"test": { "platform": "windows" }` in `wowlua.json`, or `config({ platform = "windows" })` in one test file. Key names (`GetBindingText`: "Delete" on Windows, "Del" on a Mac), graphics and sound answers and `IsMacClient`/`IsWindowsClient` follow it. The Mac stays the default.
- Tests: choose the screen the game draws on with `"test": { "screen": { "width": 2560, "height": 1440 } }` in `wowlua.json`, or `config({ screen = { ... } })` in one test file, with an optional `dpiScale` and `uiScale` ("Use UI Scale" on). UIParent's size and scale, `GetScreenWidth` and `GetPhysicalScreenSize` follow it. The default is 1920 by 1080.
- Tests: `mock.setField(t, key, value)` sets any field, `nil` included, until the test ends, and puts it back untainted as `mock.stub` does. Taking a frame or a game API away with an assignment instead leaves Blizzard's field tainted for the rest of the file.
- A new warning, W2061: `a and nil or b` (or `false` in the middle) always gives `b`, since the `nil` makes the `or` take over. Write an `if`, or `not a and b or nil` when `b` is never `nil` or `false`. It found three such bugs in real code.

### Changed

- Tests: `mock.drag(frame, dx, dy)` and `mock.sizeBy(grip, dw, dh)` move by screen units, as `GetCursorPosition` counts them: a distance in the frame's own units times its `GetEffectiveScale()`. Since UIParent now has the screen's UI scale (0.71 by default), a test that dragged by frame units moves the frame further than before: multiply its distances by the frame's effective scale.

### Fixed

- The dev console's error list: clicking an open error closes it again (it stayed open).
- Tests: `C_QuestLog.GetQuestsOnMap` lists the quests in your character's log, as in the game. It listed quests of the character wowlua was recorded with, which your test's character didn't have (no title, not in the log).
- Tests: a table you pass to `mock.fireEvent` or `mock.fireUnitEvent` (`{ isFullUpdate = true }`) reaches Blizzard's code as the game's own would, without your addon's taint. Blizzard's buff frame no longer errors in combat ("Auras cannot be accessed when secret while tainted") after a test fires `UNIT_AURA`.
- Tests: talents open at level 5 as in the game: `C_SpecializationInfo.CanPlayerUseTalentUI()` and `CanPlayerUseTalentSpecUI()` follow your character's level, so Blizzard's spells window opens its Talents tab for a character of level 5 and up. They stayed "available at level 5" whatever the level.
- Tests: a group made with `mock.group:add` is a group you made yourself, not a dungeon finder's: `IsInGroup(LE_PARTY_CATEGORY_INSTANCE)`, `IsInRaid(LE_PARTY_CATEGORY_INSTANCE)` and `GetNumGroupMembers(LE_PARTY_CATEGORY_INSTANCE)` say none. They ignored the category, so an addon picked `INSTANCE_CHAT` for its party messages and they were refused.
- Tests: `UnitFullName("player")` gives your realm as its second value, as in the game, so your addon recognizes its own messages (sent as `Name-Realm`). It gave `nil`.
- Tests: worn gear can be given its durability in a strictly typed test: `mock.player:equip(slot, { id, durability, maxDurability })` (the fields were read but not declared).
- Tests: a button of yours made with `SecureHandlerClickTemplate` runs its `_onclick` snippet when clicked (`mock.click`), as in the game. Blizzard's handler failed with "Invalid 'self' frame handle" and the snippet never ran.
- Tests: text is as wide and as tall as in the game. `GetStringWidth`, `GetUnboundedStringWidth`, wrapping, truncation and `SetTextToFit` measure each character with the game's own fonts (Friz Quadrata, Arial Narrow, Skurri and Morpheus), at the size the game draws them on your test's screen. They used a guess per character, so text-sized frames and wrapped lines were off.
- Tests: `UIParent:GetScale()` and every frame's `GetEffectiveScale()` include the screen's UI scale as in the game (0.71 on a 1920 by 1080 screen; it was 1). A frame that ignores its parent's scale (`SetIgnoreParentScale(true)`) or has no parent is now placed, sized and measured as in the game: one at UIParent's scale lines up with UIParent and its text is as wide.
- Tests: every atlas of the game is known, as the game has it (its own tables): `C_Texture.GetAtlasInfo` gives its size, file, texture coordinates, tiling and `rawSize`, `C_Texture.GetAtlasExists` tells, and a texture set with `useAtlasSize` takes its size. An atlas the game lacks gives nothing, as in the game; before, any atlas wowlua had not recorded was a 64 by 64 whole texture, and Blizzard's quest log errored ("Division by zero") on one sized 0.
- Tests: map positions match the game's (`C_Map.GetMapPosFromWorldPos` with an override map, Azeroth's world map, `GetWorldPosFromMapPos`), and the game's second Eastern Kingdoms and Kalimdor maps (1463, 1464) exist.
- Tests: `C_GameRules.IsGameRuleActive` answers every game rule as the game does, and the artifact ranks cost what they do in the game up to rank 10.
- Tests: some errors read as the game words them: a `CreateAbbreviateConfig` divisor that is not a power of ten, and infinity passed to a widget's number (on Windows "must be a finite number").
- Tests: `C_TransmogCollection.GetAppearanceSources(appearanceID)` without a category gives the appearance's sources, as in the game (it gave nothing), and a source has its item's name and quality once the item is loaded.
- Tests: a key bound to a button with `SetBindingClick` or `SetOverrideBindingClick` clicks it once, as in the game: only for the clicks it registered (by default the left button's release). It clicked on both the key's press and release, so a toggle opened and closed at once.
- Tests: a model's or actor's `GetItemTransmogInfoList()` has an entry for every slot, so Blizzard's dressing room no longer errors ("attempt to index local 'mainHandInfo'").
- Tests: `mock.slash` runs Blizzard's own slash commands (`/inspect` and the others the game keeps in its own lists), which it silently skipped: with Blizzard's UI the line is typed into the chat and sent, as you do in the game, so an unknown command also gets the game's help line.
- Tests: `GetText(token, gender)` gives the global string by its name (a woman's form for gender 3), as in the game; it gave nothing.
- Tests: `mock.spawnUnit` and `mock.setPlayer` take `healthMax` and `powerMax` as declared (they were ignored: the unit's maximum was its current health). The types now know every unit field the engine reads (`factionGroup`, `pvp`, `classification`, the creature's type and family) and every unit method (`joinGroup`, `loot`, `openTrade`, `setInspect`, `setThreat`, `useSpell`), so strict tests can use them.
- Tests: an inspected player's gear has its item ID, icon and quality (`GetInventoryItemID`, `GetInventoryItemTexture`, `GetInventoryItemQuality`), not only its link.
- `wowlua test --coverage` no longer crashes with "internal compiler error: stale handle" when code it counts (a Blizzard frame's or your addon's) is thrown away during the run.
- An internal compiler error prints where it happened when `RUST_BACKTRACE=1` is set, for the bug report.

## 0.9.5 (2026-10-21)

### Changed

- Fewer false warnings: a local in a test may reuse the name of a test or a `@beforeEach` function (W1004), since nothing calls those by name.
- Fewer false warnings: what your test files do to the game's API (taking `C_EventUtils` away and back, `_G[name] = nil`) no longer counts toward your addon's load order, so your addon's own reads of it are no longer W1034 or W1033.
- Fewer false warnings: the bundling warning W6001 now only flags code that takes a Lua file name from `debugstack` or `debuglocals`. Keeping a stack for an error report, or reading your addon's folder from it, works the same in a bundled build.
- Tests: an item from `mock.defineItem` is ready at once unless you give `cached = false`, a `delay` or `missing` (as the docs said: before, an item defined without options never loaded), and has item level 1 unless you give one.

### Fixed

- Tests: the auction house answers every query. A query sent while another was under way was never answered, so a search right after the house opened never came back.
- Tests: each `mock.defineAuctionHouse` starts a fresh auction house, so purchases, search results and posted auctions no longer carry over from an earlier test (two auctions could share an ID, and cancelling one removed both).
- Tests: changing an item key from the auction house (for a sell search) no longer changes the house's own data.
- Tests: a Shift-click counts as a modified click (`IsModifiedClick("CHATLINK")`), so Shift-click linking works as in the game.

## 0.9.4 (2026-10-21)

M9 so far: faster filtered test runs for large suites, found while
continuing SuuUI's unit tests on 0.9.3. The language server, the VS Code
extension and the milestones after M9 are planned; see the
[roadmap](spec/roadmap.md).

### Changed

- `wowlua test` with a filter loads only the test files whose path or source contains it (a test's name is written in its file), so a filtered run of a large suite takes seconds instead of loading every file's emulated client
- `wowlua test` runs `--jobs` test files at once when given (or `WOWLUA_JOBS`, `build.jobs`), else one a core

### Fixed

- `toHaveBeenCalledWith` lets a call leave out an optional argument the spied function takes (`spy("guildInvite")` for `(name: string, member: Member?)`), as a call of the function does, instead of E2007
- `wowlua test` with Blizzard's UI: wheeling the quest log no longer raises "Division by zero" (its bottom shadow's atlas size)

## 0.9.3 (2026-10-21)

M9 so far: what writing SuuUI's unit tests turned up in the test runner,
the mock library, the emulated client and the checker, and the emulator's
coverage report. The language server, the VS Code extension and the
milestones after M9 are planned; see the [roadmap](spec/roadmap.md).

### New

- The emulator's coverage report ([docs/emulator-coverage.md](docs/emulator-coverage.md)), generated by `cargo xtask coverage-report` and kept current by `cargo xtask check`: which API functions and widget methods the engine models, answers from recordings or from the documentation, how its answers compare with the client's, the rules still unverified, the known gaps and the in-game probes that would close them (S4)
- `wowlua test` takes several filters (`wowlua test Core/Util UI/Bar`): the files and tests matching any of them run
- `mock.group:remove(unit)` and `mock.group:leave()`; `C_PartyInfo.LeaveParty()` leaves the group a round trip later ("You leave the group.", `GROUP_LEFT`, the roster)
- E2060: `local a, b: any, any = …` (a local after an annotated one named after a type) is an error, not a third local named `any`

### Changed

- `wowlua check` type-checks the test side too (test files, mocks and helpers), as `wowlua test` compiles it
- `mock.errors()` lists the errors since the running test began (its `@beforeEach` hooks included), not every error since the file started
- `mock.click` sends the clicks the button registered for (`RegisterForClicks`, the XML's `registerForClicks`), down then up, as the client does: by default only the left button's up click, so a secure action button acting on the key down (`ActionButtonUseKeyDown`) acts
- `unit:setName` tells `UNIT_NAME_UPDATE` for the unit's tokens when the name changes (`{ quiet = true }`: not)

### Fixed

- `wowlua test` with one test file that does not compile shows its errors and runs the other files (the file fails the run unless a filter leaves it out) instead of running nothing
- `mock.fake` and `mock.stub` put the field back with its taint: a global the client set is secure again after the test, so Blizzard's code reading it later no longer runs tainted (and errors on secret values)
- The matchers compare two secrets by the values inside them (`toHaveBeenCalledWith(unit, mock.secret(true))`)
- `expect(nil).never.toBeShown()` (and the other widget matchers on a value that is not a widget) fails with "expected a frame, got nil" instead of an internal error
- `mock.stub` takes any table, widgets and objects included, without a cast
- A ticker due exactly at the end of `mock.advanceTime` runs in that advance, whatever fractions the clock moved by before
- `@cases` values are typed by the test's parameters, as arguments are (a literal fits a literal union)
- A module's local that only test files read through `import internal` is no longer reported unused (W1003)
- The emulated client: `OnSizeChanged` runs when a frame's size follows its anchors (a `SetAllPoints` child of a resized frame), `SetAlphaFromBoolean` sets the alpha, `SetVerticalScroll` and `SetHorizontalScroll` run `OnVerticalScroll` and `OnHorizontalScroll`, `SetIgnoreParentScale` works (`IsIgnoringParentScale`, the effective scale), `IsIgnoringParentAlpha` reads `SetIgnoreParentAlpha`, `SetTexture(file)` clears the texture's atlas, and a secret text's width is secret

## 0.9.2 (2026-10-20)

M9 so far: what porting SuuUI (a 137k-line UI replacement) to strict wowlua
turned up in the checker, the WoW API declarations, the standard library and
the tooling, a standard library safe with secret values throughout, and the
emulated client closer to the real one. The language server, the VS Code
extension and the milestones after M9 are planned; see the
[roadmap](spec/roadmap.md).

### New

- The emulated client answers 33,075 of the 33,727 calls the client answered in its full probe, and 25 of the 29 recorded scenarios replay line for line (combat, auradeath, inspect, legacy and mail2 among them; quest, profession, death and hearth within a few lines) (S4)
- The default camelot character leads a guild, as the recorded one does (ranks and rights, roster, bank, club); `mock.joinGuild`, `leaveGuild` and `defineGuildMember` choose another (S4)
- `/stdtest engine methodprobe` asks the client every widget method of every widget kind, as the full probe does for the API (S4)
- A field named by a string key may be optional: `{ ["not"]?: boolean }`
- A function over the 60-upvalue limit reads its excess imports through the module registry, as the spec describes, instead of failing with E5001
- `wowlua:callbacks`: `registry:off(name, handler)` cancels every subscription of a function, and `offAll(owner, name?)` only an owner's subscriptions to `name`; both checked against the event type (E8420)
- `wowlua:combat`: `defer(fn, key)`: calls with one key keep the first one's place in the queue, and only the latest function runs
- `wowlua:log`: `configure({ prefix, chatLevel })` sets the chat prefix of the default sink and `print`, and the lowest level the default sink writes to chat (`"off"`: none)
- `wowlua:secret`: `readable(v)` narrows to a present value that may be looked into (`Plain`): not nil, not a secret, and not a table whose security keeps addons out
- `wowlua:slash`: `Router:add(name, command, owner?)` (checked like the definitions, E8112), `remove`, `removeAll(owner)` and `commands()`; `router(defs, { order = "added" })` lists help in the order commands were added
- `wowlua:table`: `copy(t, { shared = false })` gives every nested table a copy of its own; `keys(t, less)` sorts by a comparator
- `wowlua:table`: a stable `sort` that never raises "invalid order function", `by` (order by a key), `order`, and the binary-search helpers `insertSorted` and `searchSorted`; secret elements and keys never reach a comparator and sort last
- `wowlua:collections`: `RingBuffer`, `Heap` and `LruCache`, which store secret values without reading them
- `wowlua:utf8`: `len`, `sub`, `truncate` and `chars` by characters, not bytes; a secret string passes `truncate` whole
- `wowlua:aura`: containers take `lazy` groups (added to the engine once `setGroupMax` gives them room), `exclude` spell IDs, a group's own `spacing`, `order` and `gap`, `setGroupFilter` and `setGroupSize` (buttons resized out of combat); `aura.hasContainers()`
- Spec: the unchecked cast (`local f: T = e :: any`) and `@unchecked` next to the runtime checks
- `wowlua:events`: `watchUnit(events, handler, owner?)`: unit events on one frame of the watch's own, pointed at other units with `setUnit(unit?, unit2?)` without subscribing again (`nil` unregisters); the handler gets the event name first
- `wowlua:events`: `offAll(owner, name?)` cancels only the owner's handlers of one event or message (a watch stops watching that event)
- `wowlua:errors`: listeners get `(msg, info)` with `info = { component?, owner?, stack? }`: the stdlib component, the owner of the failing handler (events, callback registries, hooks with `opts.owner`) and the stack, taken only when an error happens
- `wowlua:timer`: `repeating(sec, fn)`, a repeating timer with `start`, `stop`, `setRunning(running)` and `isRunning()` (stopped at first; the first tick one interval after each start)
- A string-keyed field may be read-only: `{ readonly ["end"]: number }`
- E1016: an export that redeclares a module-level name (`local items = {}` then `export function items()`, a forward-declared `local f` then `export function f()`), and a name exported twice
- W1036: a module of an import cycle that reads an export without a type annotation (or a `typeof` alias) of a module of the cycle checked after it, where it is `any`, is told to annotate it there
- W1036 also for a `typeof` alias of a later module of the cycle used through a namespace import (`local c: qn.Conf`), and for an unannotated file-level local a test file's `import internal` reads; annotated locals and functions read that way have their types

### Changed

- The standard library's tests run with the addon's code tainted, as the client runs it, so secret values refuse there what they refuse in game
- `wowlua:errors`' isolated calls, `wowlua:events`' dispatch, `wowlua:hooks`' hooks and `wowlua:timer`'s callbacks allocate nothing when the callback succeeds (an event handler's dispatch made about 550 bytes of garbage before)
- `wowlua:callbacks`: a handler cancelled during a `fire` is skipped for the rest of it (handlers added during a `fire` still wait for the next one)
- `wowlua:events`: a handler cancelled during a dispatch is skipped for the rest of it, as in `wowlua:callbacks` (handlers added during a dispatch still wait for the next one)
- `wowlua:events`: `onUnit` and `@unitEvent` take any number of units, registered in pairs on frames of their own (WoW filters a frame by two units at most); E8100 is gone
- `wowlua:table`: `copy` keeps keys as they are (a frame or a table used as a key stays itself), as Blizzard's `CopyTable` does
- `wowlua:secret`: `flag` takes any value and answers by truthiness, so legacy `1`/`nil` answers work
- `wowlua:secret`: `known<T, F>(v, fallback: F): T | F`: the fallback may be of another type, so `known(name, nil)` is a `string?`
- Generic inference binds `T` through a `T | Secret<T>` parameter (the secret members through `Secret<T>`, the rest to `T`)
- `wowlua:secure`: `state` without a function only registers the driver (for an `_onstate-<name>` snippet) and hooks nothing
- `wowlua:spell`: `charges` returns `SpellChargeInfoSecret?`, the readable table the client answers, whose counts and times may be secret on restricted clients (nil when it hands back a table addons may not index)
- A module's top-level `function f()` is a hoisted local of the module in the compiled code too, as the checker already treated it, never a global; write `_G.f = f` (or assign a declared global) for a real one
- `table` (a value `type(x) == "table"` narrowed) is assignable to every map whose values are `any`: `{ [string]: any }`, `{ [number]: any }`
- A type predicate's branch that no member of its argument reaches (a second `if not issecretvalue(c) and c then` after the first returned, the `else` of a predicate every member fits) is unreachable: the argument is `never` there and nothing in it is reported; also for `canaccessvalue`

### Fixed

- An import cycle in a package no longer makes other imports `any`: standard-library modules, library packages and the modules a cycle imports keep their types, and the modules of a cycle see each other's annotated exports
- `wowlua test` names the addon's files, its test files and the runtime as the client does (`Interface/AddOns/<Name>/src/x.lua`), so `debugstack()`, `GetSourceLocation()` and error messages show the client's names; the reports still show source paths
- W4306's help names where a wowlua library's license comes from (a `LICENSE` file or the package's `license`), not only `lua-library.license-files`
- `wowlua publish` says when it reads a token `wowlua login` saved, instead of waiting without a word while the OS credential store asks to allow it
- `wowlua publish` names the packaged zips as soon as packaging finishes, not after the uploads
- `wowlua publish` without a terminal (standard input or standard error not one) never waits for an OS credential store dialog: on every platform it then reads tokens only from the environment and `config.json`, and E4201 says why and how to fix it
- `wowlua login` and `logout` without a terminal save and remove tokens in `config.json`, where a publish without a terminal finds them, instead of the OS credential store
- `wowlua test` with Blizzard's UI: an aura container (`wowlua:aura`'s `container`, or Blizzard's `AuraContainer`) made while the addon loads takes its groups without errors; the intrinsic type's scripts no longer compile as the loading addon's code, so `AddAuraGroup` no longer fails on `CancelSignal` and a secret `SetSize`
- `wowlua test` with Blizzard's UI: a Blizzard addon the addon loads with `C_AddOns.LoadAddOn` while it loads is Blizzard's secure code, as when a test loads it, not the addon's (its functions were tainted and its files named inside the addon's folder); Blizzard's scripts compile untainted whoever's code makes them
- A wowlua library inside a workspace (a member, or a path dependency in its folder) without a license of its own has the workspace root's (its `LICENSE` file or package `license`), so no W4306
- A wowlua library path dependency in a sub-folder of a package outside a workspace has the package's license too (the package counts as its own workspace)
- `export const x: T = { … }` and an annotated plain `const` have the annotation's type, not the literal's
- An exported table has the fields assigned to it after its declaration (`function chat.Hide() … end`), sealed, for importers
- A callback taking a wider parameter type no longer widens a type argument (`table.sort(rows, function(a: { ms: number }, …) … end)`)
- Namespaces, enum tables, class tables and instances are tables for `{ [any]: any }`, so `pairs(Enum.X)` and `pairs(C_X or {})` check
- A list literal fits a record with a numeric indexer and optional named fields (`{ [number]: any, talent?: boolean }`)
- An array value fits a record whose named fields are all optional and whose numeric indexer takes its elements, also in an intersection (`any[] & { jewel?: boolean }`)
- `type X = typeof(v)` is the type of `v` in the file's later annotations, for importers and for a library's consumers, instead of `any`; a type-only import of such a module orders the check
- A declaration `@if` removes no longer hides a kept declaration of the same name in its scope (alternatives for different builds, a hoisted export)
- A table's own method replaces the one `setmetatable`'s `__index` gives it
- Reading or writing a field of a function, number or boolean is E2003 with any key, not only a `.` read
- No false W1003 for a forward-declared local that a module's `function name()` defines
- E2001 names the missing or mismatched field of a record (and hints at `x?: T`), and the first missing return value; E2015 names the union member that does not fit; a function passed to `pcall` with too few arguments is E2007 naming the argument
- `canaccessvalue(v)` narrows as the complement of `issecretvalue`: its true branch drops `Secret<…>`, in an `if` and in an `and` chain
- `cond and x` with a boolean `cond` is `false | x` in an inferred local or result, so `if y then` leaves `x`, not `true | x`; so are the results `pcall` passes on (`local ok, r = pcall(f)`)
- A generic predicate (`plain<V>(v: V | Secret<V> | nil): v is V`) infers its type parameters from the argument and narrows to them
- A declared local narrowed before a loop (`n = 0` on a `number?`) keeps its narrowing in the loop when the body keeps it; `break` paths count after the loop
- Assigning a field through a narrowed annotated local (`if item then item.x = 1 end` on an `Item | false`) checks against the members it can be, not `false`
- E2005 on a local a closure reads says when the closure sees it as declared because it is assigned after its declaration (`opts = opts or {}`); E2015 on a possibly secret value points to `canaccessvalue` and `issecretvalue`
- `wowlua:aura`: `setGroupSpells` keeps the group's dispel types
- WoW API declarations: big integers (auction house prices, `GetCancelCost`, bank tab costs, order IDs) and UI sizes (`C_NamePlate.SetNamePlateSize`) are numbers, not strings
- WoW API declarations: `issecrettable`, `canaccessallvalues`, `mapvalues` and the other secret-value functions take any value, not a function
- WoW API declarations: a structure a possibly secret function returns (`C_Spell.GetSpellCooldown`, `C_ActionBar.GetActionCooldown`, charges, loss of control) is a readable table with possibly secret fields, as the client answers, not a possibly secret table: its companion `<Name>Secret` (`SpellCooldownInfoSecret`), so functions that never answer secrets keep the plain structure (`C_Spell.GetItemCooldown`, `C_LossOfControl.GetActiveLossOfControlData`)
- WoW API declarations: functions the annotations know only by name (`SelectActiveQuest`, `GetQuestLogCompletionText`, …) take and answer any values instead of none
- WoW API declarations: `GameTooltip`'s data methods (`SetInboxItem(mailIndex, attachmentIndex)`, `SetSendMailItem(index)`, …) take the parameters of their `C_TooltipInfo` function; widget methods the annotations give no results get Blizzard's documented ones (`Minimap:GetZoom()`)
- WoW API declarations: optional `hasVoice` of `JoinChannelByName`, `exclusive` of `SetTrainerServiceTypeFilter` and `isPet` of `IsSpellKnown`; `SendChatMessage`'s target takes a channel number; `C_Traits.GetConditionInfo` has its UI wrapper's parameters and `tooltipText`
- WoW API declarations: camelot declares the client's own number globals (`LE_PARTY_CATEGORY_INSTANCE`, `NUM_LE_*`, …), and globals the annotations also name as a class (`ItemLocation`, `NamePlateDriverFrame`)
- `wowlua:errors`: `call` and `wrap` are generic as the spec declares them, so `errors.call(f, …)` checks the arguments against `f` and returns its results typed, not `any`
- `wowlua:errors`: debug builds append the module ID to a report (`[core/cache]`, before the component), as the spec says
- `wowlua:events`: `onUnit` of an event the client lacks (shared flavor mode) no longer raises; its handler is never called, as with `on`
- WoW API declarations: `UnitName`, `UnitFullName`, `UnitNameUnmodified` and `UnitNameFromGUID` answer optional names and realms (`nil, nil` for a unit that does not exist)
- WoW API declarations: named frames of Blizzard's XML are typed by their mixins and widget type (`ChatFrame1: PrimaryChatFrameMixin & … & Frame` has `ApplySystemAnchor`), and the mixins are declared with the methods their Lua defines (parameters `any`)
- W8040 is not reported inside an existence test of the hooked member (`if obj.Method then hook(obj, "Method", fn) end`); W8102 still is
- The standard library is safe with secret values throughout: no module compares, indexes, measures or truth-tests a value the client may hand back as a secret, or a table whose security keeps addons out. Values only carried pass through unchanged; where an operation needs the value, it is skipped or read as unknown, as each module's chapter now says. Among the paths that raised in game before:
  - `wowlua:table`: `merge` and `defaults` walked secret tables; `contains` compared secrets
  - `wowlua:saved`: profile copies and migrations walked secret tables
  - `wowlua:serialize`: `encode` refused any value holding a secret (now encoded as nil); `decode` and `fromPrintable` of a secret string
  - `wowlua:comm` and `wowlua:version`: a secret message, target, prefix or sender
  - `wowlua:errors`: an error whose `tostring` is secret ended in "error in error handling" and was never reported
  - `wowlua:aura`: aura tables addons may not index reached `find`; a secret spell ID in a container's `spells`
  - `wowlua:unit`, `wowlua:format`, `wowlua:menu`, `wowlua:dialog`, `wowlua:launcher`, `wowlua:alert`: secret booleans in options and answers
  - `wowlua:tooltip`, `wowlua:color`, `wowlua:links`, `wowlua:media`, `wowlua:pool`, `wowlua:list`, `wowlua:frames`, `wowlua:settings`, `wowlua:slash`, `wowlua:reflect`, `wowlua:debug`: secret links, colors, names, keys, indexes, positions and conditions
- `wowlua:test` and `wowlua:mock`: a matcher, spy, snapshot or wait given a secret fails with a message saying so instead of raising inside the framework; new matcher `toBeSecret`

## 0.9.1 (2026-10-20)

M9 so far, released before the milestone closes: wowlua's emulation of the WoW
client, and the test framework that runs on it. The language server, the VS
Code extension and the milestones after M9 are planned; see the
[roadmap](spec/roadmap.md).

### New

- `wowlua-vm`, a Lua 5.1 VM in Rust: the corpus compiles to `luac`'s bytecode and lines, and the Lua 5.1 test suite passes (S1)
- WoW's Lua environment in the VM: taint and secure execution with taint reports, secret values, the client's limits and call depths (S2)
- `wowlua-engine`: the WoW API from Blizzard's documentation with its argument checks, frames, events, timers, units, auras and protected actions; Blizzard's UI code loads as secure code, and on WoW: Forever it logs in and runs without an error, as the client's does (S3)
- `wowlua test`: a package's test files run per flavor in the emulated client, with the addon loaded from its TOC as the client loads it; `test.blizzard-ui` loads Blizzard's UI first, `test.addons` other addons' folders, each as its own addon; `--watch` ([docs](docs/getting-started.md#test-it), S4)
- `wowlua:test`: tests, hooks, `@skip`, `@only`, `@flavors`, `@cases`, `describe`, typed matchers, widget matchers, snapshots (`-u` updates them), custom matchers and compile-time tests with `@expectError` (S4)
- `wowlua:mock`: units, combat, time and events of a simulated world, spies, stubs and fakes, waiting, printed output and errors, `mock.module`, user input (click, hover, drag, typing, key bindings), casting, vendors, `mock.reloadUI`, and taint assertions (`toBeBlocked`, `toBeSecure`) (S4)
- World profiles: a test file starts with the character, money, gear, bags, place, auras and units of `tests/profiles/<name>.json`; `/stdtest snapshot` records one in the client (S4)
- `import internal` reaches a module's private declarations from tests (S4)
- Coverage and reports: `wowlua test --coverage` (lines, statements, branches, functions, conditions), `test.coverage` minimums, and the `junit`, `tap`, `json`, `github`, `lcov`, `cobertura`, `coverage-json` and `html` reporters (S5)
- The three examples have tests
- The standard library's tests run in the VM, on the engine
- `-j, --jobs` (`WOWLUA_JOBS`, `build.jobs`) and `build.jobs-memory`: the worker threads of a build and the memory they may take
- Lua compile results are kept between runs in the cache (`build.compile-cache`, `build.compile-cache-size`, `WOWLUA_NO_COMPILE_CACHE`)
- The emulated client answers WoW: Forever's whole native API and its widget methods; answers come from client recordings where there are any, from models of the game's state (bags, mail, quests, auras, the group finder…) and otherwise from Blizzard's documentation (S4)
- Twenty-four recorded client scenarios replay in the engine (bank, vendor, mail, auction, taxi, talents, professions, quests, combat, death, the group finder, repair, bags, the quest log…), checked line by line against the client (S4)
- SuuUI, Ellesmere UI and ElvUI run in `wowlua test` with Blizzard's UI as in the client, ElvUI with exactly the client's errors (S4)
- `/stdtest engine answers`, `/stdtest engine fullprobe` and `/stdtest engine methodprobe` (every widget method on fresh hidden widgets) ask the client the engine's open questions; `cargo xtask ingest` turns the answers into the engine's data (S4)

### Changed

- `wowlua fmt` formats all of wowlua's syntax (S6)
- Builds parse, lower, check, lint and walk the load order's call graph on worker threads
- Builds take less memory: smaller syntax trees and IR, each source's text kept once, source maps kept encoded
- `wowlua dev` rebuilds once per batch of changes, keeps compiled files between builds, does not parse unchanged plain Lua files again and writes only the files that changed
- Runs end with a count of errors and warnings; a source line longer than 160 characters is shown as a window around its labels
- Load order: no W1033 for files whose order `build.load-order` or an XML file fixes
- Load order: a load-on-demand addon may read its dependencies' tables while it loads without W1034
- Load order: branches that run only when an argument is not a function no longer count for callers that pass one (fewer W1035)

### Fixed

- Long operator chains build without a stack overflow or quadratic time, also on Windows
- `check.lints` accepts the warning forms of name and type errors (`"W2001": "allow"`)
- `wowlua dev` ignores the output folder `build.out` names, not only `dist/`
- Field assignments of an annotated variable are checked against its declared type

## 0.9.0 (2026-10-15)

M8, the standard library: `wowlua:` modules written in wowlua, typed, and
tested in game on WoW: Forever. `examples/core-demo` uses no third-party
libraries for its events, saved variables, settings, minimap button,
keybindings and comms.

### New

- Core: `events`, `lifecycle`, `timer`, `combat`, `hooks`, `slash`, `saved`, `callbacks`, `errors`, `jobs`, `table`, `format`
- Interface: `locale` (JSON translations, a typed `L`), `pool`, `settings`, `launcher`, `frames` (with Edit Mode), `bindings`, `menu`, `list`, `dialog`, `color`, `media`, `alert`, `links` and widget themes
- Game data, secret-value aware: `secret`, `unit`, `aura`, `spell`, `item`, `tooltip`; and `secure`, `serialize`, `comm`, `version`
- `wowlua compile`: files to Lua without an AddOn folder
- WoW's Lua environment as probed in game, with W2060 for a literal zero divisor

### Changed

- Builds are about 5x faster with 2–3x less memory on large multi-flavor addons
- The runtime and the mock client are written in wowlua

### Fixed

- Variable-file folders load only in their own flavor
- Load order: shared files are not loaded by the shipping addon, and API functions do not call their arguments
- Declared table types bind exactly in generic calls

## 0.8.2 (2026-10-13)

### Fixed

- Load order: fields of global and addon tables (`ns.Tools.Run`) order files too ([#1](https://github.com/DomenikIrrgang/wowlua/issues/1))

## 0.8.1 (2026-10-13)

M7's exit criterion is met: SuuUI, a WoW: Forever addon adopted with
`wowlua init`, was published from CI to CurseForge, Wago and GitHub with one
tag push.

### Changed

- CurseForge, Wago and WoWInterface targets build unminified unless the target sets `minify`
- W6010 warns when an addon-site target publishes minified code, no longer for GitHub targets

## 0.8.0 (2026-10-13)

M7, optimization and publishing: bundled, minified and optimized release
builds, and `wowlua publish` to four addon sites.

### New

- `wowlua package`: target builds and reproducible zips
- `wowlua publish` to CurseForge, Wago, WoWInterface and GitHub
- `wowlua login` / `logout` with the OS credential store
- Bundling with segments, bundle source maps, and `wowlua trace` through maps
- Minification passes and levels, with W6010 for renaming levels on publish targets
- Inline, cache-globals and dead-code optimizations
- `build --stats`, shared bundles and script-only XML flattening
- `publish.bundle-addons`; member targets stay with their project

### Changed

- The CI template publishes on tags; `init` shows how to switch packager workflows
- Optimizations never break Lua limits

### Fixed

- `publish` tags without a git identity
- Packager token variables are read from `.env` only

## 0.7.0 (2026-10-12)

M6, the package manager. Addons built with the BigWigs packager migrate with
`wowlua init --from-pkgmeta` and build the same, checked on thirty-six addons.

### New

- Git, SVN, path and archive sources, a global cache and `wowlua.lock`
- `add`, `remove`, `update`, `fetch`, `tree`, `outdated`, `cache clean`
- Workspaces for addon suites, with generated declaration files
- `.pkgmeta` import and packager compatibility mode
- Per-flavor load orders, SavedVariables and publish IDs; external addons

### Fixed

- Shipped files compare case-insensitively, like the game's file systems
- SVN trunk libraries on a tag take the tag's revision, like the packager
- Packager parity for TOC versions, line endings and shipped files

## 0.6.0 (2026-10-11)

M5, debugging: `wowlua:debug`, `wowlua:reflect` and `wowlua:log`; profiling,
tracing and runtime checks; the in-game dev window (`/wl`); `wowlua trace`.

### New

- `wowlua:debug`, `wowlua:reflect` and `wowlua:log`
- Profiling, tracing and runtime type checks
- Dev builds with every tool built in: every function profiled, events, scripts and timers monitored, errors captured
- The dev window (`/wl`) with profiler, monitor, log, errors, watch and inspector tabs, and `/wl` chat commands
- `wowlua trace` for line-preserved builds

## 0.5.0 (2026-10-11)

M4, the type checker: basic and strict mode, generics, narrowing, flavor
guards, `wowlua lint` and `wowlua fix`.

### New

- Basic mode: inference, narrowing, assignability, arity, globals, classes, interfaces, generics, overloads
- Strict mode and `Secret<T>`
- The WoW API of every flavor, generated from Blizzard's documentation
- Declaration files and `wowlua types convert` for LuaLS annotations
- `shared` flavor mode with flavor guards (E2030)
- `wowlua lint` and `wowlua fix`

## 0.4.0 (2026-10-11)

M3: classes, widget classes, enums and decorators, and the standard-library
infrastructure.

### New

- Classes (abstract and generic), widget classes, interfaces (parsed) and enums
- Core decorators (`@global`, `@deprecated`, `@if`, `@inline`) and user decorators
- Standard-library infrastructure: `wowlua:*` modules compiled into addons and tree-shaken
- `examples/widget-demo`

## 0.3.0 (2026-10-11)

M2: lowering of syntax sugar and modules.

### New

- `+=`, `continue`, `?.`, `??`, string interpolation, bitwise operators, `//`, `const`, default parameters and destructuring
- `import` / `export` modules
- Load-order analysis of globals and addon-table fields, per flavor
- `wowlua:meta`, static conditions, `@if`, flavor split builds and XML reference rewriting

## 0.2.0 (2026-10-11)

M1: the parser and the emitter.

### New

- A parser for Lua 5.1 and all of wowlua's syntax, with error recovery
- The Lua emitter, with line modes and source maps
- `.wowlua` files compile with their type annotations erased
- `wowlua check` (syntax only) and a first `wowlua fmt` for Lua 5.1

## 0.1.0 (2026-10-11)

M0, the foundation: an existing Lua addon builds and installs from a
`wowlua.json`, with generated TOCs for several flavors.

### New

- `new`, `init` (from a TOC), `build` for plain Lua projects (TOC generation, assets, `LICENSES.txt`, output validation), `install`, `uninstall`, `dev` (copy and link modes, safe installs), `clean`, `toc` and `explain`
- `.wowlua` files that are pure Lua 5.1
- `wowlua.lock` with the pinned flavor table
- Release binaries for macOS, Linux and Windows on GitHub Releases

