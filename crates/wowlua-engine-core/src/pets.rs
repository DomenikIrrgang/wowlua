//! The player's pet. No recording has one yet: what this module does is
//! modelled on Blizzard's UI code (the pet frame, its happiness, the pet
//! action bar, the pet's experience bar) and the API documentation, all of
//! it unverified.
//!
//! `mock.setPet(unit, { hunter, happiness, loyalty, xp, xpMax, actions,
//! spells, icon, trainingPoints, trainingPointsUsed })`:
//! the unit is the player's pet (`pet`: `UNIT_PET("player")`,
//! `PET_BAR_UPDATE`, `UNIT_HAPPINESS("pet")`); called again for the same
//! pet it changes what it gives (its happiness: `UNIT_HAPPINESS`; its
//! experience: `UNIT_PET_EXPERIENCE`; its actions: `PET_BAR_UPDATE`).
//! `mock.setPet(nil)`: dismissed (`UNIT_PET("player")`, `PET_BAR_UPDATE`).
//!
//! `mock.setPet(unit, { owner = member })` (decision T644): a group
//! member's pet instead (`partypetN`, `raidpetN`; `UNIT_PET` with each of
//! the member's tokens); `mock.setPet(nil, { owner = member })` dismisses
//! it. None of the player's pet's bar, happiness or spellbook.
//!
//! The pet's bar is a hunter's (classic's order: attack, follow, stay,
//! four spells, aggressive, defensive, passive; follow and defensive
//! active) unless `actions` replaces slots. `CastPetAction`, `PetAttack`,
//! `PetStopAttack`, `PetFollow`, `PetWait` and the modes switch what is
//! active (`PET_BAR_UPDATE`; attacking: `PET_ATTACK_START`, stopping
//! `PET_ATTACK_STOP`); `TogglePetAutocast` a spell's autocast.
//!
//! The pet's spellbook (`Enum.SpellBookSpellBank.Pet`, decision T599) is
//! `spells` (`{ spell, name, subName, icon, passive, autocast,
//! autocastAllowed }` each, in the book's order); without, the spells of
//! its bar (none on the default bar). `C_SpellBook.HasPetSpells` counts
//! them, with `"PET"` for a hunter's pet, `"DEMON"` for another; the
//! spellbook's functions answer them by slot (`stats.rs` asks
//! [`book_answer`]) as pet actions (`Enum.SpellBookItemType.PetAction`,
//! the action ID the spell's); `C_SpellBook.ToggleSpellBookItemAutoCast`
//! and `TogglePetAutocast` switch a spell's autocast in the book and on
//! the bar together (`PET_BAR_UPDATE`; the spellbook's two protected,
//! decision T600: addons click the pet bar's button with the right
//! button, `TogglePetAutocast`); `C_SpellBook.PickupSpellBookItem`
//! puts it on the cursor as a `"petaction"` (`cursor.rs`). `GetPetIcon`:
//! the `icon` given, else its first spell's. A change of its spells is
//! told by `SPELLS_CHANGED`, as Blizzard's spellbook listens. Its
//! training points (`trainingPoints`, all it has; `trainingPointsUsed`,
//! those spent) are what a pet trainer's services cost
//! (`C_PetInfo.GetPetTrainingPoints`; a change
//! `UNIT_PET_TRAINING_POINTS("pet")`); a service bought goes into its
//! spellbook ([`teach`], decision T618).
//!
//! Unverified: the events' order and their units, the default bar, the
//! damage percentage by happiness (classic's 125, 100, 75), cooldowns
//! (none), a pet's spells cast, its death's and resurrection's events;
//! the pet's spellbook all of it (from Blizzard's spellbook code and the
//! documentation: `tests/ingame/PROBES.md`, "The pet's spellbook").

use wowlua_vm::stdlib::Ret;
use wowlua_vm::{NativeCall, NativeFn, TableRef, Value, Vm};

use crate::units::{self, UnitId};
use crate::{engine, engine_mut, widgets};

/// An action's texture (kept as data: no VM value outlives its call).
#[derive(Clone, Default)]
pub enum Texture {
    #[default]
    None,
    Id(f64),
    Name(String),
}

impl Texture {
    fn of(vm: &Vm, v: Value) -> Texture {
        match v {
            Value::Num(n) => Texture::Id(n),
            Value::Str(s) => Texture::Name(String::from_utf8_lossy(vm.str_bytes(s)).into_owned()),
            _ => Texture::None,
        }
    }

    fn value(&self, vm: &mut Vm) -> Value {
        match self {
            Texture::None => Value::Nil,
            Texture::Id(n) => Value::Num(*n),
            Texture::Name(s) => vm.str(s),
        }
    }
}

