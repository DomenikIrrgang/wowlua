//! The heap: one arena per kind of collectable object, addressed by handles
//! (decision T191). A handle is an index plus the slot's generation, so a
//! handle to a freed slot is detected instead of reaching a new object.
//! Strings are interned: equal byte strings share one handle.

use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::function::{Function, Upval};
use crate::table::Table;
use crate::thread::Thread;
use crate::value::Value;

macro_rules! handle {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name {
            pub(crate) idx: u32,
            pub(crate) generation: u32,
        }
    };
}

/// An interned string, with its Lua 5.1 hash (`luaS_hash`), which table
/// lookups use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrRef {
    pub(crate) idx: u32,
    pub(crate) generation: u32,
    pub(crate) hash: u32,
}

/// Lua 5.1's string hash.
pub fn lua_hash(bytes: &[u8]) -> u32 {
    let l = bytes.len();
    let mut h = l as u32;
    let step = (l >> 5) + 1;
    let mut l1 = l;
    while l1 >= step {
        h ^= (h << 5)
            .wrapping_add(h >> 2)
            .wrapping_add(u32::from(bytes[l1 - 1]));
        l1 -= step;
    }
    h
}
handle!(
    /// A table.
    TableRef
);
handle!(
    /// A Lua or native function.
    FuncRef
);
handle!(
    /// An upvalue cell.
    UpvalRef
);
handle!(
    /// A coroutine.
    ThreadRef
);
handle!(
    /// A full userdata.
    UdRef
);
handle!(
    /// A secret value (`secretwrap`): it holds the value it hides.
    SecretRef
);

impl SecretRef {
    /// A secret `nil`: falsy like `nil`, so it needs no slot.
    pub const NIL: SecretRef = SecretRef {
        idx: u32::MAX,
        generation: 0,
    };
}

#[derive(Clone)]
struct Entry<T> {
    value: T,
    marked: bool,
    /// Whose it is: the taint of the code that made it (an addon's, 0
    /// for secure code), for each addon's memory (decision T610).
    owner: u32,
}

/// Slots of one object kind.
#[derive(Clone)]
pub(crate) struct Arena<T> {
    slots: Vec<Option<Entry<T>>>,
    generations: Vec<u32>,
    free: Vec<u32>,
    live: usize,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena {
            slots: Vec::new(),
            generations: Vec::new(),
            free: Vec::new(),
            live: 0,
        }
    }
}

impl<T> Arena<T> {
    fn alloc(&mut self, value: T, owner: u32) -> (u32, u32) {
        self.live += 1;
        let entry = Some(Entry {
            value,
            marked: false,
            owner,
        });
        if let Some(idx) = self.free.pop() {
            self.slots[idx as usize] = entry;
            (idx, self.generations[idx as usize])
        } else {
            let idx = u32::try_from(self.slots.len()).expect("heap exhausted");
            self.slots.push(entry);
            self.generations.push(0);
            (idx, 0)
        }
    }

    fn entry(&self, idx: u32, generation: u32) -> &Entry<T> {
        match self.slots.get(idx as usize) {
            Some(Some(e)) if self.generations[idx as usize] == generation => e,
            _ => panic!("stale handle {idx}/{generation}"),
        }
    }

    fn entry_mut(&mut self, idx: u32, generation: u32) -> &mut Entry<T> {
        match self.slots.get_mut(idx as usize) {
            Some(Some(e)) if self.generations[idx as usize] == generation => e,
            _ => panic!("stale handle {idx}/{generation}"),
        }
    }

    pub(crate) fn get(&self, idx: u32, generation: u32) -> &T {
        &self.entry(idx, generation).value
    }

    pub(crate) fn get_mut(&mut self, idx: u32, generation: u32) -> &mut T {
        &mut self.entry_mut(idx, generation).value
    }

