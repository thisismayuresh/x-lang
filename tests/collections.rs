//! Collections parity: the `System.utils.Collections` classes exercised
//! end-to-end (`new Stack()`, `HashMap` callbacks, Set algebra, `PriorityQueue`
//! comparators, Trie walks, instance indexing, error messages). Expected
//! outputs were captured from the reference implementation.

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
    assert_eq!(
        result.output, want,
        "source:\n{source}\noutput: {:?}",
        result.output
    );
}

#[test]
fn set_class_instances_identity() {
    ok(
        "class Employee {\n    string name;\n    public Employee(string name) { this.name = name; }\n}\nfunction main() {\n    let Set<Employee> staff = new Set();\n    let Employee ann = new Employee(\"Ann\");\n    let Employee bo = new Employee(\"Bo\");\n    staff.add(ann);\n    staff.add(bo);\n    staff.add(ann);\n    print(staff.size());\n    print(staff.has(ann));\n    print(staff.has(new Employee(\"Ann\")));\n    staff.remove(bo);\n    print(staff.size(), staff.has(bo));\n}",
        &["2", "true", "false", "1 false"],
    );
}

#[test]
fn set_stores_objects_arrays_primitives() {
    ok(
        "function main() {\n    let Set<object> objects = new Set();\n    objects.add({id: 1});\n    objects.add({id: 1});\n    print(objects.size());\n\n    let Set<int[]> rows = new Set();\n    rows.add([1, 2]);\n    rows.add([1, 2]);\n    print(rows.size());\n\n    let Set<int> numbers = new Set<int>();\n    numbers.add(1);\n    numbers.add(1);\n    numbers.add(2);\n    print(numbers.size(), numbers.has(2), numbers.toArray());\n    print(numbers);\n}",
        &["2", "2", "2 true [1, 2]", "{1, 2}"],
    );
}

#[test]
fn set_membership_operator_and_iteration() {
    ok(
        "function main() {\n    let Set<int> numbers = new Set();\n    numbers.add(3);\n    numbers.add(1);\n    numbers.add(2);\n    let int sum = 0;\n    for (let value in numbers) {\n        sum = sum + value;\n    }\n    print(sum);\n    print(3 in numbers, 9 in numbers);\n}",
        &["6", "true false"],
    );
}

#[test]
fn set_algebra_dot_calls() {
    ok(
        "function main() {\n    let Set<string> left = new Set();\n    left.add(\"a\");\n    left.add(\"b\");\n    let Set<string> right = new Set();\n    right.add(\"b\");\n    right.add(\"c\");\n    print(left.union(right).size(), left.union(right).toArray());\n    print(left.intersection(right).size(), left.intersection(right).toArray());\n    print(left.difference(right).size(), left.difference(right).toArray());\n}",
        &["3 [a, b, c]", "1 [b]", "1 [a]"],
    );
}

#[test]
fn hashmap_iterates_keys() {
    ok(
        "function main() {\n    let HashMap map = new HashMap();\n    map.set(\"k1\", 1);\n    map.set(\"k2\", 2);\n    for (string k of map) { print(k); }\n}",
        &["k1", "k2"],
    );
}

#[test]
fn break_continue_inside_linkedlist_loop() {
    ok(
        "function main() {\n    let LinkedList list = new LinkedList();\n    list.add(1);\n    list.add(2);\n    list.add(3);\n    list.add(4);\n    for (integer v of list) {\n        if (v == 2) { continue; }\n        if (v == 4) { break; }\n        print(v);\n    }\n}",
        &["1", "3"],
    );
}

#[test]
fn hashmap_filter_map_readme() {
    ok(
        "function main() {\n    let map = new HashMap();\n    map.set(\"alpha\", \"one\");\n    map.set(\"beta\", \"two\");\n    function isLong(string[] entry) {\n        return entry[0].length > 3;\n    }\n    function uppercase(string[] entry) {\n        return [entry[0].toUpperCase(), entry[1]];\n    }\n    let filtered = map.filter(isLong);\n    print(filtered);\n    let mapped = map.map(uppercase);\n    print(mapped);\n}",
        &["{alpha: one, beta: two}", "{ALPHA: one, BETA: two}"],
    );
}

