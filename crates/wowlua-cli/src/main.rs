//! `wowlua`: compiler, package manager and tooling for World of Warcraft
//! AddOns. See the specification in `spec/` (chapter 12 for the CLI).

mod commands;
mod data;
mod debug;
mod output;
mod prof;
mod profile;
mod screenshot;

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "wowlua",
    version,
    about = "Compiler, package manager and tooling for World of Warcraft AddOns"
)]
struct Cli {
    #[command(flatten)]
    global: GlobalArgs,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args, Debug, Clone)]
pub struct GlobalArgs {
    /// `wowlua mcp`: adopt a plain addon in memory (decision T592).
    #[arg(skip)]
    pub adopt: bool,
    /// Use a specific wowlua.json
    #[arg(long, global = true, value_name = "PATH")]
    pub manifest: Option<PathBuf>,
    /// Select a workspace member
    #[arg(short = 'p', long, global = true, value_name = "NAME")]
    pub package: Option<String>,
    /// Fail if wowlua.lock would change
    #[arg(long, global = true)]
    pub locked: bool,
    /// Never access the network
    #[arg(long, global = true)]
    pub offline: bool,
    /// --locked plus --offline
    #[arg(long, global = true)]
    pub frozen: bool,
    /// Diagnostic output format
    #[arg(long, global = true, value_enum, default_value_t = Format::Human)]
    pub message_format: Format,
    /// Terminal colors
    #[arg(long, global = true, value_enum, default_value_t = Color::Auto)]
    pub color: Color,
    /// Print less output
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// Print more output: the commands the package manager runs and the
    /// requests publishing makes (tokens are never shown)
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,
    /// Treat warnings as errors
    #[arg(long, global = true)]
    pub deny_warnings: bool,
    /// Enable these features (with `add`: the dependency's features)
    #[arg(long, global = true, value_delimiter = ',', value_name = "A,B")]
    pub features: Vec<String>,
    /// Leave the manifest's `default` features off (with `add`: the
    /// dependency's)
    #[arg(long, global = true)]
    pub no_default_features: bool,
    /// Worker threads for per-file work (1: none)
    #[arg(short = 'j', long, global = true, value_name = "N")]
    pub jobs: Option<usize>,
}

impl GlobalArgs {
    /// `--features` and `--no-default-features`.
    pub fn feature_selection(&self) -> wowlua_driver::FeatureSelection {
        wowlua_driver::FeatureSelection {
            features: self.features.clone(),
            no_default: self.no_default_features,
        }
    }

    /// `--jobs`, else `WOWLUA_JOBS`, else the config, else the default.
    pub fn jobs(&self) -> wowlua_driver::parallel::Jobs {
        wowlua_driver::parallel::Jobs::resolve(self.jobs)
    }
}

#[derive(Args, Debug, Clone)]
pub struct TestArgs {
    /// Only test files and tests whose path or name contains one of these
    /// (`path::name`: that test exactly)
    pub filter: Vec<String>,
    /// Restrict to these flavors
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
    /// Rewrite the snapshots that differ (and drop unused ones)
    #[arg(short = 'u', long = "update-snapshots")]
    pub update_snapshots: bool,
    /// Measure coverage of the addon's files
    #[arg(long)]
    pub coverage: bool,
    /// Coverage of each flavor on its own (default: merged)
    #[arg(long)]
    pub coverage_per_flavor: bool,
    /// Reporters: pretty, junit, tap, json, github, lcov, cobertura,
    /// coverage-json, html (default: the manifest's `test.reporters`, else
    /// pretty)
    #[arg(long, value_delimiter = ',')]
    pub reporter: Vec<String>,
    /// Where report files go (default: `<build.out>/test`)
    #[arg(long)]
    pub output: Option<PathBuf>,
    /// Run again whenever a file of the package changes
    #[arg(long)]
    pub watch: bool,
    /// Profile each test file and write its profile here (speedscope JSON)
    /// and its game frames' summary (`.frames.json`)
    #[arg(long, value_name = "DIR")]
    pub profile_out: Option<PathBuf>,
    /// Game frames whose call trees the profile keeps, the newest (default:
    /// 600; the frame summary has every frame)
    #[arg(long, value_name = "N", requires = "profile_out")]
    pub profile_frames: Option<usize>,
    /// Answer from your WoW installation's own data (items, creatures,
    /// appearances, models) where a test defines nothing; off by default,
    /// so a test gives the same result on every machine
    #[arg(long)]
    pub game_data: bool,
    /// Turn on the 3D world from your WoW installation: the character and
    /// units stand on its ground, and screenshots show it behind the UI;
    /// off by default (it reads the installation, as `--game-data` does)
    #[arg(long)]
    pub world: bool,
}