/// A slot of the pet's bar.
#[derive(Clone)]
pub struct Action {
    /// A token's global string's name (`PET_ACTION_ATTACK`), else a spell's
    /// name.
    pub name: String,
    /// A token's texture's global's name, else a file ID or path.
    pub texture: Texture,
    pub token: bool,
    pub spell: Option<f64>,
    pub active: bool,
    pub autocast_allowed: bool,
    pub autocast: bool,
}

/// A spell of the pet's spellbook.
#[derive(Clone)]
pub struct BookSpell {
    pub spell: f64,
    pub name: String,
    /// Its rank's text (`subName`), empty without.
    pub sub_name: String,
    pub texture: Texture,
    pub passive: bool,
    pub autocast_allowed: bool,
    pub autocast: bool,
}

#[derive(Clone, Default)]
pub struct Pets {
    pub hunter: bool,
    /// 1 unhappy, 2 content, 3 happy.
    pub happiness: f64,
    pub loyalty: String,
    pub xp: (f64, f64),
    pub actions: Vec<Option<Action>>,
    /// Its spellbook as `spells` gave it; without, its bar's spells.
    pub spells: Option<Vec<BookSpell>>,
    /// Its icon (`GetPetIcon`); without, its first spell's.
    pub icon: Texture,
    pub attacking: bool,
    /// Its stats (`pet:setStats`); the default character's stand-ins
    /// until a test gives them (unverified).
    pub stats: crate::stats::Stats,
    /// Its training points: all it has, and those spent at a pet trainer
    /// (`C_PetInfo.GetPetTrainingPoints`, decision T618).
    pub training_points: (f64, f64),
}

const SLOTS: usize = 10;

fn token(name: &str, texture: &str, active: bool) -> Action {
    Action {
        name: name.into(),
        texture: Texture::Name(texture.into()),
        token: true,
        spell: None,
        active,
        autocast_allowed: false,
        autocast: false,
    }
}

/// The hunter's bar (unverified: classic's layout).
fn default_bar() -> Vec<Option<Action>> {
    let mut bar: Vec<Option<Action>> = vec![None; SLOTS];
    for (slot, name, texture, active) in [
        (0, "PET_ACTION_ATTACK", "PET_ATTACK_TEXTURE", false),
        (1, "PET_ACTION_FOLLOW", "PET_FOLLOW_TEXTURE", true),
        (2, "PET_ACTION_WAIT", "PET_WAIT_TEXTURE", false),
        (7, "PET_MODE_AGGRESSIVE", "PET_AGGRESSIVE_TEXTURE", false),
        (8, "PET_MODE_DEFENSIVE", "PET_DEFENSIVE_TEXTURE", true),
        (9, "PET_MODE_PASSIVE", "PET_PASSIVE_TEXTURE", false),
    ] {
        bar[slot] = Some(token(name, texture, active));
    }
    bar
}

fn fire(vm: &mut Vm, e: &str, args: &[Value]) {
    widgets::fire_event(vm, e, args);
}

fn get(vm: &mut Vm, t: TableRef, key: &str) -> Value {
    let k = vm.str(key);
    vm.heap.table(t).get(k)
}

fn pet(vm: &Vm) -> Option<UnitId> {
    engine(vm).units.pet
}

/// A group member's pet set (`None`: dismissed), told by `UNIT_PET` with
/// each of the owner's tokens.
fn member_pet(vm: &mut Vm, owner: UnitId, pet: Option<UnitId>) -> Ret {
    let pets = &mut engine_mut(vm).units.member_pets;
    let before = pets.iter().find(|(o, _)| *o == owner).map(|(_, p)| *p);
    if before == pet {
        return Ok(vec![]);
    }
    pets.retain(|(o, _)| *o != owner);
    if let Some(p) = pet {
        pets.push((owner, p));
    }
    units::fire_unit(vm, "UNIT_PET", owner, &[]);
    Ok(vec![])
}