#[test]
fn stack_queue_basics() {
    ok(
        "import System.utils.Collections.Stack;\nimport System.utils.Collections.Queue;\nfunction main() {\n    let s = new Stack();\n    s.push(1); s.push(2);\n    print(s.pop(), s.peek(), s.size(), s.toArray());\n    let q = new Queue();\n    q.enqueue(\"a\"); q.enqueue(\"b\");\n    print(q.dequeue(), q.peek(), q.size(), q.toArray());\n}",
        &["2 1 1 [1]", "a b 1 [b]"],
    );
}

#[test]
fn linkedlist_basics() {
    ok(
        "function main() {\n    let l = new LinkedList();\n    l.add(1); l.add(2); l.add(3);\n    l.addFirst(0); l.addLast(9);\n    print(l.toArray());\n    print(l.get(0), l.getFirst(), l.getLast(), l.size());\n    print(l.contains(9), l.indexOf(9));\n    print(l.removeFirst(), l.size());\n    l.reverse();\n    print(l.toArray());\n}",
        &[
            "[0, 1, 2, 3, 9]",
            "0 0 9 5",
            "true 4",
            "0 4",
            "[9, 3, 2, 1]",
        ],
    );
}

#[test]
fn priorityqueue_natural_and_max() {
    ok(
        "function main() {\n    let pq = new PriorityQueue();\n    pq.enqueue(5); pq.enqueue(1); pq.enqueue(3);\n    print(pq.dequeue(), pq.peek(), pq.size());\n    print(pq.toArray());\n    let mx = new PriorityQueue(\"max\");\n    mx.enqueue(5); mx.enqueue(1); mx.enqueue(9);\n    print(mx.dequeue(), mx.toArray());\n}",
        &["1 3 2", "[3, 5]", "9 [5, 1]"],
    );
}

#[test]
fn priorityqueue_comparator() {
    ok(
        "function main() {\n    let pq = new PriorityQueue((a, b) => a.length - b.length);\n    pq.enqueue(\"aaaa\"); pq.enqueue(\"b\"); pq.enqueue(\"ccc\");\n    print(pq.dequeue());\n    print(pq.toArray());\n}",
        &["b", "[ccc, aaaa]"],
    );
}

#[test]
fn trie_basics() {
    ok(
        "function main() {\n    let t = new Trie();\n    t.insert(\"car\"); t.insert(\"card\"); t.insert(\"cat\"); t.insert(\"do\");\n    print(t.search(\"car\"), t.search(\"ca\"), t.startsWith(\"ca\"));\n    print(t.getAllWords(), t.size());\n    t.remove(\"card\");\n    print(t.search(\"card\"), t.getAllWords(), t.size());\n}",
        &[
            "true false true",
            "[car, card, cat, do] 4",
            "false [car, cat, do] 3",
        ],
    );
}

#[test]
fn hashmap_callbacks() {
    ok(
        "function main() {\n    let m = new HashMap();\n    m.set(\"a\", 1); m.set(\"b\", 2); m.set(\"c\", 3);\n    print(m.filter((pair) => pair[1] > 1).keys());\n    print(m.map((pair) => [pair[0], pair[1] * 10]).get(\"b\"));\n    print(m.reduce(0, (acc, pair) => acc + pair[1]));\n    print(m.computeIfAbsent(\"d\", (k) => k + \"!\"));\n    print(m.computeIfPresent(\"a\", (k, v) => v + 100));\n    print(m.get(\"a\"));\n}",
        &["[b, c]", "20", "6", "d!", "101", "101"],
    );
}

