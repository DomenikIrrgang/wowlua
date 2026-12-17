//! A plain addon (a TOC, no `wowlua.json`) runs as the client has it: from
//! its own folder, unbuilt, with its own paths and metadata, a file that
//! does not load reported while the rest loads, and nothing written in it.

use std::path::Path;

use wowlua_driver::project::{LoadOptions, load_projects};
use wowlua_test::runs::{self, Switches};
use wowlua_vm::Value;

const FILES: [(&str, &str); 4] = [
    (
        "Plain.toc",
        "## Interface: 120100\n## Title: Plain\n## Version: 2.3.4\n\nBroken.lua\nCore.lua\nWindow.xml\n",
    ),
    // Not Lua 5.1: the client refuses this file and loads the next.
    ("Broken.lua", "local n = 1\nn += 1\nPlainBroken = n\n"),
    (
        "Core.lua",
        "PlainLoaded = true\nlocal get = C_AddOns and C_AddOns.GetAddOnMetadata or GetAddOnMetadata\nPlainVersion = get(\"Plain\", \"Version\")\nfunction PlainFail() error(\"plain failure\") end\n",
    ),
    (
        "Window.xml",
        "<Ui>\n  <Frame name=\"PlainWindow\" parent=\"UIParent\"/>\n</Ui>\n",
    ),
];

fn listing(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = wowlua_host::read_dir(dir)
        .unwrap()
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, wowlua_host::read(&p).unwrap_or_default())
        })
        .collect();
    out.sort();
    out
}

fn text(vm: &wowlua_vm::Vm, v: Value) -> String {
    match v {
        Value::Str(s) => String::from_utf8_lossy(vm.str_bytes(s)).into_owned(),
        other => format!("{other:?}"),
    }
}

#[test]
fn a_plain_addon_runs_unbuilt_from_its_folder() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Plain");
    wowlua_host::create_dir_all(&root).unwrap();
    for (name, content) in FILES {
        wowlua_host::write(root.join(name), content).unwrap();
    }
    let before = listing(&root);

    let mut session = wowlua_driver::Session::new();
    let options = LoadOptions {
        cwd: root.clone(),
        offline: true,
        adopt: true,
        ..LoadOptions::default()
    };
    let projects = load_projects(&mut session, &options).expect("adopted");
    let project = &projects[0];
    assert!(project.adopted);
    let (build, _) = runs::build(
        &mut session,
        project,
        vec!["standard".into()],
        "standard",
        "test",
        wowlua_driver::parallel::Jobs::default(),
        &mut |_| {},
    )
    .expect("an unbuilt build");
    assert_eq!(build.dir, root, "the addon's own folder");
    assert_eq!(build.addon_name, "Plain");
    assert_eq!(build.version, "2.3.4");
    assert_eq!(
        build.files.keys().collect::<Vec<_>>(),
        ["Broken.lua", "Core.lua", "Plain.toc", "Window.xml"]
    );

    let suite = runs::suite(
        project,
        &build,
        "standard",
        None,
        Switches::default(),
        None,
        None,
    );
    let mut s = wowlua_test::AddonSession::open(&suite).expect("a session despite Broken.lua");
    let errors = wowlua_test::unread_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("Broken.lua:2:"), "{errors:?}");

    let vm = &mut s.vm;
    assert!(matches!(vm.get_global("PlainBroken"), Value::Nil));
    assert!(matches!(vm.get_global("PlainLoaded"), Value::Bool(true)));
    let version = vm.get_global("PlainVersion");
    assert_eq!(text(vm, version), "2.3.4");
    // the chunk names the client gives the addon's own files
    let fail = vm.get_global("PlainFail");
    let raised = vm.call(fail, &[]).expect_err("it raises");
    let message = text(vm, raised.value);
    assert!(
        message.starts_with("Interface/AddOns/Plain/Core.lua:4:"),
        "{message}"
    );

    assert_eq!(listing(&root), before, "nothing written in the addon");
}