/// `mock.setPet(unit?, opts?)`.
pub fn control_set_pet(vm: &mut Vm, c: NativeCall) -> Ret {
    let unit = match c.arg(1) {
        Value::Nil => None,
        v => match units::handle_of(vm, v) {
            Some(id) => Some(id),
            None => return Err(vm.error("setPet: a unit (or nil) expected")),
        },
    };
    // a group member's pet (decision T644)
    if let Value::Table(t) = c.arg(2) {
        let owner = get(vm, t, "owner");
        if !owner.is_nil() {
            let Some(owner) = units::handle_of(vm, owner) else {
                return Err(vm.error("setPet: owner must be a unit"));
            };
            if owner != units::PLAYER {
                return member_pet(vm, owner, unit);
            }
        }
    }
    let spells_before = book_ids(vm);
    let Some(id) = unit else {
        if engine(vm).units.pet.is_some() {
            crate::trainer::pet_left(vm);
        }
        if engine_mut(vm).units.pet.take().is_some() {
            engine_mut(vm).world.pets = Pets::default();
            let player = vm.str("player");
            fire(vm, "UNIT_PET", &[player]);
            fire(vm, "PET_BAR_UPDATE", &[]);
            if !spells_before.is_empty() {
                fire(vm, "SPELLS_CHANGED", &[]);
            }
        }
        return Ok(vec![]);
    };
    let opts = match c.arg(2) {
        Value::Table(t) => Some(t),
        _ => None,
    };
    let new = pet(vm) != Some(id);
    if new {
        let bar = default_bar();
        engine_mut(vm).world.pets = Pets {
            hunter: true,
            happiness: 3.0,
            loyalty: String::new(),
            xp: (0.0, 0.0),
            actions: bar,
            spells: None,
            icon: Texture::None,
            attacking: false,
            stats: crate::stats::defaults(),
            training_points: (0.0, 0.0),
        };
    }
    let (mut happy_changed, mut xp_changed, mut bar_changed) = (false, false, false);
    let points_before = if new {
        (0.0, 0.0)
    } else {
        engine(vm).world.pets.training_points
    };
    if let Some(t) = opts {
        if let Value::Bool(b) = get(vm, t, "hunter") {
            engine_mut(vm).world.pets.hunter = b;
        }
        if let Value::Num(n) = get(vm, t, "happiness") {
            happy_changed = engine(vm).world.pets.happiness != n;
            engine_mut(vm).world.pets.happiness = n;
        }
        if let Value::Str(s) = get(vm, t, "loyalty") {
            let s = String::from_utf8_lossy(vm.str_bytes(s)).into_owned();
            engine_mut(vm).world.pets.loyalty = s;
        }
        let (xp, max) = engine(vm).world.pets.xp;
        let xp = match get(vm, t, "xp") {
            Value::Num(n) => n,
            _ => xp,
        };
        let max = match get(vm, t, "xpMax") {
            Value::Num(n) => n,
            _ => max,
        };
        xp_changed = (xp, max) != engine(vm).world.pets.xp;
        engine_mut(vm).world.pets.xp = (xp, max);
        if let Value::Table(list) = get(vm, t, "actions") {
            bar_changed = true;
            for slot in 1..=SLOTS {
                let Value::Table(a) = vm.heap.table(list).get(Value::Num(slot as f64)) else {
                    continue;
                };
                let action = action_of(vm, a);
                engine_mut(vm).world.pets.actions[slot - 1] = Some(action);
            }
        }
        if let Value::Table(list) = get(vm, t, "spells") {
            let n = vm.heap.table(list).border();
            let mut spells = Vec::with_capacity(n);
            for i in 1..=n {
                if let Value::Table(s) = vm.heap.table(list).get(Value::Num(i as f64)) {
                    spells.push(book_spell_of(vm, s)?);
                }
            }
            engine_mut(vm).world.pets.spells = Some(spells);
        }
        let icon = get(vm, t, "icon");
        if !icon.is_nil() {
            engine_mut(vm).world.pets.icon = Texture::of(vm, icon);
        }
        let (total, used) = engine(vm).world.pets.training_points;
        let total = match get(vm, t, "trainingPoints") {
            Value::Num(n) => n,
            _ => total,
        };
        let used = match get(vm, t, "trainingPointsUsed") {
            Value::Num(n) => n,
            _ => used,
        };
        engine_mut(vm).world.pets.training_points = (total, used);
    }
    let points_changed = engine(vm).world.pets.training_points != points_before;
    let player = vm.str("player");
    let pet_token = vm.str("pet");
    if new {
        engine_mut(vm).units.pet = Some(id);
        let spells_changed = book_ids(vm) != spells_before;
        fire(vm, "UNIT_PET", &[player]);
        fire(vm, "PET_BAR_UPDATE", &[]);
        fire(vm, "UNIT_HAPPINESS", &[pet_token]);
        if points_changed {
            fire(vm, "UNIT_PET_TRAINING_POINTS", &[pet_token]);
        }
        if spells_changed {
            fire(vm, "SPELLS_CHANGED", &[]);
        }
        return Ok(vec![]);
    }
    let spells_changed = book_ids(vm) != spells_before;
    if happy_changed {
        fire(vm, "UNIT_HAPPINESS", &[pet_token]);
    }
    if xp_changed {
        fire(vm, "UNIT_PET_EXPERIENCE", &[pet_token]);
    }
    if bar_changed {
        fire(vm, "PET_BAR_UPDATE", &[]);
    }
    if points_changed {
        fire(vm, "UNIT_PET_TRAINING_POINTS", &[pet_token]);
    }
    if spells_changed {
        fire(vm, "SPELLS_CHANGED", &[]);
    }
    Ok(vec![])
}

