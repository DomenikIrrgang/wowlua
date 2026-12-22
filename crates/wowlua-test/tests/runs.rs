//! A test run as a library takes it (`runs`, `run_with`): wowlua studio's
//! progress, its stop button, and the functions each test called.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use wowlua_driver::project::{LoadOptions, load_projects};
use wowlua_test::Outcome;
use wowlua_test::runs::{self, Switches};

const TRACKER: &str = r#"
export function double(x: number): number
    return x * 2
end
export function half(x: number): number
    return x / 2
end
export function unused(): number
    return 0
end
"#;

fn test_file(name: &str) -> String {
    format!(
        r#"
import test, expect from "wowlua:test"
import double, half from "/tracker"

@test("{name} doubles")
local function doubles()
    expect(double(2)).toBe(4)
end

@test("{name} halves")
local function halves()
    expect(half(4)).toBe(2)
end
"#
    )
}

/// A package `demo` for `standard`, with the tracker and three test files.
fn package() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let files = [
        (
            "wowlua.json".to_string(),
            r#"{ "package": { "name": "demo", "version": "1.0.0" }, "flavors": { "standard": {} }, "addon": { "title": "Demo" } }"#.to_string(),
        ),
        ("src/tracker.wowlua".to_string(), TRACKER.to_string()),
        ("tests/a.test.wowlua".to_string(), test_file("a")),
        ("tests/b.test.wowlua".to_string(), test_file("b")),
        ("tests/c.test.wowlua".to_string(), test_file("c")),
    ];
    for (path, text) in files {
        let path = dir.path().join(path);
        wowlua_host::create_dir_all(path.parent().unwrap()).unwrap();
        wowlua_host::write(path, text).unwrap();
    }
    dir
}

/// Runs `f` with the package's test build and its suite, coverage on.
fn with_suite(root: &Path, f: impl FnOnce(&wowlua_test::Suite)) {
    let mut session = wowlua_driver::Session::new();
    let options = LoadOptions {
        cwd: root.to_path_buf(),
        lock_in_memory: true,
        offline: true,
        ..LoadOptions::default()
    };
    let projects = load_projects(&mut session, &options).expect("the package loads");
    let project = &projects[0];
    let (build, left_out) = runs::build(
        &mut session,
        project,
        vec!["standard".into()],
        "standard",
        "test",
        wowlua_driver::parallel::Jobs::default(),
        &mut |session| {
            let told = session.diagnostics.iter().filter(|d| d.is_error());
            panic!("{:#?}", told.map(|d| &d.message).collect::<Vec<_>>())
        },
    )
    .unwrap_or_else(|| panic!("{:#?}", session.diagnostics));
    assert!(left_out.is_empty());
    let switches = Switches {
        coverage: true,
        ..Switches::default()
    };
    let suite = runs::suite(project, &build, "standard", None, switches, None, None);
    f(&suite);
}

#[test]
fn a_run_tells_each_file_as_it_finishes_and_stops_when_asked() {
    let dir = package();
    with_suite(dir.path(), |suite| {
        let told = Mutex::new(Vec::new());
        let never = AtomicBool::new(false);
        let results = wowlua_test::run_with(suite, &[], 1, &never, &|r| {
            told.lock().unwrap().push(r.file.clone())
        });
        assert_eq!(results.len(), 3);
        assert_eq!(
            *told.lock().unwrap(),
            [
                "tests/a.test.wowlua",
                "tests/b.test.wowlua",
                "tests/c.test.wowlua"
            ]
        );

        // Stopped after the first file: no more run.
        let stop = AtomicBool::new(false);
        let results = wowlua_test::run_with(suite, &[], 1, &stop, &|_| {
            stop.store(true, Ordering::Relaxed)
        });
        assert_eq!(results.len(), 1);
    });
}

#[test]
fn with_coverage_each_test_names_the_functions_it_called() {
    let dir = package();
    with_suite(dir.path(), |suite| {
        let results = wowlua_test::run(suite, &["tests/a.test.wowlua".into()], 1);
        let tests = &results[0].tests;
        assert!(
            tests.iter().all(|t| t.outcome == Outcome::Pass),
            "{tests:?}"
        );
        let called = |name: &str| {
            tests
                .iter()
                .find(|t| t.name == name)
                .map(|t| t.functions.clone())
                .unwrap()
        };
        assert_eq!(called("a doubles"), [("src/tracker.wowlua".to_string(), 2)]);
        assert_eq!(called("a halves"), [("src/tracker.wowlua".to_string(), 5)]);
    });
}

/// Files that leave as much behind as they can: globals, the addon's own
/// state, a Blizzard-side table, a frame with an event, the clock, random
/// numbers, taken errors. Each asserts it found none of it.
const MESSY: &str = r#"
import test, expect from "wowlua:test"
import * as mock from "wowlua:mock"
import state, seen from "/state"

