//! Script API registry. Both the editor validator/palette and the loaders use these names.
//!
//! The spell table is the default [`Catalog`] and has to stay in sync with `ScriptVm.cs` in SaS1Resalter and SaS2Resalter.
//! Other apps install their own with [`set_catalog`].

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// One typed parameter of a catalog function or event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamDef {
    pub name: &'static str,
    /// Selects the choices shown by the argument picker, see [`set_choices`].
    pub ty: &'static str,
    /// Expression text used until the user changes the input. Empty means 0.
    pub default: &'static str,
}

/// A rule starter. `outputs` are the values it hands to the nodes behind it.
#[derive(Clone, Copy, Debug)]
pub struct EventDef {
    pub name: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub params: &'static [ParamDef],
    pub outputs: &'static [&'static str],
    pub doc: &'static str,
}

/// Everything the editor offers in its menus.
#[derive(Clone, Copy, Debug)]
pub struct Catalog {
    pub functions: &'static [ApiFn],
    /// Reference and palette categories in display order.
    pub categories: &'static [&'static str],
    /// Generic events. The spell catalog has none and uses the four fixed event nodes.
    pub events: &'static [EventDef],
    /// Names that exist elsewhere but not here, with the message the validator shows.
    pub unavailable: &'static [(&'static str, &'static str)],
    /// The editor is the main view of the app, so it has no Back button.
    pub standalone: bool,
}

impl Catalog {
    /// Catalogs with their own events list every function as its own node.
    pub fn is_extended(&self) -> bool {
        !self.events.is_empty()
    }
}

static SPELL_CATALOG: Catalog = Catalog {
    functions: API,
    categories: CATEGORIES,
    events: &[],
    unavailable: &[],
    standalone: false,
};

static ACTIVE: RwLock<&'static Catalog> = RwLock::new(&SPELL_CATALOG);

pub fn catalog() -> &'static Catalog {
    ACTIVE.read().map(|active| *active).unwrap_or(&SPELL_CATALOG)
}

/// Replace the nodes on offer. Apps other than Resalinated call this at startup and when the game changes.
pub fn set_catalog(catalog: &'static Catalog) {
    if let Ok(mut active) = ACTIVE.write() {
        *active = catalog;
    }
}

pub fn event_def(name: &str) -> Option<&'static EventDef> {
    catalog().events.iter().find(|e| e.name == name)
}

/// The validator message for a name this catalog does not have.
pub fn unavailable(name: &str) -> Option<&'static str> {
    catalog()
        .unavailable
        .iter()
        .find(|(other, _)| *other == name)
        .map(|(_, message)| *message)
}

/// One entry of an argument picker. `label` is only shown, `value` goes into the script.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

static CHOICES: RwLock<Option<HashMap<String, Arc<Vec<Choice>>>>> = RwLock::new(None);

/// Set the picker entries for a parameter type, for example the monster list of the running game.
pub fn set_choices(ty: &str, choices: Vec<Choice>) {
    if let Ok(mut all) = CHOICES.write() {
        all.get_or_insert_default().insert(ty.to_string(), Arc::new(choices));
    }
}

pub fn choices(ty: &str) -> Option<Arc<Vec<Choice>>> {
    CHOICES.read().ok()?.as_ref()?.get(ty).cloned()
}

/// The typed parameter behind an argument of a function or event node.
pub fn typed_param(name: &str, index: usize) -> Option<&'static ParamDef> {
    lookup(name)
        .map(|f| f.params)
        .or_else(|| event_def(name).map(|e| e.params))
        .and_then(|params| params.get(index))
}

#[derive(Clone, Copy, Debug)]
pub struct ApiFn {
    pub name: &'static str,
    pub min_args: usize,
    pub max_args: usize,
    /// False for commands that change the game state and return no value.
    pub returns_value: bool,
    pub category: &'static str,
    pub signature: &'static str,
    pub doc: &'static str,
    /// Shown in the simple palette when true.
    pub simple: bool,
    /// Node title in extended catalogs, empty for spells.
    pub title: &'static str,
    /// Typed parameters. Empty for spells, which take the names from the signature.
    pub params: &'static [ParamDef],
}

const fn q(
    name: &'static str,
    args: usize,
    category: &'static str,
    signature: &'static str,
    doc: &'static str,
    simple: bool,
) -> ApiFn {
    ApiFn {
        name,
        min_args: args,
        max_args: args,
        returns_value: true,
        category,
        signature,
        doc,
        simple,
        title: "",
        params: &[],
    }
}

const fn c(
    name: &'static str,
    args: usize,
    category: &'static str,
    signature: &'static str,
    doc: &'static str,
    simple: bool,
) -> ApiFn {
    ApiFn {
        name,
        min_args: args,
        max_args: args,
        returns_value: false,
        category,
        signature,
        doc,
        simple,
        title: "",
        params: &[],
    }
}