fn text_field(vm: &mut Vm, t: TableRef, key: &str) -> String {
    match get(vm, t, key) {
        Value::Str(s) => String::from_utf8_lossy(vm.str_bytes(s)).into_owned(),
        _ => String::new(),
    }
}

/// A `spells` entry: `{ spell, name, subName?, icon?, passive?, autocast?,
/// autocastAllowed? }` (`autocast` given, true or false: it may autocast).
fn book_spell_of(vm: &mut Vm, t: TableRef) -> Result<BookSpell, wowlua_vm::LuaError> {
    let Value::Num(spell) = get(vm, t, "spell") else {
        return Err(vm.error("setPet: each of spells needs its spell ID (spell)"));
    };
    let autocast = get(vm, t, "autocast");
    let icon = get(vm, t, "icon");
    Ok(BookSpell {
        spell,
        name: text_field(vm, t, "name"),
        sub_name: text_field(vm, t, "subName"),
        texture: Texture::of(vm, icon),
        passive: get(vm, t, "passive").truthy(),
        autocast_allowed: !autocast.is_nil() || get(vm, t, "autocastAllowed").truthy(),
        autocast: autocast.truthy(),
    })
}

/// The pet's spellbook: `spells`, else its bar's spells in the bar's order.
fn book_spells(p: &Pets) -> Vec<BookSpell> {
    if let Some(spells) = &p.spells {
        return spells.clone();
    }
    p.actions
        .iter()
        .flatten()
        .filter(|a| !a.token)
        .filter_map(|a| {
            Some(BookSpell {
                spell: a.spell?,
                name: a.name.clone(),
                sub_name: String::new(),
                texture: a.texture.clone(),
                passive: false,
                autocast_allowed: a.autocast_allowed,
                autocast: a.autocast,
            })
        })
        .collect()
}

/// The player's pet's spellbook (none without a pet).
fn book(vm: &Vm) -> Vec<BookSpell> {
    if pet(vm).is_none() {
        return Vec::new();
    }
    book_spells(&engine(vm).world.pets)
}

fn book_ids(vm: &Vm) -> Vec<f64> {
    book(vm).iter().map(|s| s.spell).collect()
}

/// The pet's spell at a spellbook slot (from 1, taken whole).
fn book_spell(vm: &Vm, slot: Option<f64>) -> Option<BookSpell> {
    let slot = slot?.trunc();
    if slot < 1.0 {
        return None;
    }
    book(vm).get(slot as usize - 1).cloned()
}

/// Sets the autocast of `spell` in the book and in each bar slot holding
/// it, where it may autocast.
fn set_autocast(vm: &mut Vm, spell: f64, on: bool) {
    let pets = &mut engine_mut(vm).world.pets;
    for s in pets.spells.iter_mut().flatten() {
        if s.spell == spell && s.autocast_allowed {
            s.autocast = on;
        }
    }
    for a in pets.actions.iter_mut().flatten() {
        if !a.token && a.spell == Some(spell) && a.autocast_allowed {
            a.autocast = on;
        }
    }
}

/// `C_SpellBook.HasPetSpells()` with a pet: the number of its spells and
/// its kind's token (`"PET"`, a hunter's; `"DEMON"`), nothing when it has
/// none (as the documentation says). `None` without a pet: the recorded
/// answer stands.
pub fn has_pet_spells(vm: &mut Vm) -> Option<Vec<Value>> {
    pet(vm)?;
    let n = book(vm).len();
    if n == 0 {
        return Some(vec![]);
    }
    let token = if engine(vm).world.pets.hunter {
        "PET"
    } else {
        "DEMON"
    };
    Some(vec![Value::Num(n as f64), vm.str(token)])
}

fn has_pet_spells_global(vm: &mut Vm, _c: NativeCall) -> Ret {
    Ok(has_pet_spells(vm).unwrap_or_default())
}