#[test]
fn linkedlist_group_partition_and_array_methods() {
    ok(
        "function main() {\n    let l = new LinkedList();\n    l.add(1); l.add(2); l.add(3); l.add(4);\n    print(l.groupBy((n) => n % 2 === 0 ? \"even\" : \"odd\").keys());\n    print(l.partition((n) => n > 2));\n    print(l.map((n) => n * n));\n    print(l.reduce((a, b) => a - b, 10));\n    print(l.find((n) => n > 2), l.some((n) => n === 3), l.every((n) => n > 0));\n    print(l.slice(1, 3), l.join(\"-\"), l.concat([9]));\n}",
        &[
            "[odd, even]",
            "[[3, 4], [1, 2]]",
            "[1, 4, 9, 16]",
            "0",
            "3 true true",
            "[2, 3] 1-2-3-4 [1, 2, 3, 4, 9]",
        ],
    );
}

#[test]
fn instance_indexing_and_missing_reads() {
    ok(
        "function main() {\n    let l = new LinkedList([10, 20, 30]);\n    print(l[1], l[2]);\n    let m = new HashMap();\n    m.set(\"a\", 1);\n    print(m[\"a\"], m[\"missing\"]);\n    try { print(l[9]); } catch (e) { print(\"oob: \" + e); }\n    try { print(l[-1]); } catch (e) { print(\"neg: \" + e); }\n    try { print(new Set([1])[0]); } catch (e) { print(\"setidx: \" + e); }\n}",
        &[
            "20 30",
            "1 null",
            "oob: Cannot access index 9: out of range for array of length 3",
            "neg: Cannot access index -1: out of range for array of length 3",
            "setidx: Cannot access index 0: object values are not indexable",
        ],
    );
}

#[test]
fn type_of_collections() {
    ok(
        "function main() {\n    print(typeOf(new HashMap()), typeOf(new Set()), typeOf(new Stack()));\n    print(typeOf(Stack), typeOf(List));\n    print(List === LinkedList);\n}",
        &["HashMap Set Stack", "object object", "true"],
    );
}

#[test]
fn collection_error_messages() {
    ok(
        "function main() {\n    try { new Stack(1); } catch (e) { print(\"A: \" + e); }\n    try { new HashMap(0); } catch (e) { print(\"B: \" + e); }\n    try { new PriorityQueue(\"min\"); } catch (e) { print(\"C: \" + e); }\n    try { new Queue().dequeue(); } catch (e) { print(\"D: \" + e); }\n    try { new Stack().pop(); } catch (e) { print(\"E: \" + e); }\n    try { new Set(5); } catch (e) { print(\"F: \" + e); }\n    try { new Set([1]).union(new HashMap()); } catch (e) { print(\"G: \" + e); }\n    try { new HashMap().set(\"k\"); } catch (e) { print(\"H: \" + e); }\n    try { new LinkedList().get(0); } catch (e) { print(\"I: \" + e); }\n    try { new Trie().insert(5); } catch (e) { print(\"J: \" + e); }\n    try { print(Stack.push(new Stack(), 1)); } catch (e) { print(\"K: \" + e); }\n    try { new LinkedList().reduce((a, b) => a); } catch (e) { print(\"L: \" + e); }\n}",
        &[
            "A: Stack.create initial value must be an array",
            "B: HashMap.create initial capacity must be a positive integer",
            "C: PriorityQueue.create argument must be 'max' or a comparator function",
            "D: Queue.dequeue: queue is empty",
            "E: Stack.pop: stack is empty",
            "F: Set.create initial value must be iterable",
            "G: Set.union: second argument must be a Set instance",
            "H: HashMap.set expects hashmap, key, and value arguments",
            "I: LinkedList.get index out of bounds",
            "J: Trie.insert word must be a string",
            "K: 'Stack.push' is not a static call — create an instance with 'new Stack()' and call 'instance.push(...)' on it",
            "L: Array.reduce of an empty array requires an initial value",
        ],
    );
}