#[derive(Args, Debug, Clone)]
pub struct PerfArgs {
    /// Only scenario files and phases whose path or name contains one of
    /// these (`path::name`: that phase exactly)
    pub filter: Vec<String>,
    /// Restrict to these flavors (default: the first one)
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
    /// The baseline file (default: tests/perf-baseline.json)
    #[arg(long, value_name = "FILE")]
    pub baseline: Option<PathBuf>,
    /// A change past this many percent is better or worse; worse fails
    /// the run (default: 2)
    #[arg(long, value_name = "PCT")]
    pub threshold: Option<f64>,
    /// Print the results as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Subcommand, Debug)]
enum PerfCommand {
    /// Play the perf scenarios (test files with `config({ perf = true })`),
    /// measure each phase and compare with the baseline
    Run(PerfArgs),
    /// Play the perf scenarios and write their measures as the baseline
    Baseline(PerfArgs),
}

#[derive(Args, Debug, Clone)]
pub struct BenchArgs {
    /// Only test files and benchmarks whose path or name contains one of
    /// these (`path::name`: that benchmark exactly)
    pub filter: Vec<String>,
    /// Restrict to these flavors (default: the first one)
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
    /// The profile whose optimizations the optimized build has (default:
    /// release)
    #[arg(long)]
    pub profile: Option<String>,
    /// Batches per build (default: 10)
    #[arg(long, value_name = "N")]
    pub samples: Option<usize>,
    /// How long a batch should take, in milliseconds (default: 20)
    #[arg(long, value_name = "MS")]
    pub batch_ms: Option<u64>,
    /// Print the results as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ScreenshotArgs {
    /// The test file to run; without one, the addon as it is a second
    /// after logging in
    pub file: Option<PathBuf>,
    /// Only the tests whose name contains this
    #[arg(long)]
    pub test: Option<String>,
    /// One frame (by its global name) instead of the screen
    #[arg(long)]
    pub frame: Option<String>,
    #[arg(long)]
    pub flavor: Option<String>,
    /// Times the screen's size
    #[arg(long)]
    pub scale: Option<f64>,
    /// The PNG to write
    #[arg(short = 'o', long = "output")]
    pub output: PathBuf,
    /// Draw the 3D world from your WoW installation behind the UI, the
    /// character and units on its ground; off by default
    #[arg(long)]
    pub world: bool,
}

#[derive(Args, Debug, Clone)]
pub struct PublishArgs {
    /// Only these publish targets
    #[arg(long = "target", value_name = "NAME")]
    pub targets: Vec<String>,
    /// Package and print what each target would receive, without uploading
    #[arg(long)]
    pub dry_run: bool,
    /// Tag HEAD (locally) and publish it as that tag
    #[arg(long, value_name = "TAG")]
    pub tag: Option<String>,
    /// Release type instead of the manifest's
    #[arg(long, value_enum)]
    pub release_type: Option<ReleaseTypeArg>,
    /// Publish with uncommitted changes (an alpha build)
    #[arg(long)]
    pub allow_dirty: bool,
    /// Skip the tests
    #[arg(long)]
    pub no_test: bool,
    /// Restrict to these flavors
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
}

#[derive(Subcommand, Debug)]
pub enum OwnerAction {
    /// The package's owners
    List {
        name: String,
        #[arg(long)]
        registry: Option<String>,
    },
    /// Add GitHub users as owners
    Add {
        name: String,
        #[arg(required = true, value_name = "LOGIN")]
        logins: Vec<String>,
        #[arg(long)]
        registry: Option<String>,
    },
    /// Remove owners
    Remove {
        name: String,
        #[arg(required = true, value_name = "LOGIN")]
        logins: Vec<String>,
        #[arg(long)]
        registry: Option<String>,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Curseforge,
    Wago,
    Wowinterface,
    Github,
    Registry,
}

impl Site {
    pub fn id(self) -> &'static str {
        match self {
            Site::Curseforge => "curseforge",
            Site::Wago => "wago",
            Site::Wowinterface => "wowinterface",
            Site::Github => "github",
            Site::Registry => "registry",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Site::Curseforge => "CurseForge",
            Site::Wago => "Wago",
            Site::Wowinterface => "WoWInterface",
            Site::Github => "GitHub",
            Site::Registry => "wowlua registry",
        }
    }
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseTypeArg {
    Alpha,
    Beta,
    Release,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Human,
    Short,
    Json,
    Github,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Auto,
    Always,
    Never,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Addon,
    Library,
    LuaLibrary,
    Types,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ci {
    Github,
}

/// `wowlua new --check`: the manifest's check modes.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckArg {
    Nocheck,
    Basic,
    Strict,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Create a new package from a template
    New {
        /// Directory to create
        path: PathBuf,
        #[arg(long, value_enum, default_value_t = Kind::Addon)]
        kind: Kind,
        /// AddOn or library name (default: derived from the directory)
        #[arg(long)]
        name: Option<String>,
        /// Flavors to target, comma-separated (default: standard)
        #[arg(long, value_delimiter = ',')]
        flavors: Vec<String>,
        /// Add a CI workflow
        #[arg(long, value_enum)]
        ci: Option<Ci>,
        /// The check mode (default: basic)
        #[arg(long, value_enum, value_name = "MODE")]
        check: Option<CheckArg>,
        /// Don't initialize a Git repository
        #[arg(long)]
        no_git: bool,
        /// Add tests/profiles/default.json, which every test starts in
        #[arg(long)]
        world_profile: bool,
    },
    /// Create wowlua.json for the existing addon in the current directory
    Init {
        /// The TOC file to adopt
        #[arg(long, value_name = "FILE")]
        from_toc: Option<PathBuf>,
        /// Require and convert .pkgmeta (converted whenever it exists), or
        /// the given packager project file
        #[arg(long, value_name = "FILE", num_args = 0..=1, default_missing_value = "")]
        from_pkgmeta: Option<String>,
        /// Adopt from the TOC files only, leaving a .pkgmeta as it is
        #[arg(long, conflicts_with = "from_pkgmeta")]
        no_pkgmeta: bool,
    },
    /// Build the AddOn into dist/<profile>/<Name>/
    Build(BuildArgs),
    /// Build every publish target and package its zip(s) into dist/packages/
    Package {
        /// Only these publish targets
        #[arg(long = "target", value_name = "NAME")]
        targets: Vec<String>,
        /// Restrict to these flavors
        #[arg(long, value_delimiter = ',')]
        flavor: Vec<String>,
        /// Create the wowlua registry's archive of a library package instead
        #[arg(long, conflicts_with_all = ["targets", "flavor"])]
        registry: bool,
    },
    /// Package and upload to the publish targets
    Publish(PublishArgs),
    /// Save an API token for a publish site in the OS credential store
    Login {
        /// The site
        #[arg(value_enum)]
        site: Site,
        /// The token (default: read from stdin, or a hidden prompt)
        #[arg(long)]
        token: Option<String>,
        /// Save without checking the token against the site
        #[arg(long)]
        no_verify: bool,
    },
    /// Remove a saved API token
    Logout {
        /// The site
        #[arg(value_enum)]
        site: Site,
    },
    /// Yank a version of a registry package, or undo the yank
    Yank {
        /// `<name>@<version>`
        #[arg(value_name = "NAME@VERSION")]
        package: String,
        /// Undo the yank
        #[arg(long)]
        undo: bool,
        /// The registry: a URL or a name of config.json's `registries`
        #[arg(long)]
        registry: Option<String>,
    },
    /// List, add or remove the owners of a registry package
    Owner {
        #[command(subcommand)]
        action: OwnerAction,
    },
    /// Search the wowlua registry by name, description and keywords
    Search {
        /// The words; every one must match
        words: Vec<String>,
        /// The page of results
        #[arg(long, default_value_t = 1)]
        page: usize,
        /// Results per page (at most 100)
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// The registry: a URL or a name of config.json's `registries`
        #[arg(long)]
        registry: Option<String>,
    },
    /// Check the sources without writing a build
    Check {
        #[command(flatten)]
        profile: ProfileArgs,
        /// Restrict to these flavors
        #[arg(long, value_delimiter = ',')]
        flavor: Vec<String>,
        /// Check again whenever a file of the package changes
        #[arg(long)]
        watch: bool,
    },
    /// Run the tests in the emulated client
    Test(TestArgs),
    /// Run the `@bench` functions, optimized and unoptimized, and compare
    Bench(BenchArgs),
    /// Perf scenarios: measure what the addon costs while the game is
    /// played, against a baseline
    Perf {
        #[command(subcommand)]
        command: PerfCommand,
    },
    /// Serve the Model Context Protocol for AI agents: drive and debug the addon
    Mcp,
    /// Run a test file and write a screenshot of the UI as it ends
    Screenshot(ScreenshotArgs),
    /// Serve the Language Server Protocol on stdio, for editors
    Lsp {
        /// Check for the server (a request per line on stdin, its answer a
        /// line on stdout): the server checks in a process of its own.
        #[arg(long, hide = true)]
        worker: bool,
    },
    /// Serve the Debug Adapter Protocol: debug a test file or the addon
    Debug {
        /// Listen on this TCP port (default: stdio)
        #[arg(long)]
        port: Option<u16>,
    },
    /// Compile files to Lua without making an AddOn folder
    Compile(CompileArgs),
    /// Format .wowlua files (and .lua files with `fmt.lua`)
    Fmt {
        /// Exit with status 1 if any file would change, without writing
        #[arg(long)]
        check: bool,
        /// Files or directories (default: the whole package)
        paths: Vec<PathBuf>,
    },
    /// Watch, build with the dev profile and sync the AddOn into WoW
    Dev {
        #[command(flatten)]
        target: InstallTarget,
        /// Link the AddOn folder to the build instead of copying
        #[arg(long)]
        link: bool,
        /// Stop after this many builds (for measuring)
        #[arg(long, hide = true, value_name = "N")]
        exit_after: Option<usize>,
    },
    /// Build once and install into WoW
    Install {
        #[command(flatten)]
        profile: ProfileArgs,
        #[command(flatten)]
        target: InstallTarget,
    },
    /// Remove installed builds of this addon from WoW
    Uninstall {
        /// Restrict to these client folders
        #[arg(long, value_delimiter = ',')]
        client: Vec<String>,
        /// The WoW installation directory
        #[arg(long, value_name = "PATH")]
        wow: Option<PathBuf>,
    },
    /// Remove the build output
    Clean,
    /// Print the TOC file(s) that would be generated
    Toc {
        #[command(flatten)]
        profile: ProfileArgs,
        /// Restrict to these flavors
        #[arg(long, value_delimiter = ',')]
        flavor: Vec<String>,
    },
    /// Run the lints only (W1003 unused, W1004 shadowing, W1005 unreachable)
    Lint {
        /// Apply machine-applicable fixes
        #[arg(long)]
        fix: bool,
    },
    /// Apply all machine-applicable fixes from diagnostics
    Fix {
        /// Migrate wowlua.json to the current schema
        #[arg(long)]
        migrate: bool,
    },
    /// Map error messages and stacks from the game back to source locations
    Trace {
        /// A file with the error text (default: standard input)
        file: Option<PathBuf>,
        /// Read the error text from the clipboard
        #[arg(long, conflicts_with = "file")]
        clipboard: bool,
        /// The build id the error came from (`X-Wowlua-Build`)
        #[arg(long)]
        build: Option<String>,
    },
    /// Add a dependency and update the lockfile
    Add(Box<AddArgs>),
    /// Remove a dependency
    Remove {
        name: String,
        /// Remove it from dev-dependencies
        #[arg(long)]
        dev: bool,
    },
    /// Update locked dependency pins within their declarations
    Update {
        /// Only these dependencies (default: all)
        names: Vec<String>,
        /// Pin one dependency to this git commit or SVN revision
        #[arg(long, value_name = "PIN")]
        precise: Option<String>,
    },
    /// Download all dependencies into the cache
    Fetch,
    /// Show the dependency graph
    Tree {
        /// Only dependencies of this flavor
        #[arg(long)]
        flavor: Option<String>,
        /// Show what depends on this package
        #[arg(long, value_name = "NAME")]
        invert: Option<String>,
    },
    /// List dependencies with newer tags, commits or revisions
    Outdated,
    /// Manage the global package cache
    Cache {
        #[command(subcommand)]
        command: CacheCommand,
    },
    /// Profiling: reports of the recordings exported from the dev window
    Prof {
        #[command(subcommand)]
        command: ProfCommand,
    },
    /// World profiles: the worlds tests and runs start in (tests/profiles/)
    Profile {
        #[command(subcommand)]
        command: ProfileCommand,
    },
    /// Game data from your WoW installation, for `wowlua test --game-data`
    Data {
        #[command(subcommand)]
        command: DataCommand,
    },
    /// Type declaration tools
    Types {
        #[command(subcommand)]
        command: TypesCommand,
    },
    /// Explain a diagnostic code
    Explain {
        /// For example E4002
        code: String,
    },
}

#[derive(Subcommand, Debug)]
enum DataCommand {
    /// Read the flavors' game data (tables, hotfixes, the client's caches)
    /// from your WoW installation into wowlua's local cache
    Pull {
        /// The WoW installation directory
        #[arg(long, value_name = "PATH")]
        wow: Option<PathBuf>,
        /// These flavors (default: the package's, outside a package every
        /// flavor the installation has)
        #[arg(long, value_delimiter = ',')]
        flavor: Vec<String>,
    },
}

#[derive(Subcommand, Debug)]
enum ProfCommand {
    /// Write an HTML report of the recordings exported from the dev window
    /// (read from WowluaDevDB_<Addon> in WoW's SavedVariables)
    Report(ProfReportArgs),
}

#[derive(Subcommand, Debug)]
enum ProfileCommand {
    /// Write the newest snapshot taken in the game with /wl snapshot as
    /// tests/profiles/<name>.json (read from WowluaDevDB_<Addon> in WoW's
    /// SavedVariables)
    Snapshot(ProfileSnapshotArgs),
}

#[derive(Args, Debug, Clone)]
pub struct ProfileSnapshotArgs {
    /// The profile's name: tests/profiles/<name>.json
    pub name: String,
    /// The account folder under WTF/Account/ (when several have a snapshot)
    #[arg(long, value_name = "NAME")]
    pub account: Option<String>,
    /// The client folder, e.g. _retail_ (when several have a snapshot)
    #[arg(long, value_name = "FOLDER")]
    pub client: Option<String>,
    /// The WoW installation directory
    #[arg(long, value_name = "PATH")]
    pub wow: Option<PathBuf>,
    /// Replace the profile if it exists
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ProfReportArgs {
    /// The account folder under WTF/Account/ (when several have recordings)
    #[arg(long, value_name = "NAME")]
    pub account: Option<String>,
    /// The client folder, e.g. _retail_ (when several have recordings)
    #[arg(long, value_name = "FOLDER")]
    pub client: Option<String>,
    /// The WoW installation directory
    #[arg(long, value_name = "PATH")]
    pub wow: Option<PathBuf>,
    /// Only the recordings with these names (default: every exported one)
    #[arg(long = "recording", value_name = "NAME")]
    pub recording: Vec<String>,
    /// Where to write the page (default: dist/reports/<Name>-<date>.html)
    #[arg(long, value_name = "FILE")]
    pub out: Option<PathBuf>,
    /// Only write the page, without opening it in the browser
    #[arg(long)]
    pub no_open: bool,
}

#[derive(Subcommand, Debug)]
enum CacheCommand {
    /// Remove cache entries not used for 30 days
    Clean {
        /// Remove everything
        #[arg(long)]
        all: bool,
    },
}

#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    /// The dependency name (`name@<req>` for a registry requirement), or
    /// the AddOn name with --addon
    pub name: String,
    /// Add an addon-dependencies entry instead
    #[arg(long)]
    pub addon: bool,
    #[arg(long, value_name = "URL")]
    pub git: Option<String>,
    #[arg(long, requires = "git", conflicts_with_all = ["branch", "rev"])]
    pub tag: Option<String>,
    #[arg(long, requires = "git", conflicts_with = "rev")]
    pub branch: Option<String>,
    /// A git revision or an SVN revision number
    #[arg(long)]
    pub rev: Option<String>,
    #[arg(long, value_name = "URL", conflicts_with = "git")]
    pub svn: Option<String>,
    #[arg(long, value_name = "PATH", conflicts_with_all = ["git", "svn"])]
    pub path: Option<String>,
    #[arg(long, value_name = "URL", conflicts_with_all = ["git", "svn", "path"], requires = "sha256")]
    pub archive: Option<String>,
    #[arg(long, requires = "archive")]
    pub sha256: Option<String>,
    #[arg(long, requires = "archive")]
    pub strip_prefix: Option<String>,
    #[arg(long, requires = "git")]
    pub subdir: Option<String>,
    /// The package kind (needed for sources without a wowlua.json)
    #[arg(long, value_enum)]
    pub kind: Option<Kind>,
    /// lua-library entry files, in load order
    #[arg(long, value_delimiter = ',')]
    pub files: Vec<String>,
    /// Folder under build.libs-dir
    #[arg(long)]
    pub install_path: Option<String>,
    /// Add to dev-dependencies
    #[arg(long)]
    pub dev: bool,
    /// Only included when a feature enables it (with --addon: OptionalDeps)
    #[arg(long)]
    pub optional: bool,
    /// Only for these flavors
    #[arg(long, value_delimiter = ',')]
    pub flavors: Vec<String>,
}

#[derive(Subcommand, Debug)]
enum TypesCommand {
    /// Pin wowlua.lock to the compiler's flavor table: its interface
    /// numbers and what client aliases name (after a game patch)
    Sync {
        /// Only these flavors' interface numbers
        #[arg(long, value_delimiter = ',')]
        flavor: Vec<String>,
    },
    /// Convert LuaLS `---@` annotations into a .d.wowlua declaration file
    Convert {
        /// An annotated .lua file, or a directory of them
        path: PathBuf,
        /// Directory to write <name>.d.wowlua into (default: current directory)
        #[arg(long, value_name = "DIR")]
        out: Option<PathBuf>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct ProfileArgs {
    /// Build profile
    #[arg(long, conflicts_with = "release")]
    pub profile: Option<String>,
    /// Use the release profile
    #[arg(long)]
    pub release: bool,
}

impl ProfileArgs {
    pub fn name(&self, default: &str) -> String {
        match (&self.profile, self.release) {
            (Some(p), _) => p.clone(),
            (None, true) => "release".into(),
            (None, false) => default.into(),
        }
    }
}

#[derive(Args, Debug, Clone)]
pub struct CompileArgs {
    /// `.wowlua` and `.lua` files, and `.d.wowlua` declaration files
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
    #[command(flatten)]
    pub profile: ProfileArgs,
    /// Restrict to these flavors
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
    /// Bundle into one file (the default of release profiles)
    #[arg(long, conflicts_with = "no_bundle")]
    pub bundle: bool,
    /// Keep one output file per source
    #[arg(long)]
    pub no_bundle: bool,
    /// Minification level (default: the profile's)
    #[arg(long, value_name = "LEVEL")]
    pub minify: Option<String>,
    /// Output file, or directory for several files (default: stdout when
    /// there is one output file)
    #[arg(short, long, value_name = "PATH")]
    pub out: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
pub struct BuildArgs {
    #[command(flatten)]
    pub profile: ProfileArgs,
    /// Restrict to these flavors
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
    /// Write the AddOn folder here
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
    /// Report the output's files, sizes and Lua compile time
    #[arg(long)]
    pub stats: bool,
    /// Build again whenever a file of the package changes
    #[arg(long)]
    pub watch: bool,
    /// Take `build.time` and `build.timestamp` from SOURCE_DATE_EPOCH, else
    /// the commit time, never the clock
    #[arg(long)]
    pub reproducible: bool,
}

#[derive(Args, Debug, Clone)]
pub struct InstallTarget {
    /// Restrict to these flavors
    #[arg(long, value_delimiter = ',')]
    pub flavor: Vec<String>,
    /// Restrict to these client folders (e.g. _retail_)
    #[arg(long, value_delimiter = ',')]
    pub client: Vec<String>,
    /// The WoW installation directory
    #[arg(long, value_name = "PATH")]
    pub wow: Option<PathBuf>,
    /// Replace AddOn folders that were not installed by wowlua
    #[arg(long)]
    pub force: bool,
}

fn main() -> ExitCode {
    // The platform's main thread may have too little stack for chains just
    // below `deep::DEEP` (1 MiB on Windows): run on one of the workers' size.
    match std::thread::Builder::new()
        .name("main".into())
        .stack_size(wowlua_driver::parallel::STACK)
        .spawn(run)
    {
        Ok(work) => work.join().unwrap_or(ExitCode::from(101)),
        Err(_) => run(),
    }
}

fn run() -> ExitCode {
    std::panic::set_hook(Box::new(|info| {
        // A job's panic is caught: its region runs again in order, which
        // reports it here as a sequential build would.
        if wowlua_driver::parallel::in_job() {
            wowlua_driver::parallel::record_panic(info.to_string());
            return;
        }
        match info
            .payload()
            .downcast_ref::<wowlua_driver::LuaOutOfMemory>()
        {
            Some(oom) => eprintln!("error: internal compiler error: {oom}"),
            None => eprintln!("error: internal compiler error: {info}"),
        }
        // Where it happened, when asked for (`RUST_BACKTRACE=1`), for the report.
        let trace = std::backtrace::Backtrace::capture();
        if trace.status() == std::backtrace::BacktraceStatus::Captured {
            eprintln!("{trace}");
        }
        eprintln!("note: please report this at https://github.com/DomenikIrrgang/wowlua/issues");
        std::process::exit(101);
    }));
    let mut cli = Cli::parse();
    // The commands that only look at an addon take a plain one (a TOC, no
    // `wowlua.json`) as `wowlua mcp` does: in memory, nothing written in it.
    cli.global.adopt = matches!(
        cli.command,
        Command::Screenshot(_) | Command::Check { .. } | Command::Test(_) | Command::Debug { .. }
    );
    if cli.global.verbose {
        wowlua_pkg::verbose::enable();
    }
    // Lua compile results are kept between runs (#50, spec §10.7).
    if let Some(cache) = wowlua_driver::compile_cache::CompileCache::from_env() {
        wowlua_driver::compile_cache::enable(cache);
    }
    let out = output::Output::new(&cli.global);
    let ok = match cli.command {
        Command::New {
            path,
            kind,
            name,
            flavors,
            ci,
            check,
            no_git,
            world_profile,
        } => commands::new(
            &out,
            commands::NewArgs {
                path,
                kind,
                name,
                flavors,
                ci_github: ci.is_some(),
                check,
                git: !no_git,
                world_profile,
            },
        ),
        Command::Init {
            from_toc,
            from_pkgmeta,
            no_pkgmeta,
        } => commands::init(&out, from_toc, from_pkgmeta, no_pkgmeta),
        Command::Build(args) => commands::build(&out, &cli.global, &args),
        Command::Package {
            targets,
            flavor,
            registry: true,
        } => {
            let _ = (targets, flavor);
            commands::package_registry(&out, &cli.global)
        }
        Command::Package {
            targets, flavor, ..
        } => commands::package(&out, &cli.global, targets, flavor),
        Command::Publish(args) => commands::publish(&out, &cli.global, args),
        Command::Login {
            site,
            token,
            no_verify,
        } => commands::login(&out, site, token, no_verify),
        Command::Logout { site } => commands::logout(&out, site),
        Command::Yank {
            package,
            undo,
            registry,
        } => commands::yank(&out, &package, undo, registry.as_deref()),
        Command::Owner { action } => commands::owner(&out, action),
        Command::Search {
            words,
            page,
            limit,
            registry,
        } => commands::search(&out, &words.join(" "), page, limit, registry.as_deref()),
        Command::Check {
            profile,
            flavor,
            watch,
        } => commands::check(&out, &cli.global, &profile.name("dev"), flavor, watch),
        Command::Test(args) => commands::test(&out, &cli.global, &args),
        Command::Bench(args) => commands::bench(&out, &cli.global, &args),
        Command::Perf {
            command: PerfCommand::Run(args),
        } => commands::perf(&out, &cli.global, &args, false),
        Command::Perf {
            command: PerfCommand::Baseline(args),
        } => commands::perf(&out, &cli.global, &args, true),
        Command::Debug { port } => debug::debug(&out, &cli.global, port),
        // exit code 1 when the client exits without `shutdown`
        Command::Lsp { worker: true } => match wowlua_lsp::run_worker() {
            Ok(()) => true,
            Err(e) => {
                eprintln!("error: the checker stopped: {e}");
                false
            }
        },
        Command::Lsp { worker: false } => match wowlua_lsp::run() {
            Ok(clean) => clean,
            Err(e) => {
                eprintln!("error: the language server stopped: {e}");
                false
            }
        },
        Command::Screenshot(args) => screenshot::command(&out, &cli.global, &args),
        Command::Mcp => debug::mcp(&out, &cli.global),
        Command::Compile(args) => commands::compile(&out, &cli.global, &args),
        Command::Fmt { check, paths } => commands::fmt(&out, &cli.global, check, paths),
        Command::Dev {
            target,
            link,
            exit_after,
        } => commands::dev(&out, &cli.global, &target, link, exit_after),
        Command::Install { profile, target } => {
            commands::install(&out, &cli.global, &profile.name("dev"), &target)
        }
        Command::Uninstall { client, wow } => commands::uninstall(&out, &cli.global, client, wow),
        Command::Clean => commands::clean(&out, &cli.global),
        Command::Toc { profile, flavor } => {
            commands::toc(&out, &cli.global, &profile.name("dev"), flavor)
        }
        Command::Lint { fix } => commands::lint(&out, &cli.global, fix),
        Command::Trace {
            file,
            clipboard,
            build,
        } => commands::trace(
            &out,
            &cli.global,
            file.as_deref(),
            clipboard,
            build.as_deref(),
        ),
        Command::Fix { migrate } => commands::fix(&out, &cli.global, migrate),
        Command::Add(args) => commands::add(&out, &cli.global, &args),
        Command::Remove { name, dev } => commands::remove(&out, &cli.global, &name, dev),
        Command::Update { names, precise } => commands::update(&out, &cli.global, names, precise),
        Command::Fetch => commands::fetch(&out, &cli.global),
        Command::Tree { flavor, invert } => {
            commands::tree(&out, &cli.global, flavor.as_deref(), invert.as_deref())
        }
        Command::Outdated => commands::outdated(&out, &cli.global),
        Command::Cache {
            command: CacheCommand::Clean { all },
        } => commands::cache_clean(&out, all),
        Command::Types {
            command: TypesCommand::Convert { path, out: dir },
        } => commands::types_convert(&out, &path, dir.as_deref()),
        Command::Types {
            command: TypesCommand::Sync { flavor },
        } => commands::types_sync(&out, &cli.global, &flavor),
        Command::Explain { code } => commands::explain(&out, &code),
        Command::Prof {
            command: ProfCommand::Report(args),
        } => prof::report(&out, &cli.global, &args),
        Command::Profile {
            command: ProfileCommand::Snapshot(args),
        } => profile::snapshot(&out, &cli.global, &args),
        Command::Data {
            command: DataCommand::Pull { wow, flavor },
        } => data::pull(&out, wow.as_deref(), &flavor),
    };
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