/// A spellbook function's answer for the pet's bank (`stats.rs`), by its
/// stat's key: `None` where the pet has no spell at the slot, or the
/// function is not modelled for the pet (the answer stays the empty one).
pub fn book_answer(vm: &mut Vm, key: &str, slot: Option<f64>) -> Option<Vec<Value>> {
    let s = book_spell(vm, slot)?;
    // `Enum.SpellBookItemType.PetAction`.
    const PET_ACTION: f64 = 3.0;
    Some(match key {
        "spellBookItem" => {
            let t = vm.new_table();
            let name = vm.str(&s.name);
            let sub = vm.str(&s.sub_name);
            let icon = s.texture.value(vm);
            for (k, v) in [
                ("actionID", Value::Num(s.spell)),
                ("spellID", Value::Num(s.spell)),
                ("itemType", Value::Num(PET_ACTION)),
                ("name", name),
                ("subName", sub),
                ("iconID", icon),
                ("isPassive", Value::Bool(s.passive)),
                ("isOffSpec", Value::Bool(false)),
            ] {
                let k = vm.str(k);
                let _ = vm.heap.table_mut(t).set(k, v);
            }
            vec![Value::Table(t)]
        }
        "spellBookItemName" => vec![vm.str(&s.name), vm.str(&s.sub_name)],
        "spellBookItemTexture" => vec![s.texture.value(vm)],
        "spellBookItemType" => vec![
            Value::Num(PET_ACTION),
            Value::Num(s.spell),
            Value::Num(s.spell),
        ],
        "spellBookItemPassive" => vec![Value::Bool(s.passive)],
        "spellBookItemAutoCast" => vec![Value::Bool(s.autocast_allowed), Value::Bool(s.autocast)],
        "spellBookItemLink" => {
            let id = s.spell as i64;
            vec![vm.str(&format!("|cff71d5ff|Hspell:{id}:0|h[{}]|h|r", s.name))]
        }
        _ => return None,
    })
}

/// The pet's spell at a slot of its spellbook, for the cursor: its ID.
pub fn book_spell_id(vm: &Vm, slot: f64) -> Option<f64> {
    book_spell(vm, Some(slot)).map(|s| s.spell)
}

/// The texture of the pet's spell at a slot of its spellbook.
pub fn book_texture(vm: &mut Vm, slot: f64) -> Value {
    match book_spell(vm, Some(slot)) {
        Some(s) => s.texture.value(vm),
        None => Value::Nil,
    }
}

/// Whether `spell` is in the pet's spellbook.
pub fn in_book(vm: &Vm, spell: f64) -> bool {
    book(vm).iter().any(|s| s.spell == spell)
}

/// The pet's training points, all and spent (none without a pet).
pub fn training_points(vm: &Vm) -> (f64, f64) {
    match pet(vm) {
        Some(_) => engine(vm).world.pets.training_points,
        None => (0.0, 0.0),
    }
}

/// `C_PetInfo.GetPetTrainingPoints()`: the pet's training points, all and
/// spent; `0, 0` without a pet (as before the pet trainer, decision T618;
/// unverified).
fn get_pet_training_points(vm: &mut Vm, _c: NativeCall) -> Ret {
    let (total, used) = training_points(vm);
    Ok(vec![Value::Num(total), Value::Num(used)])
}

/// A pet trainer's service taught to the pet (decision T618): into its
/// spellbook (in place of a rank of the same name, else at its end), its
/// cost spent of the pet's training points (`UNIT_PET_TRAINING_POINTS`),
/// the spells' change told (`SPELLS_CHANGED`). Unverified: all of it.
pub fn teach(vm: &mut Vm, spell: f64, name: &str, rank: &str, icon: Value, cost: f64) {
    if pet(vm).is_none() {
        return;
    }
    let texture = Texture::of(vm, icon);
    let pets = &mut engine_mut(vm).world.pets;
    let mut spells = book_spells(pets);
    let new = BookSpell {
        spell,
        name: name.to_string(),
        sub_name: rank.to_string(),
        texture,
        passive: false,
        autocast_allowed: false,
        autocast: false,
    };
    match spells
        .iter_mut()
        .find(|s| s.name == name && !name.is_empty())
    {
        Some(old) => {
            let (allowed, on) = (old.autocast_allowed, old.autocast);
            *old = BookSpell {
                autocast_allowed: allowed,
                autocast: on,
                ..new
            };
        }
        None => spells.push(new),
    }
    pets.spells = Some(spells);
    pets.training_points.1 += cost;
    let pet_token = vm.str("pet");
    fire(vm, "UNIT_PET_TRAINING_POINTS", &[pet_token]);
    fire(vm, "SPELLS_CHANGED", &[]);
}