#[test]
fn hashmap_key_coercion() {
    ok(
        "function main() {\n    let m = new HashMap();\n    m.set(1.5, \"f\");\n    m.set(true, \"b\");\n    m.set(3, \"i\");\n    m.set(2.0, \"two\");\n    print(m.keys());\n    print(m.get(\"1.5\"), m.get(\"True\"), m.get(\"3\"), m.get(\"2.0\"));\n    print(m.size());\n}",
        &["[1.5, True, 3, 2.0]", "f b i two", "4"],
    );
}

// `set` validates its key (Str/Int/Float/Bool) but every other method
// stringifies with Python's `str()` rules and never rejects — captured
// from the reference: null reads collapse onto `"None"`, undefined onto
// the `_UndefinedValue` address text.

#[test]
fn hashmap_reads_coerce_null_keys() {
    ok(
        "function main() {\n    let h = new HashMap();\n    h.set(\"None\", \"n\");\n    print(h.get(null), h.has(null), h.remove(null));\n    print(h.get(null));\n    let h2 = new HashMap();\n    print(h2.get(null), h2.has(null), h2.getOrDefault(null, \"d\"));\n    let h3 = new HashMap();\n    print(h3.computeIfAbsent(null, (k) => \"via-null\"));\n    print(h3.keys(), h3.get(\"None\"));\n}",
        &[
            "n true n",
            "null",
            "null false d",
            "via-null",
            "[None] via-null",
        ],
    );
}

#[test]
fn hashmap_reads_coerce_undefined_keys() {
    ok(
        "function main() {\n    let h = new HashMap();\n    print(h.computeIfAbsent(undefined, (k) => \"u\"));\n    print(h.get(undefined), h.has(undefined));\n    h.set(\"undefined\", \"s\");\n    print(h.get(undefined), h.get(\"undefined\"));\n}",
        &["u", "u true", "u s"],
    );
}

#[test]
fn hashmap_stringifies_array_dict_and_range_keys() {
    ok(
        "function main() {\n    let h = new HashMap();\n    print(h.computeIfAbsent([1, 2], (k) => \"arr\"));\n    print(h.get([1, 2]), h.get([1, 3]));\n    print(h.keys());\n    h.set(\"[1]\", \"imp\");\n    print(h.get([1]));\n    let h2 = new HashMap();\n    print(h2.computeIfAbsent({\"a\": 1, \"b\": 2}, (k) => \"d1\"));\n    print(h2.get({\"a\": 1, \"b\": 2}), h2.get({\"b\": 2, \"a\": 1}));\n    let h3 = new HashMap();\n    print(h3.computeIfAbsent(range(0, 5), (k) => \"r\"));\n    print(h3.keys(), h3.get(range(0, 5)), h3.get(range(0, 6)));\n}",
        &[
            "arr",
            "arr null",
            "[[1, 2]]",
            "imp",
            "d1",
            "d1 null",
            "r",
            "[range(0, 5)] r null",
        ],
    );
}

// Instance keys carry class + statics + fields: equal-content instances
// collide, mutating a static re-keys (the old entry goes stale), and a
// later `set` of the same string shadows the stringified key.
#[test]
fn hashmap_instance_keys_follow_class_statics() {
    ok(
        "class Box {\n    int v;\n    static int count = 0;\n    Box(int x) { this.v = x; }\n}\nfunction main() {\n    let h = new HashMap();\n    let b1 = new Box(1);\n    let b2 = new Box(1);\n    let b3 = new Box(2);\n    print(h.computeIfAbsent(b1, (k) => \"one\"));\n    print(h.get(b2), h.get(b3));\n    Box.count = 5;\n    print(h.get(b1));\n}",
        &["one", "one null", "null"],
    );
}