pub const API: &[ApiFn] = &[
    // Queries: caster state
    q("self_x", 0, "Caster", "self_x() -> x", "Caster world x position.", true),
    q("self_y", 0, "Caster", "self_y() -> y", "Caster world y position.", true),
    q("cast_x", 0, "Caster", "cast_x() -> x", "Cast trigger world x position (hand or cast point).", true),
    q("cast_y", 0, "Caster", "cast_y() -> y", "Cast trigger world y position (hand or cast point).", true),
    q("self_hp", 0, "Caster", "self_hp() -> hp", "Caster current health.", false),
    q("self_mp", 0, "Caster", "self_mp() -> mp", "Caster current focus or mana.", false),
    q("self_sp", 0, "Caster", "self_sp() -> sp", "Caster current stamina.", false),
    q("self_facing", 0, "Caster", "self_facing() -> dir", "Caster facing direction, 1 or -1.", false),
    q("aim_angle", 0, "Caster", "aim_angle() -> degrees", "Angle of the current aim direction in degrees.", true),
    q("time", 0, "Caster", "time() -> seconds", "Seconds since this cast started.", false),
    q("hit_target", 0, "Caster", "hit_target() -> id", "Enemy id hit by the current hit event, or -1.", false),
    // Queries: math
    q("rand", 2, "Math", "rand(min, max) -> number", "Random floating point number in [min, max).", true),
    q("rand_int", 2, "Math", "rand_int(min, max) -> int", "Random integer in [min, max].", false),
    q("abs", 1, "Math", "abs(x) -> number", "Absolute value.", true),
    q("clamp", 3, "Math", "clamp(x, lo, hi) -> number", "Clamp x between lo and hi.", true),
    q("min", 2, "Math", "min(a, b) -> number", "Smaller of a and b.", true),
    q("max", 2, "Math", "max(a, b) -> number", "Larger of a and b.", true),
    q("sin", 1, "Math", "sin(degrees) -> number", "Sine of an angle in degrees.", false),
    q("cos", 1, "Math", "cos(degrees) -> number", "Cosine of an angle in degrees.", false),
    q("sqrt", 1, "Math", "sqrt(x) -> number", "Square root.", false),
    q("dist", 4, "Math", "dist(x1, y1, x2, y2) -> number", "Distance between two points.", false),
    q("angle_to", 4, "Math", "angle_to(x1, y1, x2, y2) -> degrees", "Angle from point 1 to point 2 in degrees.", false),
    // Queries: enemies and lists
    q("enemy_list", 0, "Enemies", "enemy_list() -> list", "List of enemy ids in range.", true),
    q("enemy_alive", 1, "Enemies", "enemy_alive(id) -> bool", "True while the enemy id still exists.", false),
    q("enemy_x", 1, "Enemies", "enemy_x(id) -> x", "Enemy world x position.", false),
    q("enemy_y", 1, "Enemies", "enemy_y(id) -> y", "Enemy world y position.", false),
    q("enemy_hp", 1, "Enemies", "enemy_hp(id) -> hp", "Enemy current health.", false),
    q("enemy_distance", 1, "Enemies", "enemy_distance(id) -> distance", "Distance from the caster to the enemy.", false),
    q("list_len", 1, "Enemies", "list_len(list) -> int", "Number of items in a list.", false),
    q("list_get", 2, "Enemies", "list_get(list, index) -> value", "Item at index in a list.", false),
    // Commands: projectiles and effects
    c("spawn_projectile", 7, "Projectiles", "spawn_projectile(kind, x, y, angle, speed, damage, element)", "Spawn a projectile or missile from the point at the given angle and speed.", true),
    c("spawn_effect", 5, "Effects", "spawn_effect(kind, x, y, angle, scale)", "Spawn a visual effect at the point.", true),
    // Commands: combat
    c("damage_area", 5, "Combat", "damage_area(x, y, radius, damage, element)", "Damage all enemies inside the circle.", true),
    c("damage_enemy", 3, "Combat", "damage_enemy(id, damage, element)", "Damage one enemy by id.", false),
    c("heal", 1, "Combat", "heal(amount)", "Heal the caster.", true),
    // Commands: buffs and motion
    c("apply_buff", 2, "Buffs", "apply_buff(id, duration)", "Apply a game buff id to the caster for the given seconds.", false),
    c("teleport", 2, "Motion", "teleport(x, y)", "Move the caster to the point.", false),
    c("dash", 2, "Motion", "dash(angle, speed)", "Push the caster in a direction.", false),
    // Commands: spell control
    c("set_cooldown", 1, "Spell", "set_cooldown(seconds)", "Override the cooldown for this cast.", false),
    c("cancel_spell", 0, "Spell", "cancel_spell()", "End the spell instance without running expire.", false),
    // Commands: audio and debug
    c("play_sound", 1, "Audio", "play_sound(name)", "Play a game sound by bank name.", true),
    c("debug", 1, "Debug", "debug(value)", "Log a value to the script log for testing.", true),
];