/// `C_SpellBook.ToggleSpellBookItemAutoCast(slot, bank)`: the pet's spell
/// there that may autocast switched, on its bar too (`PET_BAR_UPDATE`);
/// the player's bank nothing. Protected (`protection::PROTECTED`, decision
/// T600): only Blizzard's code gets here.
pub fn toggle_book_autocast(vm: &mut Vm, c: NativeCall) -> Ret {
    set_book_autocast(vm, &c, None)
}

/// `C_SpellBook.SetSpellBookItemAutoCastEnabled(slot, bank, enabled)`:
/// as the toggle, to `enabled`.
pub fn set_book_autocast_enabled(vm: &mut Vm, c: NativeCall) -> Ret {
    let on = vm.hidden(c.arg(3)).truthy();
    set_book_autocast(vm, &c, Some(on))
}

fn set_book_autocast(vm: &mut Vm, c: &NativeCall, to: Option<bool>) -> Ret {
    if !matches!(vm.hidden(c.arg(2)), Value::Num(b) if b == 1.0) {
        return Ok(vec![]);
    }
    let slot = match vm.hidden(c.arg(1)) {
        Value::Num(n) => Some(n),
        _ => None,
    };
    let Some(s) = book_spell(vm, slot) else {
        return Ok(vec![]);
    };
    if !s.autocast_allowed {
        return Ok(vec![]);
    }
    let on = to.unwrap_or(!s.autocast);
    if on != s.autocast {
        set_autocast(vm, s.spell, on);
        fire(vm, "PET_BAR_UPDATE", &[]);
    }
    Ok(vec![])
}

/// `GetPetIcon()`: the pet's icon, else its first spell's; nil without a
/// pet (the full probe) or either (unverified).
fn get_pet_icon(vm: &mut Vm, _c: NativeCall) -> Ret {
    if pet(vm).is_none() {
        return Ok(vec![Value::Nil]);
    }
    let icon = match &engine(vm).world.pets.icon {
        Texture::None => book(vm)
            .first()
            .map(|s| s.texture.clone())
            .unwrap_or_default(),
        t => t.clone(),
    };
    Ok(vec![icon.value(vm)])
}

/// An `actions` entry: `{ spell, name, icon, autocast?, autocastAllowed? }`
/// or `{ token = "PET_ACTION_ATTACK", texture = "PET_ATTACK_TEXTURE",
/// active? }`.
fn action_of(vm: &mut Vm, t: TableRef) -> Action {
    let token = get(vm, t, "token");
    let active = get(vm, t, "active").truthy();
    if let Value::Str(_) = token {
        let name = match token {
            Value::Str(s) => String::from_utf8_lossy(vm.str_bytes(s)).into_owned(),
            _ => String::new(),
        };
        return Action {
            name,
            texture: {
                let v = get(vm, t, "texture");
                Texture::of(vm, v)
            },
            token: true,
            spell: None,
            active,
            autocast_allowed: false,
            autocast: false,
        };
    }
    let name = match get(vm, t, "name") {
        Value::Str(s) => String::from_utf8_lossy(vm.str_bytes(s)).into_owned(),
        _ => String::new(),
    };
    let autocast = get(vm, t, "autocast").truthy();
    Action {
        name,
        texture: {
            let v = get(vm, t, "icon");
            Texture::of(vm, v)
        },
        token: false,
        spell: match get(vm, t, "spell") {
            Value::Num(n) => Some(n),
            _ => None,
        },
        active,
        autocast_allowed: autocast || get(vm, t, "autocastAllowed").truthy(),
        autocast,
    }
}

fn slot_arg(vm: &mut Vm, c: &NativeCall) -> Option<usize> {
    match vm.hidden(c.arg(1)) {
        Value::Num(n) if (1.0..=SLOTS as f64).contains(&n) => Some(n as usize - 1),
        _ => None,
    }
}

fn action(vm: &mut Vm, c: &NativeCall) -> Option<Action> {
    pet(vm)?;
    let i = slot_arg(vm, c)?;
    engine(vm).world.pets.actions.get(i).cloned().flatten()
}

/// `HasPetUI()`: a pet, and whether a hunter's (recorded without one:
/// `false, false`).
fn has_pet_ui(vm: &mut Vm, _c: NativeCall) -> Ret {
    let has = pet(vm).is_some();
    Ok(vec![
        Value::Bool(has),
        Value::Bool(has && engine(vm).world.pets.hunter),
    ])
}

/// `PetHasActionBar()`: with a pet (recorded without one: false).
fn pet_has_action_bar(vm: &mut Vm, _c: NativeCall) -> Ret {
    Ok(vec![Value::Bool(pet(vm).is_some())])
}