#[test]
fn bound_method_equality_and_hashing_follow_the_reference() {
    ok(
        "class Box {\n    int v;\n    Box(int x) { this.v = x; }\n    int twice() { return this.v * 2; }\n}\nfunction main() {\n    let b1 = new Box(1);\n    let b2 = new Box(1);\n    print(b1.twice === b2.twice, b1.twice === b1.twice);\n    let h = new HashMap();\n    print(h.computeIfAbsent(b1.twice, (k) => \"m\"));\n    print(h.get(b2.twice));\n}",
        &["true true", "m", "m"],
    );
}

#[test]
fn builtin_functions_cannot_be_impersonated_by_string_key() {
    ok(
        "function main() {\n    let h = new HashMap();\n    h.set(\"print\", \"fake\");\n    print(h.get(print));\n    print(h.computeIfAbsent(print, (k) => \"real\"));\n    print(h.get(print));\n}",
        &["null", "real", "real"],
    );
}

#[test]
fn exception_keys_separate_fresh_from_caught_values() {
    ok(
        "function main() {\n    let h = new HashMap();\n    print(h.computeIfAbsent(Exception(\"boom\"), (k) => \"e1\"));\n    print(h.get(Exception(\"boom\")));\n    try { throw Exception(\"boom\"); } catch (err) { print(h.get(err)); }\n    let h2 = new HashMap();\n    for (let i in range(0, 2)) {\n        try { null.foo; } catch (e) {\n            if (i == 0) { print(h2.computeIfAbsent(e, (k) => \"r\")); }\n            else { print(h2.get(e)); }\n        }\n    }\n}",
        &["e1", "e1", "null", "r", "r"],
    );
}

#[test]
fn groupby_and_map_stringify_null_callback_keys() {
    ok(
        "function main() {\n    let list = new LinkedList([1, 2, 3]);\n    let groups = list.groupBy((x) => x % 2 == 0 ? \"even\" : null);\n    print(groups.keys());\n    let h = new HashMap();\n    h.set(\"a\", 1);\n    let mapped = h.map((pair) => [null, pair[1] + 1]);\n    print(mapped.keys());\n}",
        &["[None, even]", "[None]"],
    );
}

#[test]
fn set_to_array_sorted_and_stringify() {
    ok(
        "function main() {\n    let s = new Set();\n    s.add(\"pear\"); s.add(\"apple\"); s.add(\"fig\");\n    print(s.toArray());\n    print(s);\n}",
        &["[apple, fig, pear]", "{apple, fig, pear}"],
    );
}

#[test]
fn for_of_priorityqueue_heap_view() {
    ok(
        "function main() {\n    let pq = new PriorityQueue();\n    pq.enqueue(3); pq.enqueue(1);\n    let out = [];\n    for (let v of pq) { out.push(v); }\n    print(out);\n    let st = new Stack();\n    st.push(\"a\"); st.push(\"b\");\n    let acc = \"\";\n    for (let v in st) { acc = acc + v; }\n    print(acc);\n}",
        &["[1, 3]", "ab"],
    );
}

#[test]
fn create_aliases_and_initializers() {
    ok(
        "function main() {\n    print(new Stack([7, 8]).toArray());\n    print(new Queue([1, 2]).toArray());\n    print(new LinkedList([\"x\"]).toArray());\n    try { Stack.create(); } catch (e) { print(\"A: \" + e); }\n    try { Stack.push(new Stack(), 1); } catch (e) { print(\"B: \" + e); }\n}",
        &[
            "[7, 8]",
            "[1, 2]",
            "[x]",
            "A: 'Stack' is a class — construct with 'new Stack()'",
            "B: 'Stack.push' is not a static call — create an instance with 'new Stack()' and call 'instance.push(...)' on it",
        ],
    );
}

// ── examples/dsa_tests goldens (captured from the reference) ────────────

fn run_example(name: &str, expected: &[&str]) {
    let full = format!("{}/examples/dsa_tests/{name}", env!("CARGO_MANIFEST_DIR"));
    let source =
        std::fs::read_to_string(&full).unwrap_or_else(|error| panic!("read {full}: {error}"));
    let result = run_files(&[(full.clone(), source)], Some(&full));
    assert!(result.ok, "{full}\nerrors: {:?}", result.errors);
    let want: Vec<String> = expected.iter().map(|line| (*line).to_string()).collect();
    assert_eq!(result.output, want, "{full}\noutput: {:?}", result.output);
}