@test("NAME starts fresh")
local function startsFresh()
    expect(state.count).toBe(0)
    expect(rawget(_G, "Leftover")).toBe(nil)
    expect(rawget((string :: any), "leftover")).toBe(nil)
    expect(#seen).toBe(1)
    expect(GetTime()).toBe(START)
    expect(math.random(1, 1000000)).toBe(RANDOM)
end

@test("NAME leaves a mess")
local function leavesAMess()
    state.count = state.count + 1
    rawset(_G, "Leftover", "NAME")
    rawset((string :: any), "leftover", "NAME")
    local frame = CreateFrame("Frame", "LeftoverFrame", UIParent)
    frame:RegisterEvent("PLAYER_ENTERING_WORLD")
    frame:SetScript("OnEvent", function()
        print("NAME heard it")
    end)
    mock.advanceTime(5)
    print("NAME was here")
    expect(state.count).toBe(1)
end
"#;

#[test]
fn a_file_loads_in_the_world_unless_it_logs_in_itself() {
    let dir = package();
    let write = |path: &str, text: &str| {
        wowlua_host::write(dir.path().join(path), text).unwrap();
    };
    write(
        "src/state.wowlua",
        r#"
export const seen: string[] = {}
const frame = CreateFrame("Frame")
frame:RegisterEvent("PLAYER_LOGIN")
frame:SetScript("OnEvent", function()
    table.insert(seen, tostring(rawget(_G, "Prepared")))
end)
"#,
    );
    write(
        "tests/a.test.wowlua",
        r#"
import test, expect from "wowlua:test"
import seen from "/state"
local atTop = { IsLoggedIn(), #seen }
rawset(_G, "Prepared", "too late")
@test("in the world")
local function inTheWorld()
    expect(atTop).toEqual({ true, 1 })
    expect(seen).toEqual({ "nil" })
end
"#,
    );
    write(
        "tests/b.test.wowlua",
        r#"
import test, expect, config from "wowlua:test"
import * as mock from "wowlua:mock"
import seen from "/state"
config({ lifecycle = "manual" })
local atTop = #seen
rawset(_G, "Prepared", "in time")
@test("logs in itself")
local function logsIn()
    expect(atTop).toBe(0)
    expect(#seen).toBe(0)
    mock.login()
    expect(seen).toEqual({ "in time" })
end
"#,
    );
    // Not told by the source: the login has happened already.
    write(
        "tests/c.test.wowlua",
        r#"
import test, config from "wowlua:test"
local opts: { lifecycle: "auto" | "manual" } = { lifecycle = "manual" }
config(opts)
@test("never runs")
local function never() end
"#,
    );
    with_suite(dir.path(), |suite| {
        let results = wowlua_test::run(suite, &[], 1);
        assert_eq!(results.len(), 3);
        for r in &results[..2] {
            assert!(!r.failed(), "{r:#?}");
            assert_eq!(r.tests.len(), 1);
        }
        let error = results[2].error.as_deref().unwrap_or_default();
        assert!(error.contains("read before anything loads"), "{error}");
    });
}

#[test]
fn a_file_sees_nothing_of_the_files_before_it() {
    let dir = package();
    let write = |path: &str, text: String| {
        wowlua_host::write(dir.path().join(path), text).unwrap();
    };
    write(
        "src/state.wowlua",
        r#"
export const state = { count = 0 }
export const seen: string[] = {}
const frame = CreateFrame("Frame")
frame:RegisterEvent("PLAYER_LOGIN")
frame:SetScript("OnEvent", function(_, event)
    table.insert(seen, event)
end)
print("the addon loads")
"#
        .to_string(),
    );
    // The clock and random numbers a file finds, told by a first run.
    let probe = r#"
import test from "wowlua:test"
@test("probe")
local function probe()
    print(`probe {GetTime()} {math.random(1, 1000000)}`)
end
"#;
    for name in ["a", "b", "c"] {
        write(&format!("tests/{name}.test.wowlua"), probe.to_string());
    }
    let mut found = String::new();
    with_suite(dir.path(), |suite| {
        // (a file run by itself loads its own client)
        let file = suite.build.tests.iter().find(|t| t.rel.contains("a.test"));
        found = wowlua_test::run_file(suite, file.unwrap(), &[]).printed;
    });
    let line = found.lines().find(|l| l.starts_with("probe")).unwrap();
    let mut words = line.split(' ').skip(1);
    let (start, random) = (words.next().unwrap(), words.next().unwrap());
    for name in ["a", "b", "c"] {
        write(
            &format!("tests/{name}.test.wowlua"),
            MESSY
                .replace("NAME", name)
                .replace("START", start)
                .replace("RANDOM", random),
        );
    }
    // One of them on the other machine: not the client the others share.
    write(
        "tests/d.test.wowlua",
        r#"
import test, expect, config from "wowlua:test"
import state from "/state"
config({ platform = "windows" })
@test("on Windows")
local function onWindows()
    expect(IsWindowsClient()).toBe(true)
    expect(state.count).toBe(0)
end
"#
        .to_string(),
    );
    with_suite(dir.path(), |suite| {
        let together = wowlua_test::run(suite, &[], 1);
        assert_eq!(together.len(), 4);
        for r in &together {
            assert!(!r.failed(), "{r:#?}");
        }
        // Each file as it is when run by itself, in a client of its own.
        let files = suite.build.tests.iter();
        for (r, file) in together
            .iter()
            .zip(files.filter(|t| t.rel.contains(".test.")))
        {
            let alone = wowlua_test::run_file(suite, file, &[]);
            assert_eq!(r.file, alone.file);
            assert_eq!(r.printed, alone.printed, "{}", r.file);
            assert!(r.printed.contains("the addon loads"));
            let tests = |r: &wowlua_test::FileResult| -> Vec<_> {
                r.tests
                    .iter()
                    .map(|t| (t.name.clone(), t.outcome.clone(), t.functions.clone()))
                    .collect()
            };
            assert_eq!(tests(r), tests(&alone));
            assert_eq!(
                format!("{:?}", r.coverage),
                format!("{:?}", alone.coverage),
                "{}",
                r.file
            );
        }
    });
}