    /// Marks the object; returns whether it was unmarked before.
    pub(crate) fn mark(&mut self, idx: u32, generation: u32) -> bool {
        let e = self.entry_mut(idx, generation);
        let first = !e.marked;
        e.marked = true;
        first
    }

    pub(crate) fn is_marked(&self, idx: u32, generation: u32) -> bool {
        self.entry(idx, generation).marked
    }

    /// Frees every unmarked object (calling `freed` with it first) and
    /// clears the marks of the rest.
    pub(crate) fn sweep(&mut self, mut freed: impl FnMut(&T)) {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            match slot {
                Some(e) if e.marked => e.marked = false,
                Some(e) => {
                    freed(&e.value);
                    *slot = None;
                    self.generations[i] = self.generations[i].wrapping_add(1);
                    self.free.push(i as u32);
                    self.live -= 1;
                }
                None => {}
            }
        }
    }

    /// Like [`sweep`](Self::sweep), reporting each freed slot.
    pub(crate) fn sweep_with(&mut self, mut freed: impl FnMut(u32, u32)) {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            match slot {
                Some(e) if e.marked => e.marked = false,
                Some(_) => {
                    freed(i as u32, self.generations[i]);
                    *slot = None;
                    self.generations[i] = self.generations[i].wrapping_add(1);
                    self.free.push(i as u32);
                    self.live -= 1;
                }
                None => {}
            }
        }
    }

    pub(crate) fn live(&self) -> usize {
        self.live
    }

    /// Every live object, mutably.
    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots
            .iter_mut()
            .filter_map(|s| s.as_mut().map(|e| &mut e.value))
    }

    /// Adds each live object's `size` to its owner's sum.
    fn sum_by_owner(&self, sums: &mut FxHashMap<u32, u64>, size: impl Fn(&T) -> u64) {
        for e in self.slots.iter().flatten() {
            *sums.entry(e.owner).or_default() += size(&e.value);
        }
    }

    /// Every live object, with its index and generation.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u32, u32, &T)> {
        self.slots.iter().enumerate().filter_map(|(i, s)| {
            s.as_ref()
                .map(|e| (i as u32, self.generations[i], &e.value))
        })
    }
}

/// A Lua string: immutable bytes.
#[derive(Clone)]
pub struct LuaStr {
    pub bytes: Rc<[u8]>,
}

/// A value of the host's in the VM (its engine, a userdata's payload): any
/// type that can be copied, so a whole VM can be ([`crate::Vm::copy`]).
pub struct HostData(Box<dyn CopyAny>);

trait CopyAny: std::any::Any {
    fn copy(&self) -> Box<dyn CopyAny>;
    fn as_any(&self) -> &dyn std::any::Any;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

impl<T: std::any::Any + Clone> CopyAny for T {
    fn copy(&self) -> Box<dyn CopyAny> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl HostData {
    pub fn new<T: std::any::Any + Clone>(value: T) -> HostData {
        HostData(Box::new(value))
    }

    pub fn downcast_ref<T: std::any::Any>(&self) -> Option<&T> {
        (*self.0).as_any().downcast_ref()
    }

    pub fn downcast_mut<T: std::any::Any>(&mut self) -> Option<&mut T> {
        (*self.0).as_any_mut().downcast_mut()
    }
}

impl Clone for HostData {
    fn clone(&self) -> HostData {
        HostData((*self.0).copy())
    }
}

/// A full userdata: an optional metatable and environment, and a payload the
/// host defines.
#[derive(Clone)]
pub struct Userdata {
    /// Creation order (set by the heap): finalizers run newest first.
    pub serial: u64,
    pub meta: Option<TableRef>,
    pub env: Option<TableRef>,
    pub data: HostData,
}

/// Every collectable object.
#[derive(Clone, Default)]
pub struct Heap {
    pub(crate) strings: Arena<LuaStr>,
    /// Looked up, never iterated: its hasher is not observable.
    intern: FxHashMap<Rc<[u8]>, StrRef>,
    pub(crate) tables: Arena<Table>,
    pub(crate) funcs: Arena<Function>,
    pub(crate) upvals: Arena<Upval>,
    pub(crate) threads: Arena<Thread>,
    pub(crate) userdata: Arena<Userdata>,
    pub(crate) secrets: Arena<Value>,
    /// Approximate bytes allocated since the last collection.
    pub(crate) debt: usize,
    /// Bytes allocated before the last collection, ever.
    allocated_before: u64,
    /// The last userdata's creation serial.
    ud_serial: u64,
    /// Who new objects belong to: the taint new objects take where they
    /// are made (the VM keeps it current; decision T610).
    pub(crate) owner: u32,
}

impl Heap {
    /// Approximate bytes allocated, ever (the profiler's garbage).
    pub fn allocated(&self) -> u64 {
        self.allocated_before + self.debt as u64
    }