#[test]
fn dsa_all_tests() {
    run_example(
        "all_tests.x",
        &[
            "=== Running All DSA Tests ===\n",
            "--- HashMap ---",
            "Created map with 2 entries",
            "Size: 2",
            "Get key1: value1",
            "Has key2: true",
            "Keys: [key1, key2]",
            "Values: [value1, 42]",
            "Entries: [[key1, value1], [key2, 42]]",
            "Size after remove: 1",
            "Size after clear: 0",
            "\n--- LinkedList ---",
            "Created list with 3 elements",
            "Size: 3",
            "Get index 0: first",
            "Get first: first",
            "Get last: third",
            "After addFirst: zero",
            "Size after remove: 3",
            "To array: [zero, first, third]",
            "\n--- Stack ---",
            "Pushed a, b, c",
            "Size: 3",
            "Peek: c",
            "Pop: c",
            "Peek after pop: b",
            "To array: [a, b]",
            "\n--- Queue ---",
            "Enqueued x, y, z",
            "Size: 3",
            "Peek: x",
            "Dequeue: x",
            "Peek after dequeue: y",
            "To array: [y, z]",
            "\n--- PriorityQueue ---",
            "Enqueued 5, 2, 8",
            "Size: 3",
            "Peek (should be 2): 2",
            "Dequeue: 2",
            "Next peek: 5",
            "\n--- Trie ---",
            "Inserted: hello, world, hey",
            "Search 'hello': true",
            "Search 'hey': true",
            "Starts with 'he': true",
            "All words: [hello, hey, world]",
            "Size: 3",
            "Size after remove 'hey': 2",
            "\n=== All DSA tests completed ===",
        ],
    );
}

#[test]
fn dsa_hashmap_test() {
    run_example(
        "hashmap_test.x",
        &[
            "=== HashMap Tests ===",
            "\nTest 1: Basic operations",
            "Set name, age, and number key",
            "Get name: Alice",
            "Get age: 30",
            "Get 42: number key",
            "Has name: true",
            "Has unknown: false",
            "Size: 3",
            "\nTest 2: getOrDefault",
            "Get existing with default: Alice",
            "Get missing with default: default",
            "\nTest 3: computeIfAbsent",
            "First compute: 50",
            "Second compute (cached): 50",
            "Visited size: 1",
            "\nTest 4: computeIfPresent",
            "Doubled score: 200",
            "Non-existent key not added: false",
            "\nTest 5: Keys, values, entries",
            "Keys: [name, age, 42]",
            "Values: [Alice, 30, number key]",
            "Entries: [[name, Alice], [age, 30], [42, number key]]",
            "\nTest 6: Remove",
            "Removed value: 30",
            "Size after remove: 2",
            "Has age after remove: false",
            "\nTest 7: Merge",
            "Merged size: 4",
            "Merged entries: [[name, Alice], [42, number key], [city, NYC], [country, USA]]",
            "\nTest 8: Filter",
            "Filtered (key length > 3): [[name, Alice], [city, NYC], [country, USA]]",
            "\nTest 9: Map (transform)",
            "Mapped (uppercase keys): [[NAME, Alice], [42, number key], [CITY, NYC], [COUNTRY, USA]]",
            "\nTest 10: Reduce",
            "Sum of numeric values: 0",
            "\nTest 11: putAll",
            "Target after putAll: [[existing, value], [city, NYC], [country, USA]]",
            "\nTest 12: Clear",
            "Size after clear: 0",
            "\n=== All HashMap tests completed ===",
        ],
    );
}