/// `GetPetActionInfo(slot)`: name, texture, isToken, isActive,
/// autoCastAllowed, autoCastEnabled, spellID, checksRange, inRange.
fn get_pet_action_info(vm: &mut Vm, c: NativeCall) -> Ret {
    let Some(a) = action(vm, &c) else {
        return Ok(vec![]);
    };
    let name = vm.str(&a.name);
    let texture = a.texture.value(vm);
    Ok(vec![
        name,
        texture,
        Value::Bool(a.token),
        Value::Bool(a.active),
        Value::Bool(a.autocast_allowed),
        Value::Bool(a.autocast),
        a.spell.map_or(Value::Nil, Value::Num),
        Value::Bool(false),
        Value::Bool(false),
    ])
}

/// `GetPetActionCooldown(slot)`: none, `0, 0, 0` (recorded without a pet,
/// every slot; with one unverified).
fn get_pet_action_cooldown(_vm: &mut Vm, _c: NativeCall) -> Ret {
    Ok(vec![Value::Num(0.0), Value::Num(0.0), Value::Num(0.0)])
}

/// `GetPetActionSlotUsable(slot)`: an action there, the pet alive; with
/// no pet, any slot (the full probe: -1, 0, 1 and 2 true without a pet;
/// unverified why).
fn get_pet_action_slot_usable(vm: &mut Vm, c: NativeCall) -> Ret {
    if pet(vm).is_none() {
        return Ok(vec![Value::Bool(true)]);
    }
    let usable = action(vm, &c).is_some() && pet_alive(vm);
    Ok(vec![Value::Bool(usable)])
}

fn pet_uses_pet_frame(vm: &mut Vm, _c: NativeCall) -> Ret {
    Ok(vec![Value::Bool(pet(vm).is_some())])
}

fn pet_alive(vm: &Vm) -> bool {
    pet(vm).is_some_and(|id| !engine(vm).units.list[id.0].dead)
}

/// `GetPetActionsUsable()`: the pet alive.
fn get_pet_actions_usable(vm: &mut Vm, _c: NativeCall) -> Ret {
    Ok(vec![Value::Bool(pet_alive(vm))])
}

/// `IsPetAttackAction(slot)`.
fn is_pet_attack_action(vm: &mut Vm, c: NativeCall) -> Ret {
    let attack = action(vm, &c).is_some_and(|a| a.token && a.name == "PET_ACTION_ATTACK");
    Ok(vec![Value::Bool(attack)])
}

fn is_pet_attack_active(vm: &mut Vm, _c: NativeCall) -> Ret {
    Ok(vec![Value::Bool(engine(vm).world.pets.attacking)])
}

/// `C_PetInfo.GetPetHappiness()`: the happiness, the damage it deals in
/// percent, the loyalty's rate.
fn get_pet_happiness(vm: &mut Vm, _c: NativeCall) -> Ret {
    if pet(vm).is_none() {
        return Ok(vec![]);
    }
    let h = engine(vm).world.pets.happiness;
    let damage = match h as i64 {
        1 => 75.0,
        2 => 100.0,
        _ => 125.0,
    };
    Ok(vec![Value::Num(h), Value::Num(damage), Value::Num(0.0)])
}

/// `C_PetInfo.GetPetLoyalty()`: the loyalty's name.
fn get_pet_loyalty(vm: &mut Vm, _c: NativeCall) -> Ret {
    // No pet: nothing (the full probe, 1.60.1, a paladin).
    if engine(vm).units.pet.is_none() {
        return Ok(vec![]);
    }
    let l = engine(vm).world.pets.loyalty.clone();
    Ok(vec![vm.str(&l)])
}

/// `GetPetExperience()`: the experience and the level's end.
fn get_pet_experience(vm: &mut Vm, _c: NativeCall) -> Ret {
    let (xp, max) = engine(vm).world.pets.xp;
    Ok(vec![Value::Num(xp), Value::Num(max)])
}

/// The pet attacks (`PET_ATTACK_START`), its attack token active.
fn attack(vm: &mut Vm) {
    if pet(vm).is_none() || engine(vm).world.pets.attacking {
        return;
    }
    engine_mut(vm).world.pets.attacking = true;
    set_active(vm, &["PET_ACTION_ATTACK"], &["PET_ACTION_ATTACK"]);
    fire(vm, "PET_ATTACK_START", &[]);
    fire(vm, "PET_BAR_UPDATE", &[]);
}

fn stop_attack(vm: &mut Vm) {
    if !engine(vm).world.pets.attacking {
        return;
    }
    engine_mut(vm).world.pets.attacking = false;
    set_active(vm, &["PET_ACTION_ATTACK"], &[]);
    fire(vm, "PET_ATTACK_STOP", &[]);
    fire(vm, "PET_BAR_UPDATE", &[]);
}

