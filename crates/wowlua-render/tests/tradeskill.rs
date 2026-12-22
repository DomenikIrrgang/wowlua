//! The professions' recipes from the client's tables (decision T470),
//! against the windows the client recorded (`wowlua-engine/data/
//! camelot-tradeskill.txt`: blacksmithing and mining), the character's part
//! of each answer kept, on the WoW installation of this machine; skipped
//! where there is none.

/// What the build changed since the recording (1.60.1.70425): on 70888
/// Coarse Grinding Stone (recipe 3326) goes grey at skill 90, where the
/// recording has 75 (`maxTrivialLevel`; nothing else of it changed); on
/// 71542 four recipes go grey 5 skill points sooner, the Justice and Glory
/// sets are item level 60 instead of 61, and 32 recipes take fewer
/// materials (until the windows are recorded again: tests/ingame/PROBES.md,
/// "The Camelot update").
const NEWER: &[&str] = &[
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(3326)\n",
    // 71542
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1230171)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1263041)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292945)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292946)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292947)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292948)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292949)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292950)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292951)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292952)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292953)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292954)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292955)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292956)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292981)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292982)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292983)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292984)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292985)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292986)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292987)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeInfo(1292988)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252298, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252303, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252308, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252310, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252311, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252312, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252313, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252314, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252317, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252318, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252319, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252320, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252321, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252322, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252323, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252324, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252325, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252326, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252327, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252328, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252329, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252330, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252331, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252332, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252333, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252334, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252344, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252345, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252346, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252362, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252363, false)\n",
    "BLACKSMITHING C_TradeSkillUI.GetRecipeSchematic(1252368, false)\n",
    "MINING C_TradeSkillUI.GetRecipeInfo(1230161)\n",
    "MINING C_TradeSkillUI.GetRecipeInfo(1262975)\n",
];

#[test]
fn the_client_recipes_answer_as_recorded() {
    let root = std::env::var_os("WOWLUA_WOW_PATH")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "/Applications/World of Warcraft".into());
    let storage = wowlua_casc::FsStorage { root };
    let Some(product) = wowlua_casc::Casc::product_of_folder(&storage, "_forever_") else {
        eprintln!("no camelot client: skipped");
        return;
    };
    let casc = std::sync::Arc::new(wowlua_casc::Casc::open(Box::new(storage), &product).unwrap());
    let data = wowlua_render::client::CascClientData::new(Box::new(move || Some(casc.clone())));
    let (checked, wrong) = wowlua_engine::tradeskill::compare_with_client(&data);
    let wrong: Vec<String> = wrong
        .into_iter()
        .filter(|w| !NEWER.iter().any(|n| w.starts_with(n)))
        .collect();
    eprintln!("{checked} answers, {} differ", wrong.len());
    assert!(checked >= 1600, "{checked}");
    assert!(
        wrong.is_empty(),
        "{} of {checked}:\n{}",
        wrong.len(),
        wrong
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
