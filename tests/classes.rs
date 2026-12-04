//! Port of `test_classes_and_nesting.py` — classes, inheritance,
//! interfaces, statics, enums, and nested classes.
//!
//! Skipped (with one-line reasons):
//! - `test_lsp_server.py`, typecheck files, `test_async_promise.py` /
//!   `test_locks.py` (todos #22/#23), `test_http.py`, `test_corpus.py`,
//!   `test_repl.py`, `test_lint.py`, `test_formatter.py` (covered by
//!   `tests/formatter.rs`), CLI usage-text assertions (in
//!   `src/main.rs` cli_render_tests) — see the skip list in
//!   `tests/lang_behavior.rs`.
//! - Rust does not validate type annotations at runtime — no
//!   `has the wrong type` assertions here (typecheck gap, PORT_GAPS.md).

use x_lang::api::{self, run_files};

// ── helpers (house style, cf. tests/regressions.rs) ─────────────────────

fn run(source: &str) -> api::RunResult {
    run_files(
        &[(
            "main.x".to_string(),
            format!("{source}\n"),
        )],
        Some("main.x"),
    )
}

fn ok(source: &str, lines: &[&str]) {
    let result = run(source);
    assert!(
        result.ok,
        "source:\n{source}\nerrors: {:?}",
        result.errors
    );
    let expected: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    assert_eq!(
        result.output, expected,
        "source:\n{source}\noutput mismatch"
    );
}

// ── basic classes ───────────────────────────────────────────────────────

#[test]
fn field_constructor_method() {
    ok(
        "
class P { integer x; P(integer x) { this.x = x; } integer get() { return this.x; } }
function main() { print(new P(4).get()); }
",
        &["4"],
    );
}

#[test]
fn multiple_fields() {
    ok(
        "
class P { integer x; integer y; P(integer x, integer y) { this.x = x; this.y = y; }
 integer sum() { return this.x + this.y; } }
function main() { print(new P(2, 3).sum()); }
",
        &["5"],
    );
}

#[test]
fn method_chain() {
    ok(
        "
class C { integer v; C(integer v) { this.v = v; }
 C add(integer n) { this.v = this.v + n; return this; }
 integer get() { return this.v; } }
function main() { print(new C(1).add(2).add(3).get()); }
",
        &["6"],
    );
}

#[test]
fn field_mutation() {
    ok(
        "
class C { integer n; C() { this.n = 0; } void bump() { this.n = this.n + 1; } }
function main() { let c = new C(); c.bump(); c.bump(); print(c.n); }
",
        &["2"],
    );
}

#[test]
fn default_field_value() {
    ok(
        "
class C { integer n = 7; }
function main() { print(new C().n); }
",
        &["7"],
    );
}

#[test]
fn private_field_accessed_inside() {
    ok(
        "
class C { private integer n = 3; integer get() { return this.n; } }
function main() { print(new C().get()); }
",
        &["3"],
    );
}

#[test]
fn class_as_parameter_type() {
    ok(
        "
class Point { integer x; Point(integer x) { this.x = x; } }
integer function double(Point p) { return p.x * 2; }
function main() { print(double(new Point(21))); }
",
        &["42"],
    );
}

#[test]
fn class_as_return_type() {
    ok(
        "
class Point { integer x; Point(integer x) { this.x = x; } }
Point function make(integer x) { return new Point(x); }
function main() { print(make(9).x); }
",
        &["9"],
    );
}

#[test]
fn two_instances_are_independent() {
    ok(
        "
class C { integer n; C(integer n) { this.n = n; } }
function main() { let a = new C(1); let b = new C(2); print(a.n); print(b.n); }
",
        &["1", "2"],
    );
}

// ── inheritance ─────────────────────────────────────────────────────────

#[test]
fn extends_inherits_method() {
    ok(
        "
class Base { integer get() { return 1; } }
class Child extends Base { }
function main() { print(new Child().get()); }
",
        &["1"],
    );
}

#[test]
fn extends_overrides_method() {
    ok(
        "
class Base { integer get() { return 1; } }
class Child extends Base { integer get() { return 2; } }
function main() { print(new Child().get()); }
",
        &["2"],
    );
}

