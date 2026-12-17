//! The frame tree a front-end shows (spec debugger §18.12.1,
//! `wowlua/frameTree`).

use wowlua_vm::Vm;

/// The default tree starts at the frames without a parent, UIParent
/// among them though the engine made it (not `CreateFrame`): a frame made
/// on UIParent is under it (decision T359).
#[test]
fn the_default_tree_holds_uiparents_frames() {
    let mut vm = Vm::wow();
    wowlua_engine::install(&mut vm, "camelot").expect("installs");
    let f = vm
        .load_as(
            b"local f = CreateFrame('Frame', 'TreeDemo', UIParent) f:SetSize(10, 10) f:SetPoint('CENTER')",
            "@MyAddon/main.lua",
            "MyAddon",
        )
        .expect("compiles");
    vm.call(f, &[]).expect("runs");
    let tree = wowlua_debug::ui::frame_tree(&mut vm, None, false).expect("a tree");
    let roots = tree.as_array().expect("a list");
    let ui_parent = roots
        .iter()
        .find(|n| n["name"] == "UIParent")
        .expect("UIParent among the roots");
    let children = ui_parent["children"]
        .as_array()
        .expect("UIParent's children");
    assert!(
        children.iter().any(|n| n["name"] == "TreeDemo"),
        "{ui_parent:#}"
    );
    // The client's frames are marked Blizzard's, the addon's not (T496).
    assert_eq!(ui_parent["blizzard"], true);
    let demo = children.iter().find(|n| n["name"] == "TreeDemo").unwrap();
    assert!(demo.get("blizzard").is_none(), "{demo:#}");
}

/// A frame an addon's XML file makes is the addon's, not Blizzard's: no
/// Lua line made it, so it is placed at its element (decision T484), and
/// Blizzard's own XML frames stay Blizzard's (T496).
#[test]
#[allow(clippy::disallowed_methods)] // (the test sets up its files on the disk)
fn an_addons_xml_frames_are_not_blizzards() {
    let root = tempfile::tempdir().expect("a folder");
    let interface = root.path().join("Interface");
    let blizzard = interface.join("AddOns/Blizzard_Box");
    std::fs::create_dir_all(&blizzard).unwrap();
    std::fs::write(blizzard.join("Blizzard_Box.toc"), "Box.xml\n").unwrap();
    std::fs::write(
        blizzard.join("Box.xml"),
        r#"<Ui><Frame name="BlizzardXmlBox" parent="UIParent"><Size x="10" y="10"/><Anchors><Anchor point="CENTER"/></Anchors></Frame></Ui>"#,
    )
    .unwrap();
    let mut vm = Vm::wow();
    wowlua_engine::install(&mut vm, "camelot").expect("installs");
    let report = wowlua_engine::ui::load(&mut vm, &interface, None);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let addon = root.path().join("MyAddon");
    std::fs::create_dir_all(&addon).unwrap();
    std::fs::write(
        addon.join("Frames.xml"),
        r#"<Ui><Frame name="AddonXmlBox" parent="UIParent"><Size x="10" y="10"/><Anchors><Anchor point="CENTER"/></Anchors>
  <Layers><Layer><Texture parentKey="Bg" setAllPoints="true"/></Layer></Layers>
</Frame></Ui>"#,
    )
    .unwrap();
    let table = wowlua_vm::Value::Table(vm.new_table());
    wowlua_engine::ui::load_user_file(&mut vm, &addon, "Frames.xml", "MyAddon", table);
    let tree = wowlua_debug::ui::frame_tree(&mut vm, None, false).expect("a tree");
    let ui_parent = tree
        .as_array()
        .expect("a list")
        .iter()
        .find(|n| n["name"] == "UIParent")
        .expect("UIParent among the roots");
    let children = ui_parent["children"].as_array().expect("its children");
    let named = |name: &str| {
        children
            .iter()
            .find(|n| n["name"] == name)
            .unwrap_or_else(|| panic!("{name} under UIParent: {ui_parent:#}"))
    };
    assert_eq!(named("BlizzardXmlBox")["blizzard"], true);
    let mine = named("AddonXmlBox");
    assert!(mine.get("blizzard").is_none(), "{mine:#}");
    // Its texture, made by its own tag, is the addon's too.
    let regions = mine["children"].as_array().expect("its texture");
    assert!(
        regions.iter().all(|r| r.get("blizzard").is_none()),
        "{mine:#}"
    );
}