#[test]
fn dsa_import_test() {
    run_example(
        "import_test.x",
        &[
            "=== Testing Import Syntax ===",
            "HashMap with import: value",
            "Stack with import: item",
            "Queue with import: item",
            "\n=== All import tests passed ===",
        ],
    );
}

#[test]
fn dsa_linkedlist_test() {
    run_example(
        "linkedlist_test.x",
        &[
            "=== LinkedList Tests ===",
            "\nTest 1: Basic operations",
            "Added three elements",
            "Size: 3",
            "Is empty: false",
            "Get index 0: first",
            "Get index 1: second",
            "Get index 2: third",
            "\nTest 2: addFirst and addLast",
            "After addFirst and addLast:",
            "First: zero",
            "Last: fourth",
            "Size: 5",
            "\nTest 3: Contains and indexOf",
            "Contains 'second': true",
            "Contains 'missing': false",
            "Index of 'second': 2",
            "Index of 'missing': -1",
            "\nTest 4: Remove",
            "Removed 'second': true",
            "Size after remove: 4",
            "Index of 'second' after remove: -1",
            "\nTest 5: removeFirst and removeLast",
            "Removed first: zero",
            "Removed last: fourth",
            "Current first: first",
            "Current last: third",
            "Size: 2",
            "\nTest 6: ToArray",
            "Array: [first, third]",
            "\nTest 7: Reverse",
            "After reverse:",
            "First: third",
            "Last: first",
            "Array: [third, first]",
            "\nTest 8: Create with initial array",
            "Created from array: [10, 20, 30, 40]",
            "Size: 4",
            "\nTest 9: Clear",
            "Size after clear: 0",
            "Is empty: true",
            "\nTest 10: Error handling",
            "Empty list size: 0",
            "Try removeFirst on empty (should error):",
            "\n=== All LinkedList tests completed ===",
        ],
    );
}

#[test]
fn dsa_new_syntax_test() {
    run_example(
        "new_syntax_test.x",
        &[
            "=== Testing new Syntax ===",
            "Stack with new: second",
            "Stack with type annotation: item",
            "HashMap: value",
            "Queue: item",
            "\n=== All new syntax tests passed ===",
        ],
    );
}

#[test]
fn dsa_priorityqueue_test() {
    run_example(
        "priorityqueue_test.x",
        &[
            "=== PriorityQueue Tests ===",
            "\nTest 1: Basic operations with numbers",
            "Enqueued: 5, 2, 8, 1, 10",
            "Size: 5",
            "Peek (should be smallest): 1",
            "\nTest 2: Dequeue in priority order",
            "Dequeue order (ascending):",
            "   1",
            "   2",
            "   5",
            "   8",
            "   10",
            "\nTest 3: String priority (lexicographic)",
            "Enqueued: zebra, apple, mango, banana",
            "Dequeue order:",
            "   apple",
            "   banana",
            "   mango",
            "   zebra",
            "\nTest 4: Mixed operations",
            "After enqueue 3, 1:",
            "Peek: 1",
            "After enqueue 2:",
            "Peek: 1",
            "Dequeue: 1",
            "New peek: 2",
            "\nTest 5: Clear",
            "Size before clear: 3",
            "Size after clear: 0",
            "Is empty: true",
            "\nTest 6: ToArray",
            "PriorityQueue as array: [3, 5, 7]",
            "\n=== All PriorityQueue tests completed ===",
        ],
    );
}

#[test]
fn dsa_queue_test() {
    run_example(
        "queue_test.x",
        &[
            "=== Queue Tests ===",
            "\nTest 1: Basic operations",
            "Enqueued three elements",
            "Size: 3",
            "Is empty: false",
            "Peek: first",
            "\nTest 2: Dequeue operations",
            "Dequeued: first",
            "Dequeued: second",
            "Current peek: third",
            "Size: 1",
            "\nTest 3: FIFO behavior",
            "Enqueued a, b, c in order",
            "Dequeue order:",
            "   a",
            "   b",
            "   c",
            "\nTest 4: Create with initial array",
            "Created from array: [1, 2, 3, 4, 5]",
            "Size: 5",
            "\nTest 5: Clear",
            "Size before clear: 2",
            "Size after clear: 0",
            "Is empty: true",
            "\nTest 6: ToArray",
            "Queue as array: [x, y, z]",
            "\n=== All Queue tests completed ===",
        ],
    );
}

