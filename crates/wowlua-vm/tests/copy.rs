//! A copy of a VM (`Vm::copy`): it goes on as the VM would have, and
//! neither sees what the other does.

use std::cell::RefCell;
use std::rc::Rc;

use wowlua_vm::Vm;

type Out = Rc<RefCell<String>>;

fn sink(out: &Out) -> impl FnMut(&[u8]) + 'static {
    let out = out.clone();
    move |b| out.borrow_mut().push_str(&String::from_utf8_lossy(b))
}

fn run(vm: &mut Vm, src: &str) {
    let f = vm.load(src.as_bytes(), "=copy").expect("compiles");
    vm.call(f, &[]).expect("runs");
}

/// Tables in traversal order, shared upvalues, metatables, a coroutine
/// half way, random numbers.
const WORLD: &str = "
    names = {} for i = 1, 40 do names['k' .. i] = i end names.k7 = nil names[3] = 'three'
    local n = 0
    function count() n = n + 1 return n end
    function peek() return n end
    count()
    object = setmetatable({}, { __index = function(_, k) return k .. '!' end })
    co = coroutine.create(function(a)
        local b = coroutine.yield(a + n)
        while true do b = coroutine.yield(b * 2) end
    end)
    coroutine.resume(co, 10)
    math.random()
    weak = setmetatable({}, { __mode = 'k' }) weak[names] = 1 weak[{}] = 2
";

const GO_ON: &str = "
    for k, v in pairs(names) do print(k, v) end
    print(count(), peek(), object.field, coroutine.resume(co, 4))
    print(math.random(), math.random(1000))
    names.k1 = 'changed' names.new = {} setmetatable(object, nil)
    print(tostring(names), #names, collectgarbage('count'))
    collectgarbage()
    local left = 0 for _ in pairs(weak) do left = left + 1 end print(left, object.field)
";

#[test]
fn a_copy_goes_on_as_the_vm_would_have() {
    let (a, b, again) = (Out::default(), Out::default(), Out::default());
    let mut vm = Vm::wow();
    run(&mut vm, WORLD);
    let mut first = vm.copy(sink(&a)).expect("nothing runs in it");
    // What the first copy does reaches neither the VM nor a later copy.
    run(&mut first, GO_ON);
    let mut second = vm.copy(sink(&b)).expect("nothing runs in it");
    drop(first);
    run(&mut second, GO_ON);
    assert_eq!(*a.borrow(), *b.borrow());
    // And the VM itself does the same.
    vm.set_output(sink(&again));
    run(&mut vm, GO_ON);
    assert_eq!(*a.borrow(), *again.borrow());
    assert!(a.borrow().contains("field!"), "{}", a.borrow());
}

#[test]
fn a_copy_counts_its_own_coverage() {
    let mut vm = Vm::new();
    vm.enable_coverage(Rc::new(|name| name == b"=copy"));
    run(&mut vm, "function called() return 1 end");
    let entries = |vm: &Vm| -> Vec<u32> {
        let cov = vm.coverage.as_ref().expect("coverage on");
        cov.protos.iter().map(|p| p.hits[0]).collect()
    };
    let mut copy = vm.copy(|_| {}).expect("nothing runs in it");
    assert_eq!(entries(&copy), [1, 0]);
    let called = copy.get_global("called");
    copy.call(called, &[]).expect("runs");
    assert_eq!(entries(&copy), [1, 1]);
    assert_eq!(entries(&vm), [1, 0]);
}

#[test]
fn a_profiled_vm_has_no_copy() {
    let mut vm = Vm::new();
    vm.start_profiling(Box::new(|| 0));
    assert!(vm.copy(|_| {}).is_none());
}
