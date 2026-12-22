//! The loaded client a test run's thread keeps (decision T672): most of a
//! test file's time was loading what every other file loads too, Blizzard's
//! UI code and the addon, and logging in. Each thread loads that once and gives each file a
//! copy ([`Vm::copy`]), taken before anything of a test file ran: the same
//! client a file's own load ends in, since loading is deterministic (the
//! VM's clock and random numbers are its own) and asks nothing of the file
//! but its [`Setting`].

use wowlua_driver::TestFile;
use wowlua_vm::Vm;

use crate::{AddonLoaded, Setting, Suite, load_addon, natives};

/// The [`Setting`] a run's threads keep a client for.
pub(crate) struct Shared(Option<Setting>);

impl Shared {
    /// The setting most of `files` have, when at least two do; none when
    /// the host has a part in each client (a debugger or profiler attached
    /// as it is made, the installation's data, the 3D world).
    pub(crate) fn of(suite: &Suite, files: &[&TestFile]) -> Shared {
        if suite.instrument.is_some() || suite.game_data || suite.world {
            return Shared(None);
        }
        let mut counts: Vec<(Setting, usize)> = Vec::new();
        for file in files {
            let source = wowlua_host::read(suite.root.join(&file.rel)).unwrap_or_default();
            // (a wrong `config` is told when the file runs)
            let Ok(setting) = Setting::of(suite, &source) else {
                continue;
            };
            match counts.iter_mut().find(|(s, _)| *s == setting) {
                Some((_, n)) => *n += 1,
                None => counts.push((setting, 1)),
            }
        }
        Shared(
            counts
                .into_iter()
                .filter(|(_, n)| *n > 1)
                .max_by_key(|(_, n)| *n)
                .map(|(s, _)| s),
        )
    }
}

/// One thread's client for the run's shared setting, once a file needed it.
pub(crate) struct Kept<'a> {
    shared: &'a Shared,
    client: Option<(AddonLoaded, natives::State)>,
}

impl<'a> Kept<'a> {
    pub(crate) fn new(shared: &'a Shared) -> Kept<'a> {
        Kept {
            shared,
            client: None,
        }
    }

    /// The client with the addon loaded for a file of `setting`: a copy of
    /// the kept one, or loaded now.
    pub(crate) fn addon(
        &mut self,
        suite: &Suite,
        setting: &Setting,
    ) -> Result<AddonLoaded, String> {
        if self.shared.0.as_ref() != Some(setting) {
            return load_addon(suite, setting, None, false);
        }
        if let Some((client, state)) = &self.client
            && let Some(copy) = copy(client)
        {
            natives::set_state(state.clone());
            return Ok(copy);
        }
        let client = load_addon(suite, setting, None, false)?;
        let state = natives::state();
        // (what the load took from the test file's snapshots or
        // screenshots is that file's alone)
        if !state.used_file
            && let Some(copy) = copy(&client)
        {
            self.client = Some((copy, state));
        }
        Ok(client)
    }
}

fn copy(client: &AddonLoaded) -> Option<AddonLoaded> {
    let AddonLoaded {
        vm,
        table,
        wl,
        saved,
        loaded,
    } = client;
    let vm: Vm = vm.copy(natives::print_sink)?;
    Some(AddonLoaded {
        vm,
        table: *table,
        wl: *wl,
        saved: saved.clone(),
        loaded: loaded.clone(),
    })
}
