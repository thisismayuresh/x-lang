//! `for await`, Async helpers, and System.concurrent.Thread parity.
//!
//! This VM is single-threaded: worker bodies run eagerly and `join()` reads
//! the stored outcome. These tests pin the observable language surface.

use x_lang::api::{self, run_files};

fn run(source: &str) -> api::RunResult {
    run_files(
        &[("main.x".to_string(), source.to_string())],
        Some("main.x"),
    )
}

fn ok(source: &str, expected: &[&str]) {
    let result = run(source);
    assert!(result.ok, "source:\n{source}\nerrors: {:?}", result.errors);
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(result.output, want, "source:\n{source}");
}

fn err(source: &str, needle: &str) {
    let result = run(source);
    assert!(!result.ok, "source:\n{source}\nexpected failure");
    let messages: Vec<&str> = result
        .errors
        .iter()
        .map(|error| error.message.as_str())
        .collect();
    assert!(
        messages.iter().any(|message| message.contains(needle)),
        "source:\n{source}\nexpected `{needle}` in {messages:?}"
    );
}

#[test]
fn for_await_binds_each_value() {
    ok(
        "
async function main() {
    for await (let value of [\"a\", \"b\", \"c\"]) {
        print(value);
    }
}
",
        &["a", "b", "c"],
    );
}

#[test]
fn for_await_supports_destructuring() {
    ok(
        "
async function main() {
    for await (const [name, count] of [[\"a\", 1], [\"b\", 2]]) {
        print(name + \":\" + count);
    }
}
",
        &["a:1", "b:2"],
    );
}

#[test]
fn for_await_outside_an_async_function_is_rejected() {
    err(
        "
function main() {
    for await (let value of [1, 2]) { print(value); }
}
",
        "'await' is only valid inside an async function",
    );
}

#[test]
fn thread_start_join_and_is_alive() {
    ok(
        "
import System.concurrent.Thread

string function work(string label, integer number) {
    return label + \" #\" + number;
}

function main() {
    let ThreadHandle worker = Thread.start(work, [\"compile\", 7]);
    print(typeOf(worker));
    print(worker);
    print(worker.join());
    print(worker.isAlive());
}
",
        &["ThreadHandle", "[ThreadHandle]", "compile #7", "false"],
    );
}

#[test]
fn thread_errors_surface_when_joined() {
    err(
        "
import System.concurrent.Thread

function explode() {
    throw \"boom\";
}

function main() {
    let ThreadHandle worker = Thread.start(explode);
    print(\"started\");
    worker.join();
}
",
        "boom",
    );
}

#[test]
fn thread_start_validates_its_arguments() {
    err(
        "
import System.concurrent.Thread
function main() {
    Thread.start(42);
}
",
        "Thread.start expects an X function",
    );
    err(
        "
import System.concurrent.Thread
function f() {}
function main() {
    Thread.start(f, \"not an array\");
}
",
        "Thread.start arguments must be an array",
    );
}

#[test]
fn async_delay_resolves_to_its_result_and_all_keeps_order() {
    ok(
        "
import System.concurrent.Async

async function main() {
    let string one = await Async.delay(1, \"one\");
    let string[] all = await Async.all([one, \"two\", \"three\"]);
    for (let value of all) {
        print(value);
    }
}
",
        &["one", "two", "three"],
    );
}

#[test]
fn lock_is_reentrant_and_reports_balance_errors() {
    ok(
        "
import System.concurrent.Thread

let integer counter = 0;
let System.concurrent.Lock guard = System.concurrent.Lock();

integer function bump() {
    for (integer i in range(0, 100)) {
        guard.lock();
        counter = counter + 1;
        guard.unlock();
    }
    return 0;
}

function main() {
    print(guard.isLocked());
    print(guard.tryLock());
    print(guard.isLocked());
    guard.unlock();
    let ThreadHandle a = Thread.start(bump, []);
    let ThreadHandle b = Thread.start(bump, []);
    a.join();
    b.join();
    print(counter);
    print(guard.isLocked());
    print(typeOf(guard));
    print(guard);
}
",
        &["false", "true", "true", "200", "false", "Lock", "[Lock]"],
    );
    err(
        "
import System.concurrent.Lock
function main() {
    let System.concurrent.Lock guard = System.concurrent.Lock();
    guard.unlock();
}
",
        "Lock.unlock called on a lock this thread does not hold",
    );
}

#[test]
fn async_results_are_pending_promises_until_awaited() {
    ok(
        "
import System.concurrent.Async

async integer function compute(integer n) {
    return n * 2;
}

async function main() {
    let p = compute(21);
    print(typeOf(p));
    print(p);
    let integer value = await p;
    print(value);
    print(p);
    let delayed = Async.delay(1, \"ready\");
    print(delayed);
    print(await delayed);
}
",
        &[
            "Promise",
            "<Pending>",
            "42",
            "<Awaited>",
            "<Pending>",
            "ready",
        ],
    );
}

#[test]
fn async_combinators_resolve_values_and_return_promises() {
    ok(
        "
import System.concurrent.Async

async integer function compute(integer n) {
    return n * 2;
}

async function main() {
    print(await Async.all([compute(1), compute(2)]));
    print(await Async.race([compute(3), compute(4)]));
    print(await Async.any([compute(5), compute(6)]));
    print(await Async.allSettled([compute(7), compute(8)]));
}
",
        &[
            "[2, 4]",
            "6",
            "10",
            "[{status: fulfilled, value: 14}, {status: fulfilled, value: 16}]",
        ],
    );
}