#[test]
fn dsa_stack_test() {
    run_example(
        "stack_test.x",
        &[
            "=== Stack Tests ===",
            "\nTest 1: Basic operations",
            "Pushed three elements",
            "Size: 3",
            "Is empty: false",
            "Peek: third",
            "\nTest 2: Pop operations",
            "Popped: third",
            "Popped: second",
            "Current peek: first",
            "Size: 1",
            "\nTest 3: Create with initial array",
            "Created from array: [1, 2, 3, 4, 5]",
            "Size: 5",
            "\nTest 4: LIFO behavior",
            "Pushed a, b, c in order",
            "Pop order:",
            "   c",
            "   b",
            "   a",
            "\nTest 5: Clear",
            "Size before clear: 2",
            "Size after clear: 0",
            "Is empty: true",
            "\nTest 6: ToArray",
            "Stack as array: [x, y, z]",
            "\n=== All Stack tests completed ===",
        ],
    );
}

#[test]
fn dsa_trie_test() {
    run_example(
        "trie_test.x",
        &[
            "=== Trie Tests ===",
            "\nTest 1: Basic insert and search",
            "Inserted: hello, world, hey",
            "Search 'hello': true",
            "Search 'world': true",
            "Search 'hey': true",
            "Search 'he': false",
            "Size: 3",
            "\nTest 2: Starts with (prefix search)",
            "Starts with 'he': true",
            "Starts with 'wo': true",
            "Starts with 'z': false",
            "Starts with 'hello': true",
            "\nTest 3: Get all words",
            "All words in trie: [hello, hey, world]",
            "\nTest 4: Remove",
            "Removed 'hey': false",
            "Search 'hey' after remove: false",
            "Starts with 'he' after remove: true",
            "Size after remove: 2",
            "All words: [hello, world]",
            "\nTest 5: Remove non-existent word",
            "Removed 'nonexistent': false",
            "Size: 2",
            "\nTest 6: Complex prefix structure",
            "Inserted: app, apple, application, apply, cat, category",
            "All words: [app, apple, application, apply, cat, category]",
            "Starts with 'app': true",
            "Starts with 'cat': true",
            "\nTest 7: Remove with shared prefix",
            "After removing 'app':",
            "All words: [apple, application, apply, cat, category]",
            "Search 'apple': true",
            "Starts with 'app': true",
            "\nTest 8: Clear",
            "Size before clear: 5",
            "Size after clear: 0",
            "Is empty: true",
            "All words: []",
            "\nTest 9: Empty trie operations",
            "Empty trie size: 0",
            "Empty trie is empty: true",
            "Search in empty: false",
            "Starts with in empty: false",
            "\n=== All Trie tests completed ===",
        ],
    );
}

// ── known divergences ───────────────────────────────────────────────────

/// The reference iterates a `Set` in `CPython` hash-table order —
/// nondeterministic across runs for strings, slot order for small int
/// sets (`{3, 1, 2}` walks `1, 2, 3`) — while the port keeps insertion
/// order. Python's own suite only asserts order-independent results
/// (loop sums, sorted `toArray`), so nothing pins this; the expected
/// lines below are the reference's int-set order.
#[test]
#[ignore = "known divergence: Set iteration order vs CPython hash order"]
fn set_for_of_order_diverges_from_reference() {
    ok(
        "function main() {
    let Set<int> numbers = new Set();
    numbers.add(3);
    numbers.add(1);
    numbers.add(2);
    let out = [];
    for (let v of numbers) { out.push(v); }
    print(out);
}",
        &["[1, 2, 3]"],
    );
}