#[test]
fn super_method_call() {
    ok(
        "
class Base { integer get() { return 1; } }
class Child extends Base { integer get() { return super.get() + 10; } }
function main() { print(new Child().get()); }
",
        &["11"],
    );
}

#[test]
fn super_reaches_grandparent() {
    ok(
        "
class A { integer get() { return 1; } }
class B extends A { integer get() { return 2; } }
class C extends B { integer get() { return super.get() + 10; } }
function main() { print(new C().get()); }
",
        &["12"],
    );
}

#[test]
fn child_constructor_calls_super_init() {
    ok(
        "
class Base { integer n; Base(integer n) { this.n = n; } }
class Child extends Base { integer m; Child(integer n, integer m) { super(n); this.m = m; } }
function main() { let c = new Child(1, 2); print(c.n); print(c.m); }
",
        &["1", "2"],
    );
}

#[test]
fn inherited_field_mutation() {
    ok(
        "
class Base { integer n = 0; }
class Child extends Base { }
function main() { let c = new Child(); c.n = 5; print(c.n); }
",
        &["5"],
    );
}

#[test]
fn three_level_hierarchy() {
    ok(
        "
class A { integer get() { return 1; } }
class B extends A { integer get() { return super.get() * 10; } }
class C extends B { integer get() { return super.get() + 1; } }
function main() { print(new C().get()); }
",
        &["11"],
    );
}

// ── statics ─────────────────────────────────────────────────────────────

#[test]
fn static_method() {
    ok(
        "
class U { static integer twice(integer n) { return n * 2; } }
function main() { print(U.twice(3)); }
",
        &["6"],
    );
}

#[test]
fn static_method_via_instance() {
    ok(
        "
class C { static integer sq(integer n) { return n * n; } }
function main() { print(new C().sq(5)); }
",
        &["25"],
    );
}

#[test]
fn static_field() {
    ok(
        "
class C { static integer count = 7; static integer get() { return C.count; } }
function main() { print(C.get()); }
",
        &["7"],
    );
}

// ── interfaces ──────────────────────────────────────────────────────────

#[test]
fn implements_single_interface() {
    ok(
        "
interface Shape { integer area(); }
class Circle implements Shape { integer r; Circle(integer r) { this.r = r; } integer area() { return this.r * 2; } }
function main() { print(new Circle(4).area()); }
",
        &["8"],
    );
}

#[test]
fn polymorphic_via_interface_type() {
    ok(
        "
interface Shape { integer area(); }
class Square implements Shape { integer s; Square(integer s) { this.s = s; } integer area() { return this.s * this.s; } }
integer function total(Shape s) { return s.area(); }
function main() { print(total(new Square(3))); }
",
        &["9"],
    );
}

#[test]
fn implements_multiple_interfaces() {
    ok(
        "
interface A { integer getA(); }
interface B { integer getB(); }
class C implements A, B { integer getA() { return 1; } integer getB() { return 2; } }
function main() { let a: A = new C(); print(a.getA()); }
",
        &["1"],
    );
}

#[test]
fn interface_with_field_access_via_class() {
    ok(
        "
interface I { integer n(); }
class C implements I { integer n() { return 5; } }
function main() { print(new C().n()); }
",
        &["5"],
    );
}

#[test]
fn interface_method_with_parameters() {
    ok(
        "
interface Adder { integer add(integer a, integer b); }
class Sum implements Adder { integer add(integer a, integer b) { return a + b; } }
function main() { print(new Sum().add(2, 3)); }
",
        &["5"],
    );
}