    /// A collection ran: the debt starts again.
    pub(crate) fn clear_debt(&mut self) {
        self.allocated_before += self.debt as u64;
        self.debt = 0;
    }

    /// The interned string for `bytes`.
    pub fn intern(&mut self, bytes: &[u8]) -> StrRef {
        if let Some(&s) = self.intern.get(bytes) {
            return s;
        }
        self.debt += bytes.len() + 32;
        let rc: Rc<[u8]> = Rc::from(bytes);
        let (idx, generation) = self.strings.alloc(LuaStr { bytes: rc.clone() }, self.owner);
        let s = StrRef {
            idx,
            generation,
            hash: lua_hash(bytes),
        };
        self.intern.insert(rc, s);
        s
    }

    /// The interned string for `bytes`, if there is one (without making
    /// it).
    pub fn interned(&self, bytes: &[u8]) -> Option<StrRef> {
        self.intern.get(bytes).copied()
    }

    pub fn str_bytes(&self, s: StrRef) -> &[u8] {
        &self.strings.get(s.idx, s.generation).bytes
    }

    /// The bytes, shared (for holding across heap mutation).
    pub fn str_rc(&self, s: StrRef) -> Rc<[u8]> {
        self.strings.get(s.idx, s.generation).bytes.clone()
    }

    pub fn alloc_table(&mut self, t: Table) -> TableRef {
        self.debt += 64 + t.capacity_bytes();
        let (idx, generation) = self.tables.alloc(t, self.owner);
        TableRef { idx, generation }
    }

    pub fn table(&self, t: TableRef) -> &Table {
        self.tables.get(t.idx, t.generation)
    }

    pub fn table_mut(&mut self, t: TableRef) -> &mut Table {
        self.tables.get_mut(t.idx, t.generation)
    }

    pub fn alloc_func(&mut self, f: Function) -> FuncRef {
        self.debt += 64;
        let (idx, generation) = self.funcs.alloc(f, self.owner);
        FuncRef { idx, generation }
    }

    pub fn func(&self, f: FuncRef) -> &Function {
        self.funcs.get(f.idx, f.generation)
    }

    pub fn func_mut(&mut self, f: FuncRef) -> &mut Function {
        self.funcs.get_mut(f.idx, f.generation)
    }

    pub fn alloc_upval(&mut self, u: Upval) -> UpvalRef {
        self.debt += 32;
        let (idx, generation) = self.upvals.alloc(u, self.owner);
        UpvalRef { idx, generation }
    }

    pub fn upval(&self, u: UpvalRef) -> &Upval {
        self.upvals.get(u.idx, u.generation)
    }

    pub fn upval_mut(&mut self, u: UpvalRef) -> &mut Upval {
        self.upvals.get_mut(u.idx, u.generation)
    }

    pub fn alloc_thread(&mut self, t: Thread) -> ThreadRef {
        self.debt += 256;
        let (idx, generation) = self.threads.alloc(t, self.owner);
        ThreadRef { idx, generation }
    }

