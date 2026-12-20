//! Addon messages, slash commands, keybindings and test-defined addons.

#![allow(clippy::disallowed_methods)] // (tests set up their files on the disk)

use wowlua_vm::{Value, Vm};

fn vm() -> Vm {
    let mut vm = Vm::wow();
    wowlua_engine::install(&mut vm, "camelot").expect("installs");
    wowlua_engine::controls::install(&mut vm, "mock");
    vm
}

fn run(vm: &mut Vm, src: &str) -> Vec<String> {
    let f = vm
        .load_as(src.as_bytes(), "@MyAddon/main.lua", "MyAddon")
        .expect("compiles");
    let text = |vm: &Vm, v: Value| match v {
        Value::Str(s) => String::from_utf8_lossy(vm.str_bytes(s)).into_owned(),
        Value::Num(n) => format!("{n}"),
        Value::Bool(b) => format!("{b}"),
        Value::Nil => "nil".into(),
        other => format!("{other:?}"),
    };
    match vm.call(f, &[]) {
        Ok(r) => r.into_iter().map(|v| text(vm, v)).collect(),
        Err(e) => panic!("{}", text(vm, e.value)),
    }
}

#[test]
fn addon_messages_register_send_and_echo() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "Got = {}
local f = CreateFrame('Frame')
f:RegisterEvent('CHAT_MSG_ADDON')
f:SetScript('OnEvent', function(_, _, prefix, msg, channel, sender) Got[#Got + 1] = prefix .. ':' .. msg .. ':' .. channel .. ':' .. sender end)
local ok = C_ChatInfo.RegisterAddonMessagePrefix('MyPrefix')
local again = C_ChatInfo.RegisterAddonMessagePrefix('MyPrefix')
local long = C_ChatInfo.RegisterAddonMessagePrefix(string.rep('x', 17))
local party = C_ChatInfo.SendAddonMessage('MyPrefix', 'hi', 'PARTY')
-- A WoW Forever character is whispered by first and last name.
local whisper = C_ChatInfo.SendAddonMessage('MyPrefix', 'me', 'WHISPER', table.concat({ UnitName('player') }, ' '))
local big = C_ChatInfo.SendAddonMessage('MyPrefix', string.rep('x', 256), 'WHISPER', 'Other')
mock.receiveAddonMessage('MyPrefix', 'from them', 'GUILD', 'Friend-Realm')
mock.receiveAddonMessage('Unregistered', 'x', 'GUILD', 'Friend-Realm')
return ok, again, long, party, whisper, big, #mock.sentAddonMessages(), tostring(C_ChatInfo.IsAddonMessagePrefixRegistered('MyPrefix'))",
    );
    // A 256-byte message goes out (`/stdtest engine comm`).
    assert_eq!(r, ["0", "1", "2", "5", "0", "0", "2", "true"]);
    wowlua_engine::clock::advance_frames(&mut vm, 2, 1000.0 / 60.0);
    let got = run(&mut vm, "return table.concat(Got, ' | ')");
    assert_eq!(
        got,
        ["MyPrefix:from them:GUILD:Friend-Realm | MyPrefix:me:WHISPER:Player Lastname"]
    );
}