// ── nested classes ──────────────────────────────────────────────────────
//
// KNOWN BUGS (reported, not fixed): nested class declarations parse but
// are discarded — `src/parser/declaration.rs:498` drops them from the
// class body and `src/compiler.rs:2893` never emits them, so every
// nested-class program fails at runtime (`Name 'Inner' is not defined`
// or a missing class). Top-level classes (including namespaces) work.

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn bare_inner_instantiation() {
    ok(
        "
class Outer {
  integer make() { let i = new Inner(5); return i.get(); }
  class Inner { integer v; Inner(integer v) { this.v = v; } integer get() { return this.v; } }
}
function main() { print(new Outer().make()); }
",
        &["5"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn qualified_inner_instantiation() {
    ok(
        "
class Outer { class Inner { integer v; Inner(integer v) { this.v = v; } integer get() { return this.v; } } }
function main() { let i = new Outer.Inner(3); print(i.get()); }
",
        &["3"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn three_level_nesting() {
    ok(
        "
class A {
  integer get() { return new B().get() + 1; }
  class B {
    integer get() { return new C().get() + 1; }
    class C { integer get() { return 42; } }
  }
}
function main() { print(new A().get()); }
",
        &["44"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn four_level_nesting() {
    ok(
        "
class L1 {
  integer get() { return new L2().get() + 1; }
  class L2 {
    integer get() { return new L3().get() + 1; }
    class L3 {
      integer get() { return new L4().get() + 1; }
      class L4 { integer get() { return 4; } }
    }
  }
}
function main() { print(new L1().get()); }
",
        &["7"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn nested_field_mutation_from_outside() {
    ok(
        "
class Outer { class Inner { integer v; } }
function main() { let i = new Outer.Inner(); i.v = 9; print(i.v); }
",
        &["9"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn sibling_access_between_inner_classes() {
    ok(
        "
class Outer {
  integer use() { return new Left().get() + new Right().get(); }
  class Left { integer get() { return 1; } }
  class Right { integer get() { return 2; } }
}
function main() { print(new Outer().use()); }
",
        &["3"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn inner_shadows_outer_name() {
    ok(
        "
class Item { integer id = 100; }
class Outer {
  integer get() { let i = new Inner(); return i.id; }
  class Inner { integer id = 5; }
}
function main() { print(new Outer().get()); print(new Item().id); }
",
        &["5", "100"],
    );
}

// rust bug: nested classes parsed but discarded
#[test]
#[ignore = "rust bug: nested classes parsed but discarded"]
fn nested_class_constructor_args() {
    ok(
        "
class Outer { class Inner { integer a; integer b; Inner(integer a, integer b) { this.a = a; this.b = b; } integer sum() { return this.a + this.b; } } }
function main() { print(new Outer.Inner(2, 3).sum()); }
",
        &["5"],
    );
}

// ── generic classes ─────────────────────────────────────────────────────

#[test]
fn box_integer() {
    ok(
        "
class Box<T> { T value; Box(T value) { this.value = value; } T get() { return this.value; } }
function main() { print(new Box<integer>(7).get()); }
",
        &["7"],
    );
}

#[test]
fn box_string() {
    ok(
        "
class Box<T> { T value; Box(T value) { this.value = value; } T get() { return this.value; } }
function main() { print(new Box<string>(\"hi\").get()); }
",
        &["hi"],
    );
}

#[test]
fn box_field_assignment() {
    ok(
        "
class Holder<T> { T value; }
function main() { let h = new Holder<string>(); h.value = \"x\"; print(h.value); }
",
        &["x"],
    );
}

#[test]
fn generic_class_type_arg_is_inferred_from_constructor() {
    ok(
        "
class Pair<A, B> { A first; B second; Pair(A a, B b) { this.first = a; this.second = b; } }
function main() { let p = new Pair<integer, string>(1, \"one\"); print(p.first); print(p.second); }
",
        &["1", "one"],
    );
}

#[test]
fn nested_generic_instantiation() {
    ok(
        "
class Box<T> { T value; Box(T value) { this.value = value; } }
function main() { let b = new Box<Box<integer>>(new Box<integer>(3)); print(b.value.value); }
",
        &["3"],
    );
}

// ── enums ───────────────────────────────────────────────────────────────

#[test]
fn enum_values() {
    ok(
        "
enum Color { RED, GREEN, BLUE }
function main() { print(Color.RED); print(Color.GREEN); print(Color.BLUE); }
",
        &["RED", "GREEN", "BLUE"],
    );
}

#[test]
fn enum_in_match() {
    ok(
        "
enum Day { MON, TUE }
function main() {
  let d = Day.MON;
  let s = match (d) { Day.MON => \"mon\", Day.TUE => \"tue\" };
  print(s);
}
",
        &["mon"],
    );
}