/// Among the tokens `group`, those in `on` active, the others not.
fn set_active(vm: &mut Vm, group: &[&str], on: &[&str]) {
    for a in engine_mut(vm).world.pets.actions.iter_mut().flatten() {
        if a.token && group.contains(&a.name.as_str()) {
            a.active = on.contains(&a.name.as_str());
        }
    }
}

const COMMANDS: &[&str] = &["PET_ACTION_FOLLOW", "PET_ACTION_WAIT"];
const MODES: &[&str] = &[
    "PET_MODE_AGGRESSIVE",
    "PET_MODE_DEFENSIVE",
    "PET_MODE_PASSIVE",
    "PET_MODE_ASSIST",
    "PET_MODE_DEFENSIVEASSIST",
];

fn command(vm: &mut Vm, name: &str) {
    if name == "PET_ACTION_ATTACK" {
        attack(vm);
        return;
    }
    if COMMANDS.contains(&name) {
        stop_attack(vm);
        set_active(vm, COMMANDS, &[name]);
    } else if MODES.contains(&name) {
        set_active(vm, MODES, &[name]);
    }
    fire(vm, "PET_BAR_UPDATE", &[]);
}

/// `CastPetAction(slot)`: a token's command, a spell's nothing yet.
fn cast_pet_action(vm: &mut Vm, c: NativeCall) -> Ret {
    if let Some(a) = action(vm, &c)
        && a.token
    {
        command(vm, &a.name);
    }
    Ok(vec![])
}

fn pet_attack(vm: &mut Vm, _c: NativeCall) -> Ret {
    attack(vm);
    Ok(vec![])
}

fn pet_stop_attack(vm: &mut Vm, _c: NativeCall) -> Ret {
    stop_attack(vm);
    Ok(vec![])
}

fn pet_follow(vm: &mut Vm, _c: NativeCall) -> Ret {
    command(vm, "PET_ACTION_FOLLOW");
    Ok(vec![])
}

fn pet_wait(vm: &mut Vm, _c: NativeCall) -> Ret {
    command(vm, "PET_ACTION_WAIT");
    Ok(vec![])
}

/// `TogglePetAutocast(slot)`: a spell's autocast on or off, in the pet's
/// spellbook too.
fn toggle_pet_autocast(vm: &mut Vm, c: NativeCall) -> Ret {
    let Some(i) = slot_arg(vm, &c) else {
        return Ok(vec![]);
    };
    if pet(vm).is_none() {
        return Ok(vec![]);
    }
    let changed = match engine_mut(vm).world.pets.actions.get_mut(i) {
        Some(Some(a)) if a.autocast_allowed => {
            a.autocast = !a.autocast;
            Some((a.spell, a.autocast))
        }
        _ => None,
    };
    if let Some((spell, on)) = changed {
        if let Some(spell) = spell {
            set_autocast(vm, spell, on);
        }
        fire(vm, "PET_BAR_UPDATE", &[]);
    }
    Ok(vec![])
}

pub fn behaviours() -> Vec<(&'static str, NativeFn)> {
    vec![
        ("HasPetUI", has_pet_ui),
        ("PetHasActionBar", pet_has_action_bar),
        // With a pet (the full probe: false without one).
        ("PetUsesPetFrame", pet_uses_pet_frame),
        ("GetPetActionInfo", get_pet_action_info),
        ("GetPetActionCooldown", get_pet_action_cooldown),
        ("GetPetActionSlotUsable", get_pet_action_slot_usable),
        ("GetPetActionsUsable", get_pet_actions_usable),
        ("IsPetAttackAction", is_pet_attack_action),
        ("IsPetAttackActive", is_pet_attack_active),
        ("C_PetInfo.GetPetHappiness", get_pet_happiness),
        ("C_PetInfo.GetPetLoyalty", get_pet_loyalty),
        ("C_PetInfo.GetPetTrainingPoints", get_pet_training_points),
        ("GetPetExperience", get_pet_experience),
        ("CastPetAction", cast_pet_action),
        ("PetAttack", pet_attack),
        ("PetStopAttack", pet_stop_attack),
        ("PetFollow", pet_follow),
        ("PetWait", pet_wait),
        ("TogglePetAutocast", toggle_pet_autocast),
        ("GetPetIcon", get_pet_icon),
        // The classic clients' name of `C_SpellBook.HasPetSpells`.
        ("HasPetSpells", has_pet_spells_global),
    ]
}