#[test]
fn slash_commands_bindings_and_addons() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "SlashCmdList = SlashCmdList or {}
Ran = {}
SLASH_MYADDON1, SLASH_MYADDON2 = '/myaddon', '/ma'
SlashCmdList.MYADDON = function(msg) Ran[#Ran + 1] = 'slash ' .. msg end
local took = mock.slash('/MA hello world')
local unknown = mock.slash('/nope')
mock.defineBinding('MYADDON_TOGGLE', function(state) Ran[#Ran + 1] = 'binding ' .. state end, { header = 'MYADDON' })
SetBinding('CTRL-K', 'MYADDON_TOGGLE')
mock.pressKey('CTRL-K')
local command, header, key = GetBinding(1)
mock.defineAddon('MyAddon_Options', { metadata = { Title = 'My Options', Version = '1.2' }, loadOnDemand = true,
    load = function() Ran[#Ran + 1] = 'options loaded' end })
local loaded = C_AddOns.LoadAddOn('MyAddon_Options')
return table.concat(Ran, ', '), tostring(took), tostring(unknown), GetBindingAction('CTRL-K'), command, header, key,
    tostring(loaded), C_AddOns.GetAddOnMetadata('myaddon_options', 'version'), tostring(C_AddOns.IsAddOnLoaded('MyAddon_Options')),
    tostring(C_AddOns.IsAddOnLoadOnDemand('MyAddon_Options'))",
    );
    assert_eq!(
        r,
        [
            "slash hello world, binding down, options loaded",
            "true",
            "false",
            "MYADDON_TOGGLE",
            "MYADDON_TOGGLE",
            "MYADDON",
            "CTRL-K",
            "true",
            "1.2",
            "true",
            "true"
        ]
    );
}

/// Cmd held makes a key's chord `META-` after the others (Blizzard's
/// `CreateKeyChordStringUsingMetaKeyState` order: ALT, CTRL, SHIFT,
/// META), and a modified click set to `META` follows it (decision T624).
#[test]
fn cmd_held_binds_as_meta() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "Ran = {}
for _, name in ipairs({ 'PLAIN', 'CMD', 'ALL' }) do
    mock.defineBinding('MYADDON_' .. name, function(state) Ran[#Ran + 1] = name end)
end
SetBinding('E', 'MYADDON_PLAIN')
SetBinding('META-E', 'MYADDON_CMD')
SetBinding('ALT-SHIFT-META-E', 'MYADDON_ALL')
SetModifiedClick('MYADDON_CLICK', 'META')
mock.setModifiers({ meta = true })
mock.pressKey('E')
local clicked = IsModifiedClick('MYADDON_CLICK')
mock.setModifiers({ meta = true, alt = true, shift = true })
mock.pressKey('E')
mock.setModifiers({})
mock.pressKey('E')
return table.concat(Ran, ' '), GetBindingAction('META-E'), tostring(clicked), tostring(IsModifiedClick('MYADDON_CLICK'))",
    );
    assert_eq!(r, ["CMD ALL PLAIN", "MYADDON_CMD", "true", "false"]);
}

/// On the Mac, Cmd and the left button is a right click while
/// `MacUseCommandLeftClickAsRightClick` is on (its default, 1): the click
/// comes as `RightButton` with Cmd not held, which is held again after;
/// off, a Cmd+Left click as itself; on Windows as itself (decision T624).
#[test]
fn cmd_left_click_is_a_right_click_on_the_mac() {
    let mut vm = vm();
    let src = "local out = {}
local b = CreateFrame('Button', nil, UIParent)
b:SetSize(20, 20)
b:SetPoint('CENTER')
b:RegisterForClicks('AnyUp')
local function note(script)
    return function(_, button) out[#out + 1] = script .. ' ' .. button .. ' ' .. tostring(IsMetaKeyDown()) end
end
b:SetScript('OnMouseDown', note('down'))
b:SetScript('OnClick', note('click'))
mock.setModifiers({ meta = true })
mock.click(b)
out[#out + 1] = 'after ' .. tostring(IsMetaKeyDown())
C_CVar.SetCVar('MacUseCommandLeftClickAsRightClick', '0')
mock.click(b)
C_CVar.SetCVar('MacUseCommandLeftClickAsRightClick', '1')
mock.click(b, 'RightButton')
mock.setModifiers({})
mock.click(b)
return C_CVar.GetCVarDefault('MacUseCommandLeftClickAsRightClick'), table.concat(out, ', ')";
    assert_eq!(
        run(&mut vm, src),
        [
            "1",
            "down RightButton false, click RightButton false, after true, \
             down LeftButton true, click LeftButton true, \
             down RightButton true, click RightButton true, \
             down LeftButton false, click LeftButton false"
        ]
    );
    let mut vm = self::vm();
    wowlua_engine::set_platform(&mut vm, wowlua_engine::Platform::Windows);
    let r = run(&mut vm, src);
    assert!(
        r[1].starts_with("down LeftButton true, click LeftButton true, after true"),
        "{r:?}"
    );
}

/// The character the world starts with has a last name, as every WoW
/// Forever character does (`RegionalUniqueNamesEnabled()` true): an addon
/// joining the two while its file loads (Syndicator) loads (issue #325).
#[test]
fn the_starting_character_has_a_last_name() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "local name, surname = UnitName('player')
return tostring(RegionalUniqueNamesEnabled()), name .. ' ' .. surname,
    select(2, UnitFullName('player')), select(2, UnitNameFromGUID(UnitGUID('player'))), UnitPVPName('player')",
    );
    assert_eq!(
        r,
        [
            "true",
            "Player Lastname",
            "Lastname",
            "Lastname",
            "Player Lastname"
        ]
    );
}

/// The player always has a last name on WoW Forever (decision T672): data
/// for `mock.setPlayer` (a world profile's character) without one gives
/// "Lastname", and `setName` without one keeps the player's.
#[test]
fn the_player_keeps_a_last_name_when_none_is_given() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "mock.setPlayer({ name = 'Ann', class = 'MAGE' })
local a = table.concat({ UnitName('player') }, ' ')
mock.setPlayer({ name = 'Ann', lastName = 'Smith', class = 'MAGE' })
local b = table.concat({ UnitName('player') }, ' ')
mock.player:setName('Tamsin')
local c = table.concat({ UnitName('player') }, ' ')
return a, b, c",
    );
    assert_eq!(r, ["Ann Lastname", "Ann Smith", "Tamsin Smith"]);
}

#[test]
fn forever_characters_are_whispered_by_first_and_last_name() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "Got = {}
local f = CreateFrame('Frame')
f:RegisterEvent('CHAT_MSG_ADDON')
f:SetScript('OnEvent', function(_, _, _, msg, _, sender) Got[#Got + 1] = msg .. ' from ' .. sender end)
C_ChatInfo.RegisterAddonMessagePrefix('P')
mock.player:setName('Tamsin', 'Ashford')
C_ChatInfo.SendAddonMessage('P', 'first', 'WHISPER', 'Tamsin')
C_ChatInfo.SendAddonMessage('P', 'full', 'WHISPER', 'Tamsin Ashford')
local first, last = UnitName('player')
local full, second = UnitFullName('player')
return first, last, full, second",
    );
    assert_eq!(r, ["Tamsin", "Ashford", "Tamsin", "Ashford"]);
    wowlua_engine::clock::advance_frames(&mut vm, 2, 1000.0 / 60.0);
    let got = run(&mut vm, "return table.concat(Got, ' | ')");
    assert_eq!(got, ["full from Tamsin Ashford"]);
}

/// A `CLICK` binding clicks its button as a mouse click would: only the
/// clicks it registered for (by default the left button's release), so a
/// button left as it was clicks once per key press (decision T234).
#[test]
fn click_bindings_click_as_registered() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "Clicks = {}
local owner = CreateFrame('Frame')
local plain = CreateFrame('Button', 'TestPlainButton', UIParent)
plain:SetScript('OnClick', function(_, button, down) Clicks[#Clicks + 1] = 'plain ' .. button .. ' ' .. tostring(down) end)
local early = CreateFrame('Button', 'TestEarlyButton', UIParent)
early:RegisterForClicks('AnyDown')
early:SetScript('OnClick', function(_, button, down) Clicks[#Clicks + 1] = 'early ' .. button .. ' ' .. tostring(down) end)
SetOverrideBindingClick(owner, false, 'K', 'TestPlainButton')
SetOverrideBindingClick(owner, false, 'L', 'TestEarlyButton')
mock.pressKey('K')
mock.pressKey('L')
return table.concat(Clicks, ', ')",
    );
    assert_eq!(r, ["plain LeftButton false, early LeftButton true"]);
}

/// The machine the client runs on (decision T236): the answers that differ
/// by machine are the platform's (recorded on a Mac and on Windows), and
/// `IsMacClient` and `IsWindowsClient` follow it; the Mac by default.
#[test]
fn the_platform_decides_the_machines_answers() {
    let mut vm = vm();
    // Blizzard's global strings for the two keys (GlobalStrings.lua).
    run(
        &mut vm,
        "KEY_DELETE, KEY_DELETE_MAC, KEY_ENTER, KEY_ENTER_MAC = 'Delete', 'Del', 'Enter', 'Return'",
    );
    let ask = "return tostring(IsMacClient()), tostring(IsWindowsClient()), GetBindingText('DELETE'), GetBindingText('META-ENTER')";
    assert_eq!(run(&mut vm, ask), ["true", "false", "Del", "CMD-Return"]);
    wowlua_engine::set_platform(&mut vm, wowlua_engine::Platform::Windows);
    assert_eq!(run(&mut vm, ask), ["false", "true", "Delete", "META-Enter"]);
}

/// The action bars' hotkeys: `GetBindingText(key, 1)` shortens the
/// modifiers with Blizzard's `<MODIFIER>_KEY_TEXT_ABBR` strings (`s-1`),
/// the older `(key, prefix, abbreviate)` too; without the strings, or
/// without `abbreviate`, they stay whole.
#[test]
fn abbreviated_binding_text_shortens_the_modifiers() {
    let mut vm = vm();
    let whole = run(&mut vm, "return GetBindingText('SHIFT-1', 1)");
    assert_eq!(whole, ["SHIFT-1"]);
    run(
        &mut vm,
        "SHIFT_KEY_TEXT_ABBR, CTRL_KEY_TEXT_ABBR, ALT_KEY_TEXT_ABBR, CMD_KEY_TEXT_ABBR = 's', 'c', 'a', 'm'
KEY_MOUSEWHEELUP = 'Mouse Wheel Up'",
    );
    let r = run(
        &mut vm,
        "return GetBindingText('SHIFT-1', 1), GetBindingText('CTRL-ALT-2', true), GetBindingText('META-E', 'KEY_', 1), GetBindingText('SHIFT-MOUSEWHEELUP', 1), GetBindingText('SHIFT-1')",
    );
    assert_eq!(r, ["s-1", "c-a-2", "m-E", "s-Mouse Wheel Up", "SHIFT-1"]);
    // A modifier alone is named as one (WoW Forever on a Mac, 2026-11-09:
    // `SHIFT s SHIFT`, `META m CMD`).
    let r = run(
        &mut vm,
        "return GetBindingText('SHIFT', 1), GetBindingText('SHIFT'), GetBindingText('CTRL', 1), GetBindingText('ALT', 1),
    GetBindingText('META', 1), GetBindingText('META'), GetBindingText('E', 1)",
    );
    assert_eq!(r, ["s", "SHIFT", "c", "a", "m", "CMD", "E"]);
}

/// `Settings.OpenToCategory`'s client call asks the settings panel to open
/// (`SETTINGS_PANEL_OPEN`, its category and element), at once (T400).
#[test]
fn opening_the_settings_panel_fires_its_event() {
    let mut vm = vm();
    let r = run(
        &mut vm,
        "local got = {}
local f = CreateFrame('Frame')
f:RegisterEvent('SETTINGS_PANEL_OPEN')
f:SetScript('OnEvent', function(_, event, category, element) got[#got + 1] = tostring(category) .. ':' .. tostring(element) end)
C_SettingsUtil.OpenSettingsPanel(12, 'Sound')
C_SettingsUtil.OpenSettingsPanel()
return got[1], got[2]",
    );
    assert_eq!(r, ["12:Sound", "nil:nil"]);
}