    pub fn thread(&self, t: ThreadRef) -> &Thread {
        self.threads.get(t.idx, t.generation)
    }

    pub fn thread_mut(&mut self, t: ThreadRef) -> &mut Thread {
        self.threads.get_mut(t.idx, t.generation)
    }

    pub fn alloc_userdata(&mut self, mut u: Userdata) -> UdRef {
        self.debt += 64;
        self.ud_serial += 1;
        u.serial = self.ud_serial;
        let (idx, generation) = self.userdata.alloc(u, self.owner);
        UdRef { idx, generation }
    }

    pub fn alloc_secret(&mut self, v: Value) -> SecretRef {
        if v.is_nil() {
            return SecretRef::NIL;
        }
        self.debt += 32;
        let (idx, generation) = self.secrets.alloc(v, self.owner);
        SecretRef { idx, generation }
    }

    /// The value a secret hides.
    pub fn secret(&self, s: SecretRef) -> Value {
        if s == SecretRef::NIL {
            return Value::Nil;
        }
        *self.secrets.get(s.idx, s.generation)
    }

    pub fn userdata(&self, u: UdRef) -> &Userdata {
        self.userdata.get(u.idx, u.generation)
    }

    pub fn userdata_mut(&mut self, u: UdRef) -> &mut Userdata {
        self.userdata.get_mut(u.idx, u.generation)
    }

    /// Frees unmarked strings, dropping them from the intern table.
    pub(crate) fn sweep_strings(&mut self) {
        let intern = &mut self.intern;
        self.strings.sweep(|s| {
            intern.remove(&s.bytes);
        });
    }

    /// Live objects of every kind (for `collectgarbage("count")`-style
    /// estimates and tests).
    pub fn live_objects(&self) -> usize {
        self.strings.live()
            + self.tables.live()
            + self.funcs.live()
            + self.upvals.live()
            + self.threads.live()
            + self.userdata.live()
    }

    /// An approximate size in bytes of everything live.
    pub fn estimate_bytes(&self) -> usize {
        let strings: usize = self
            .strings
            .iter()
            .map(|(_, _, s)| s.bytes.len() + 32)
            .sum();
        let tables: usize = self
            .tables
            .iter()
            .map(|(_, _, t)| 64 + t.capacity_bytes())
            .sum();
        strings
            + tables
            + self.funcs.live() * 64
            + self.upvals.live() * 32
            + self.threads.live() * 256
            + self.userdata.live() * 64
            + self.secrets.live() * 32
    }

    /// The approximate bytes of everything live ([`estimate_bytes`]),
    /// by owner: the taint of the code that made each object (0: secure
    /// code's), as the client counts each addon's memory (decision T610).
    ///
    /// [`estimate_bytes`]: Self::estimate_bytes
    pub fn bytes_by_owner(&self) -> FxHashMap<u32, u64> {
        let mut sums = FxHashMap::default();
        self.strings
            .sum_by_owner(&mut sums, |s| s.bytes.len() as u64 + 32);
        self.tables
            .sum_by_owner(&mut sums, |t| 64 + t.capacity_bytes() as u64);
        self.funcs.sum_by_owner(&mut sums, |_| 64);
        self.upvals.sum_by_owner(&mut sums, |_| 32);
        self.threads.sum_by_owner(&mut sums, |_| 256);
        self.userdata.sum_by_owner(&mut sums, |_| 64);
        self.secrets.sum_by_owner(&mut sums, |_| 32);
        sums
    }

    /// The value's object identity, for `tostring` and table keys.
    pub fn address(v: Value) -> Option<u64> {
        let (kind, idx) = match v {
            Value::Table(t) => (1u64, t.idx),
            Value::Func(f) => (2, f.idx),
            Value::Thread(t) => (3, t.idx),
            Value::Userdata(u) => (4, u.idx),
            _ => return None,
        };
        Some((kind << 28) | (u64::from(idx) * 8 + 0x1000_0000))
    }
}