/// Parameter names parsed from the signature, used for node argument labels.
pub fn param_names(func: &ApiFn) -> Vec<&'static str> {
    if !func.params.is_empty() {
        return func.params.iter().map(|p| p.name).collect();
    }
    let sig = func.signature;
    let Some(start) = sig.find('(') else {
        return Vec::new();
    };
    let rest = &sig[start + 1..];
    let Some(end) = rest.find(')') else {
        return Vec::new();
    };
    rest[..end]
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn lookup(name: &str) -> Option<&'static ApiFn> {
    catalog().functions.iter().find(|f| f.name == name)
}

pub fn is_command(name: &str) -> bool {
    lookup(name).is_some_and(|f| !f.returns_value)
}

/// Palette categories in display order.
pub const CATEGORIES: &[&str] = &[
    "Caster",
    "Projectiles",
    "Effects",
    "Combat",
    "Buffs",
    "Motion",
    "Spell",
    "Enemies",
    "Math",
    "Audio",
    "Debug",
];

pub fn elements() -> &'static [&'static str] {
    &["blunt", "slash", "poison", "fire", "lightning", "holy", "arcane"]
}

/// Projectile kinds recognized by the SaS1 and SaS2 loaders.
pub fn projectile_kinds() -> &'static [&'static str] {
    &[
        "fire_orb",
        "fireball",
        "bolt",
        "great_bolt",
        "great_fireball",
        "storm",
        "lit_storm",
        "great_storm",
        "poison_gas",
        "poison_gas_instant",
        "revive",
        "starfall",
        "seeker",
        "lobbed",
        "firepot",
        "grenade",
        "magic_ranged",
        "runic",
    ]
}

static CUSTOM_PROJECTILES: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// Custom projectile names of the open preset, which spawn_projectile also accepts as a kind.
pub fn set_custom_projectiles(names: Vec<String>) {
    if let Ok(mut custom) = CUSTOM_PROJECTILES.write() {
        *custom = names;
    }
}

pub fn custom_projectiles() -> Vec<String> {
    CUSTOM_PROJECTILES
        .read()
        .map(|names| names.clone())
        .unwrap_or_default()
}

/// Finite string choices for an API argument, shown by the node editor picker.
pub fn arg_choices(function: &str, param: &str) -> Option<&'static [&'static str]> {
    match (function, param) {
        ("spawn_projectile", "kind") => Some(projectile_kinds()),
        ("spawn_projectile" | "damage_area" | "damage_enemy", "element") => Some(elements()),
        _ => None,
    }
}

/// Check a literal string argument against the finite choices of an API parameter.
/// Returns a warning message when the value is not recognized; non-choice parameters and
/// functions return None.
pub fn bad_literal_argument(function: &str, index: usize, value: &str) -> Option<String> {
    let def = lookup(function)?;
    let param = param_names(def).get(index).copied()?;
    let choices = arg_choices(function, param)?;
    let custom = (function, param) == ("spawn_projectile", "kind")
        && custom_projectiles()
            .iter()
            .any(|name| name.eq_ignore_ascii_case(value));
    if custom || choices.iter().any(|choice| choice.eq_ignore_ascii_case(value)) {
        None
    } else {
        Some(format!("{}: unknown {} '{}'", function, param, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_choices_cover_projectile_kind_and_elements() {
        assert!(arg_choices("spawn_projectile", "kind").is_some_and(|c| c.contains(&"fire_orb")));
        assert_eq!(arg_choices("spawn_projectile", "element"), Some(elements()));
        assert_eq!(arg_choices("damage_area", "element"), Some(elements()));
        assert_eq!(arg_choices("damage_enemy", "element"), Some(elements()));
        assert!(arg_choices("spawn_effect", "kind").is_none());
        assert!(arg_choices("heal", "amount").is_none());
    }

    #[test]
    fn bad_literal_argument_flags_unknown_choices() {
        assert!(bad_literal_argument("spawn_projectile", 0, "fire_orb").is_none());
        assert!(bad_literal_argument("spawn_projectile", 6, "fire").is_none());
        assert!(bad_literal_argument("damage_area", 4, "arcane").is_none());
        assert!(
            bad_literal_argument("spawn_projectile", 0, "not_a_kind")
                .unwrap()
                .contains("unknown kind 'not_a_kind'")
        );
        assert!(
            bad_literal_argument("damage_enemy", 2, "ice")
                .unwrap()
                .contains("unknown element 'ice'")
        );
        assert!(bad_literal_argument("play_sound", 0, "anything").is_none());
    }
}
