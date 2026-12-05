//! Static completion catalog, ported verbatim from
//! `docs-site/playground/completions.js` (the playground's
//! `window.X_COMPLETIONS`), so the editor and the playground suggest the
//! same keywords, builtins, collection classes, and member lists.

/// One catalog entry: a completion label with its LSP kind, detail text,
/// and optional snippet body (`insertTextFormat` 2 when `Some`).
#[derive(Clone, Copy, Debug)]
pub struct CatItem {
    /// Completion label shown in the popup.
    pub label: &'static str,
    /// LSP `CompletionItemKind` number.
    pub kind: u8,
    /// Hover-style detail shown next to the label.
    pub detail: &'static str,
    /// Snippet body with `$0`/`$1` placeholders, when the entry inserts
    /// more than the bare label.
    pub snippet: Option<&'static str>,
}

pub static TYPES: &[CatItem] = &[
    CatItem {
        label: "integer",
        kind: 7,
        detail: "whole number",
        snippet: None,
    },
    CatItem {
        label: "int",
        kind: 7,
        detail: "alias for integer",
        snippet: None,
    },
    CatItem {
        label: "float",
        kind: 7,
        detail: "decimal number",
        snippet: None,
    },
    CatItem {
        label: "string",
        kind: 7,
        detail: "text",
        snippet: None,
    },
    CatItem {
        label: "boolean",
        kind: 7,
        detail: "true / false",
        snippet: None,
    },
    CatItem {
        label: "any",
        kind: 7,
        detail: "any value",
        snippet: None,
    },
    CatItem {
        label: "void",
        kind: 7,
        detail: "no return value",
        snippet: None,
    },
    CatItem {
        label: "var",
        kind: 7,
        detail: "inferred variable",
        snippet: None,
    },
    CatItem {
        label: "Promise<T>",
        kind: 7,
        detail: "async call result type",
        snippet: None,
    },
    CatItem {
        label: "Lock",
        kind: 7,
        detail: "System.concurrent.Lock handle",
        snippet: None,
    },
    CatItem {
        label: "ThreadHandle",
        kind: 7,
        detail: "running thread handle",
        snippet: None,
    },
];

pub static KEYWORDS: &[CatItem] = &[
    CatItem {
        label: "abstract",
        kind: 14,
        detail: "abstract class member",
        snippet: None,
    },
    CatItem {
        label: "as",
        kind: 14,
        detail: "import alias",
        snippet: None,
    },
    CatItem {
        label: "async",
        kind: 14,
        detail: "async function",
        snippet: None,
    },
    CatItem {
        label: "await",
        kind: 14,
        detail: "wait for async result",
        snippet: None,
    },
    CatItem {
        label: "break",
        kind: 14,
        detail: "exit loop / switch",
        snippet: None,
    },
    CatItem {
        label: "case",
        kind: 14,
        detail: "switch branch",
        snippet: None,
    },
    CatItem {
        label: "catch",
        kind: 14,
        detail: "handle exception",
        snippet: None,
    },
    CatItem {
        label: "class",
        kind: 14,
        detail: "declare a class",
        snippet: None,
    },
    CatItem {
        label: "const",
        kind: 14,
        detail: "immutable binding",
        snippet: None,
    },
    CatItem {
        label: "continue",
        kind: 14,
        detail: "next loop iteration",
        snippet: None,
    },
    CatItem {
        label: "default",
        kind: 14,
        detail: "switch default",
        snippet: None,
    },
    CatItem {
        label: "do",
        kind: 14,
        detail: "do…while loop",
        snippet: None,
    },
    CatItem {
        label: "else",
        kind: 14,
        detail: "alternate branch",
        snippet: None,
    },
    CatItem {
        label: "enum",
        kind: 14,
        detail: "enumerate values",
        snippet: None,
    },
    CatItem {
        label: "export",
        kind: 14,
        detail: "export declaration",
        snippet: None,
    },
    CatItem {
        label: "extends",
        kind: 14,
        detail: "inherit a class",
        snippet: None,
    },
    CatItem {
        label: "finally",
        kind: 14,
        detail: "always run block",
        snippet: None,
    },
    CatItem {
        label: "for",
        kind: 14,
        detail: "for loop",
        snippet: None,
    },
    CatItem {
        label: "function",
        kind: 14,
        detail: "declare a function",
        snippet: None,
    },
    CatItem {
        label: "if",
        kind: 14,
        detail: "conditional",
        snippet: None,
    },
    CatItem {
        label: "import",
        kind: 14,
        detail: "import a module",
        snippet: None,
    },
    CatItem {
        label: "implements",
        kind: 14,
        detail: "implement interfaces",
        snippet: None,
    },
    CatItem {
        label: "in",
        kind: 14,
        detail: "for-in / membership",
        snippet: None,
    },
    CatItem {
        label: "interface",
        kind: 14,
        detail: "declare an interface",
        snippet: None,
    },
    CatItem {
        label: "let",
        kind: 14,
        detail: "mutable binding",
        snippet: None,
    },
    CatItem {
        label: "match",
        kind: 14,
        detail: "pattern match",
        snippet: None,
    },
    CatItem {
        label: "namespace",
        kind: 14,
        detail: "namespace block",
        snippet: None,
    },
    CatItem {
        label: "new",
        kind: 14,
        detail: "construct instance",
        snippet: None,
    },
    CatItem {
        label: "of",
        kind: 14,
        detail: "for-of loop",
        snippet: None,
    },
    CatItem {
        label: "override",
        kind: 14,
        detail: "override method",
        snippet: None,
    },
    CatItem {
        label: "private",
        kind: 14,
        detail: "private access",
        snippet: None,
    },
    CatItem {
        label: "protected",
        kind: 14,
        detail: "protected access",
        snippet: None,
    },
    CatItem {
        label: "public",
        kind: 14,
        detail: "public access",
        snippet: None,
    },
    CatItem {
        label: "return",
        kind: 14,
        detail: "return from function",
        snippet: None,
    },
    CatItem {
        label: "static",
        kind: 14,
        detail: "static member",
        snippet: None,
    },
    CatItem {
        label: "super",
        kind: 14,
        detail: "parent constructor / method",
        snippet: None,
    },
    CatItem {
        label: "switch",
        kind: 14,
        detail: "switch statement",
        snippet: None,
    },
    CatItem {
        label: "this",
        kind: 14,
        detail: "current instance",
        snippet: None,
    },
    CatItem {
        label: "throw",
        kind: 14,
        detail: "raise exception",
        snippet: None,
    },
    CatItem {
        label: "try",
        kind: 14,
        detail: "try block",
        snippet: None,
    },
    CatItem {
        label: "virtual",
        kind: 14,
        detail: "virtual method",
        snippet: None,
    },
    CatItem {
        label: "while",
        kind: 14,
        detail: "while loop",
        snippet: None,
    },
    CatItem {
        label: "with",
        kind: 14,
        detail: "with statement",
        snippet: None,
    },
    CatItem {
        label: "null",
        kind: 14,
        detail: "null value",
        snippet: None,
    },
    CatItem {
        label: "true",
        kind: 14,
        detail: "boolean true",
        snippet: None,
    },
    CatItem {
        label: "false",
        kind: 14,
        detail: "boolean false",
        snippet: None,
    },
];

pub static BUILTINS: &[CatItem] = &[
    CatItem {
        label: "print",
        kind: 3,
        detail: "print(…values)",
        snippet: Some("print($1)$0"),
    },
    CatItem {
        label: "println",
        kind: 3,
        detail: "print with newline",
        snippet: None,
    },
    CatItem {
        label: "typeOf",
        kind: 3,
        detail: "typeOf(value) → string",
        snippet: None,
    },
    CatItem {
        label: "parseFloat",
        kind: 3,
        detail: "parseFloat(text) → float",
        snippet: None,
    },
    CatItem {
        label: "parseInt",
        kind: 3,
        detail: "parseInt(text, radix?) → integer",
        snippet: None,
    },
    CatItem {
        label: "length",
        kind: 10,
        detail: "array / string length",
        snippet: None,
    },
    CatItem {
        label: "sleep",
        kind: 3,
        detail: "sleep(ms) → Promise",
        snippet: None,
    },
    CatItem {
        label: "System",
        kind: 9,
        detail: "standard library root",
        snippet: None,
    },
];

pub static CLASSES: &[CatItem] = &[
    CatItem {
        label: "List",
        kind: 7,
        detail: "dynamic array",
        snippet: Some("new List()"),
    },
    CatItem {
        label: "LinkedList",
        kind: 7,
        detail: "linked list",
        snippet: Some("new LinkedList()"),
    },
    CatItem {
        label: "HashMap",
        kind: 7,
        detail: "key → value map",
        snippet: Some("new HashMap()"),
    },
    CatItem {
        label: "LinkedHashMap",
        kind: 7,
        detail: "ordered map",
        snippet: Some("new LinkedHashMap()"),
    },
    CatItem {
        label: "TreeMap",
        kind: 7,
        detail: "sorted map",
        snippet: Some("new TreeMap()"),
    },
    CatItem {
        label: "Set",
        kind: 7,
        detail: "unique values",
        snippet: Some("new Set()"),
    },
    CatItem {
        label: "TreeSet",
        kind: 7,
        detail: "sorted set",
        snippet: Some("new TreeSet()"),
    },
    CatItem {
        label: "Stack",
        kind: 7,
        detail: "LIFO stack",
        snippet: Some("new Stack()"),
    },
    CatItem {
        label: "Queue",
        kind: 7,
        detail: "FIFO queue",
        snippet: Some("new Queue()"),
    },
    CatItem {
        label: "PriorityQueue",
        kind: 7,
        detail: "priority queue",
        snippet: Some("new PriorityQueue()"),
    },
    CatItem {
        label: "Trie",
        kind: 7,
        detail: "prefix tree",
        snippet: Some("new Trie()"),
    },
    CatItem {
        label: "LRUCache",
        kind: 7,
        detail: "LRU cache",
        snippet: Some("new LRUCache()"),
    },
    CatItem {
        label: "Exception",
        kind: 7,
        detail: "base exception",
        snippet: Some("new Exception(\"message\")"),
    },
    CatItem {
        label: "IOException",
        kind: 7,
        detail: "I/O exception",
        snippet: Some("new IOException(\"message\")"),
    },
];

pub static SNIPPETS: &[CatItem] = &[
    CatItem {
        label: "function",
        kind: 15,
        detail: "function name(args) { … }",
        snippet: Some("function $1($2) {\n    $0\n}"),
    },
    CatItem {
        label: "void function",
        kind: 15,
        detail: "void function name(args) { … }",
        snippet: Some("void function $1($2) {\n    $0\n}"),
    },
    CatItem {
        label: "class",
        kind: 15,
        detail: "class Name { … }",
        snippet: Some("class $1 {\n    $0\n}"),
    },
    CatItem {
        label: "interface",
        kind: 15,
        detail: "interface Name { … }",
        snippet: Some("interface $1 {\n    $0\n}"),
    },
    CatItem {
        label: "for",
        kind: 15,
        detail: "for (let i = 0; …)",
        snippet: Some("for (let $1 = 0; $1 < $2; $1 = $1 + 1) {\n    $0\n}"),
    },
    CatItem {
        label: "for-in",
        kind: 15,
        detail: "for (item of items)",
        snippet: Some("for (let $1 of $2) {\n    $0\n}"),
    },
    CatItem {
        label: "while",
        kind: 15,
        detail: "while (cond) { … }",
        snippet: Some("while ($1) {\n    $0\n}"),
    },
    CatItem {
        label: "if",
        kind: 15,
        detail: "if (cond) { … }",
        snippet: Some("if ($1) {\n    $0\n}"),
    },
    CatItem {
        label: "try",
        kind: 15,
        detail: "try / catch / finally",
        snippet: Some("try {\n    $1\n} catch ($2) {\n    $0\n}"),
    },
];

/// After a `.` — members keyed by receiver type name, plus `"*"` for
/// receivers the server cannot resolve.
pub static MEMBERS: &[(&str, CatItem)] = &[
    (
        "*",
        CatItem {
            label: "length",
            kind: 10,
            detail: "size of array/string",
            snippet: None,
        },
    ),
    (
        "*",
        CatItem {
            label: "size",
            kind: 2,
            detail: "collection size()",
            snippet: None,
        },
    ),
    (
        "*",
        CatItem {
            label: "toString",
            kind: 2,
            detail: "stringify value",
            snippet: None,
        },
    ),
    (
        "*",
        CatItem {
            label: "message",
            kind: 10,
            detail: "exception message",
            snippet: None,
        },
    ),
    (
        "*",
        CatItem {
            label: "name",
            kind: 10,
            detail: "type / exception name",
            snippet: None,
        },
    ),
    (
        "Lock",
        CatItem {
            label: "lock",
            kind: 2,
            detail: "lock() — block until held",
            snippet: None,
        },
    ),
    (
        "Lock",
        CatItem {
            label: "tryLock",
            kind: 2,
            detail: "tryLock() / tryLock(ms)",
            snippet: None,
        },
    ),
    (
        "Lock",
        CatItem {
            label: "unlock",
            kind: 2,
            detail: "unlock() — release once",
            snippet: None,
        },
    ),
    (
        "Lock",
        CatItem {
            label: "isLocked",
            kind: 2,
            detail: "isLocked() → boolean",
            snippet: None,
        },
    ),
    (
        "ThreadHandle",
        CatItem {
            label: "join",
            kind: 2,
            detail: "join(timeoutSeconds?)",
            snippet: None,
        },
    ),
    (
        "ThreadHandle",
        CatItem {
            label: "isAlive",
            kind: 2,
            detail: "isAlive() → boolean",
            snippet: None,
        },
    ),
    (
        "concurrent",
        CatItem {
            label: "Lock",
            kind: 7,
            detail: "re-entrant mutex",
            snippet: Some("System.concurrent.Lock()"),
        },
    ),
    (
        "concurrent",
        CatItem {
            label: "Thread",
            kind: 9,
            detail: "System.concurrent.Thread",
            snippet: None,
        },
    ),
    (
        "concurrent",
        CatItem {
            label: "Async",
            kind: 9,
            detail: "System.concurrent.Async",
            snippet: None,
        },
    ),
    (
        "Async",
        CatItem {
            label: "delay",
            kind: 2,
            detail: "delay(ms, result?)",
            snippet: None,
        },
    ),
    (
        "Async",
        CatItem {
            label: "all",
            kind: 2,
            detail: "all(operations) → Promise",
            snippet: None,
        },
    ),
    (
        "Async",
        CatItem {
            label: "race",
            kind: 2,
            detail: "race(operations) → Promise",
            snippet: None,
        },
    ),
    (
        "Async",
        CatItem {
            label: "allSettled",
            kind: 2,
            detail: "allSettled(operations) → Promise",
            snippet: None,
        },
    ),
    (
        "Async",
        CatItem {
            label: "any",
            kind: 2,
            detail: "any(operations) → Promise",
            snippet: None,
        },
    ),
    (
        "Async",
        CatItem {
            label: "run",
            kind: 2,
            detail: "run(fn)",
            snippet: None,
        },
    ),
    (
        "Thread",
        CatItem {
            label: "start",
            kind: 2,
            detail: "start(fn, args?)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "add",
            kind: 2,
            detail: "add(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "addFirst",
            kind: 2,
            detail: "addFirst(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "addLast",
            kind: 2,
            detail: "addLast(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "concat",
            kind: 2,
            detail: "concat(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "contains",
            kind: 2,
            detail: "contains(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "every",
            kind: 2,
            detail: "every(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "filter",
            kind: 2,
            detail: "filter(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "find",
            kind: 2,
            detail: "find(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "first",
            kind: 2,
            detail: "first(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "forEach",
            kind: 2,
            detail: "forEach(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "getFirst",
            kind: 2,
            detail: "getFirst()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "getLast",
            kind: 2,
            detail: "getLast()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "groupBy",
            kind: 2,
            detail: "groupBy(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "indexOf",
            kind: 2,
            detail: "indexOf(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "join",
            kind: 2,
            detail: "join(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "last",
            kind: 2,
            detail: "last(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "map",
            kind: 2,
            detail: "map(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "partition",
            kind: 2,
            detail: "partition(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "pop",
            kind: 2,
            detail: "pop()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "push",
            kind: 2,
            detail: "push(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "reduce",
            kind: 2,
            detail: "reduce(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "removeFirst",
            kind: 2,
            detail: "removeFirst()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "removeLast",
            kind: 2,
            detail: "removeLast()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "reverse",
            kind: 2,
            detail: "reverse()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "slice",
            kind: 2,
            detail: "slice(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "some",
            kind: 2,
            detail: "some(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "sort",
            kind: 2,
            detail: "sort(...)",
            snippet: None,
        },
    ),
    (
        "List",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "add",
            kind: 2,
            detail: "add(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "addFirst",
            kind: 2,
            detail: "addFirst(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "addLast",
            kind: 2,
            detail: "addLast(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "concat",
            kind: 2,
            detail: "concat(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "contains",
            kind: 2,
            detail: "contains(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "every",
            kind: 2,
            detail: "every(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "filter",
            kind: 2,
            detail: "filter(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "find",
            kind: 2,
            detail: "find(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "first",
            kind: 2,
            detail: "first(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "forEach",
            kind: 2,
            detail: "forEach(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "getFirst",
            kind: 2,
            detail: "getFirst()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "getLast",
            kind: 2,
            detail: "getLast()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "groupBy",
            kind: 2,
            detail: "groupBy(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "indexOf",
            kind: 2,
            detail: "indexOf(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "join",
            kind: 2,
            detail: "join(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "last",
            kind: 2,
            detail: "last(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "map",
            kind: 2,
            detail: "map(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "partition",
            kind: 2,
            detail: "partition(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "pop",
            kind: 2,
            detail: "pop()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "push",
            kind: 2,
            detail: "push(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "reduce",
            kind: 2,
            detail: "reduce(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "removeFirst",
            kind: 2,
            detail: "removeFirst()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "removeLast",
            kind: 2,
            detail: "removeLast()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "reverse",
            kind: 2,
            detail: "reverse()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "slice",
            kind: 2,
            detail: "slice(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "some",
            kind: 2,
            detail: "some(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "sort",
            kind: 2,
            detail: "sort(...)",
            snippet: None,
        },
    ),
    (
        "LinkedList",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "computeIfAbsent",
            kind: 2,
            detail: "computeIfAbsent(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "computeIfPresent",
            kind: 2,
            detail: "computeIfPresent(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "entries",
            kind: 2,
            detail: "entries()",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "filter",
            kind: 2,
            detail: "filter(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "getOrDefault",
            kind: 2,
            detail: "getOrDefault(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "has",
            kind: 2,
            detail: "has(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "keys",
            kind: 2,
            detail: "keys()",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "map",
            kind: 2,
            detail: "map(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "merge",
            kind: 2,
            detail: "merge(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "putAll",
            kind: 2,
            detail: "putAll(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "reduce",
            kind: 2,
            detail: "reduce(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "set",
            kind: 2,
            detail: "set(...)",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "HashMap",
        CatItem {
            label: "values",
            kind: 2,
            detail: "values()",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "add",
            kind: 2,
            detail: "add(...)",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "difference",
            kind: 2,
            detail: "difference(...)",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "has",
            kind: 2,
            detail: "has(...)",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "intersection",
            kind: 2,
            detail: "intersection(...)",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "Set",
        CatItem {
            label: "union",
            kind: 2,
            detail: "union(...)",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "peek",
            kind: 2,
            detail: "peek()",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "pop",
            kind: 2,
            detail: "pop()",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "push",
            kind: 2,
            detail: "push(...)",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "Stack",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "dequeue",
            kind: 2,
            detail: "dequeue()",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "enqueue",
            kind: 2,
            detail: "enqueue(...)",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "peek",
            kind: 2,
            detail: "peek()",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "Queue",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "dequeue",
            kind: 2,
            detail: "dequeue()",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "enqueue",
            kind: 2,
            detail: "enqueue(...)",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "peek",
            kind: 2,
            detail: "peek()",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "PriorityQueue",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "getAllWords",
            kind: 2,
            detail: "getAllWords()",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "getWordsWithPrefix",
            kind: 2,
            detail: "getWordsWithPrefix(...)",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "insert",
            kind: 2,
            detail: "insert(...)",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "search",
            kind: 2,
            detail: "search(...)",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "Trie",
        CatItem {
            label: "startsWith",
            kind: 2,
            detail: "startsWith(...)",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "containsKey",
            kind: 2,
            detail: "containsKey(...)",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "firstKey",
            kind: 2,
            detail: "firstKey()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "items",
            kind: 2,
            detail: "items()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "iterator",
            kind: 2,
            detail: "iterator()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "keysInOrder",
            kind: 2,
            detail: "keysInOrder()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "lastKey",
            kind: 2,
            detail: "lastKey()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "put",
            kind: 2,
            detail: "put(...)",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON()",
            snippet: None,
        },
    ),
    (
        "TreeMap",
        CatItem {
            label: "valuesInOrder",
            kind: 2,
            detail: "valuesInOrder()",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "add",
            kind: 2,
            detail: "add(...)",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "contains",
            kind: 2,
            detail: "contains(...)",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "first",
            kind: 2,
            detail: "first(...)",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "iterator",
            kind: 2,
            detail: "iterator()",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "last",
            kind: 2,
            detail: "last(...)",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "TreeSet",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "containsKey",
            kind: 2,
            detail: "containsKey(...)",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "entries",
            kind: 2,
            detail: "entries()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "iterator",
            kind: 2,
            detail: "iterator()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "keys",
            kind: 2,
            detail: "keys()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "put",
            kind: 2,
            detail: "put(...)",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON()",
            snippet: None,
        },
    ),
    (
        "LinkedHashMap",
        CatItem {
            label: "values",
            kind: 2,
            detail: "values()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "capacity",
            kind: 2,
            detail: "capacity()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "containsKey",
            kind: 2,
            detail: "containsKey(...)",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "iterator",
            kind: 2,
            detail: "iterator()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "keysInOrder",
            kind: 2,
            detail: "keysInOrder()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "put",
            kind: 2,
            detail: "put(...)",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "LRUCache",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "containsKey",
            kind: 2,
            detail: "containsKey(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "entries",
            kind: 2,
            detail: "entries()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "get",
            kind: 2,
            detail: "get(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "iterator",
            kind: 2,
            detail: "iterator()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "put",
            kind: 2,
            detail: "put(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeMap",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "add",
            kind: 2,
            detail: "add(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "clear",
            kind: 2,
            detail: "clear()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "contains",
            kind: 2,
            detail: "contains(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "iterator",
            kind: 2,
            detail: "iterator()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "remove",
            kind: 2,
            detail: "remove(...)",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "size",
            kind: 2,
            detail: "size()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "toArray",
            kind: 2,
            detail: "toArray()",
            snippet: None,
        },
    ),
    (
        "ThreadSafeSet",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON()",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "sqrt",
            kind: 2,
            detail: "sqrt(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "pow",
            kind: 2,
            detail: "pow(base, exp)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "abs",
            kind: 2,
            detail: "abs(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "max",
            kind: 2,
            detail: "max(a, b, …)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "min",
            kind: 2,
            detail: "min(a, b, …)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "floor",
            kind: 2,
            detail: "floor(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "ceil",
            kind: 2,
            detail: "ceil(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "round",
            kind: 2,
            detail: "round(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "random",
            kind: 2,
            detail: "random()",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "randomInt",
            kind: 2,
            detail: "randomInt(max)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "factorial",
            kind: 2,
            detail: "factorial(n)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "gcd",
            kind: 2,
            detail: "gcd(a, b)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "lcm",
            kind: 2,
            detail: "lcm(a, b)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "sin",
            kind: 2,
            detail: "sin(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "cos",
            kind: 2,
            detail: "cos(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "tan",
            kind: 2,
            detail: "tan(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "log",
            kind: 2,
            detail: "log(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "log2",
            kind: 2,
            detail: "log2(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "log10",
            kind: 2,
            detail: "log10(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "exp",
            kind: 2,
            detail: "exp(x)",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "pi",
            kind: 10,
            detail: "π constant",
            snippet: None,
        },
    ),
    (
        "Math",
        CatItem {
            label: "e",
            kind: 10,
            detail: "Euler's number",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "length",
            kind: 10,
            detail: "character count",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "toString",
            kind: 2,
            detail: "toString() → string",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "valueOf",
            kind: 2,
            detail: "valueOf() → string",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "toUpperCase",
            kind: 2,
            detail: "toUpperCase()",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "toLowerCase",
            kind: 2,
            detail: "toLowerCase()",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "trim",
            kind: 2,
            detail: "trim()",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "strip",
            kind: 2,
            detail: "strip() — alias of trim()",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "stripLeading",
            kind: 2,
            detail: "stripLeading()",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "stripTrailing",
            kind: 2,
            detail: "stripTrailing()",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "isEmpty",
            kind: 2,
            detail: "isEmpty() → boolean",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "isBlank",
            kind: 2,
            detail: "isBlank() → boolean",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "startsWith",
            kind: 2,
            detail: "startsWith(prefix) → boolean",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "endsWith",
            kind: 2,
            detail: "endsWith(suffix) → boolean",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "contains",
            kind: 2,
            detail: "contains(text) → boolean",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "includes",
            kind: 2,
            detail: "includes(text) → boolean",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "indexOf",
            kind: 2,
            detail: "indexOf(text) → integer",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "lastIndexOf",
            kind: 2,
            detail: "lastIndexOf(text, from?) → integer",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "replace",
            kind: 2,
            detail: "replace(from, to)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "replaceAll",
            kind: 2,
            detail: "replaceAll(from, to)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "split",
            kind: 2,
            detail: "split(separator?) → string[]",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "charAt",
            kind: 2,
            detail: "charAt(index) → string",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "codePointAt",
            kind: 2,
            detail: "codePointAt(index) → integer",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "substring",
            kind: 2,
            detail: "substring(start, end?)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "slice",
            kind: 2,
            detail: "slice(start?, end?)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "repeat",
            kind: 2,
            detail: "repeat(count)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "padStart",
            kind: 2,
            detail: "padStart(length, fill?)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "padEnd",
            kind: 2,
            detail: "padEnd(length, fill?)",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "toCharArray",
            kind: 2,
            detail: "toCharArray() → string[]",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "chars",
            kind: 2,
            detail: "chars() → string[]",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "codePoints",
            kind: 2,
            detail: "codePoints() → integer[]",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "lines",
            kind: 2,
            detail: "lines() → string[]",
            snippet: None,
        },
    ),
    (
        "string",
        CatItem {
            label: "indent",
            kind: 2,
            detail: "indent(spaces)",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "io",
            kind: 9,
            detail: "System.io",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "utils",
            kind: 9,
            detail: "System.utils",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "process",
            kind: 9,
            detail: "System.process",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "concurrent",
            kind: 9,
            detail: "System.concurrent",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "Throwable",
            kind: 7,
            detail: "base throwable",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "Exception",
            kind: 7,
            detail: "Exception",
            snippet: None,
        },
    ),
    (
        "System",
        CatItem {
            label: "IOException",
            kind: 7,
            detail: "IOException",
            snippet: None,
        },
    ),
    (
        "utils",
        CatItem {
            label: "Math",
            kind: 9,
            detail: "import System.utils.Math",
            snippet: None,
        },
    ),
    (
        "utils",
        CatItem {
            label: "JSON",
            kind: 9,
            detail: "import System.utils.JSON",
            snippet: None,
        },
    ),
    (
        "utils",
        CatItem {
            label: "Collections",
            kind: 9,
            detail: "collections root",
            snippet: None,
        },
    ),
    (
        "utils",
        CatItem {
            label: "Crypto",
            kind: 9,
            detail: "host-only crypto helpers",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "randomBytes",
            kind: 2,
            detail: "Crypto.randomBytes(n) → integer[]",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "sha256",
            kind: 2,
            detail: "Crypto.sha256(data) → hex string",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "hmacSha256",
            kind: 2,
            detail: "Crypto.hmacSha256(key, data) → hex string",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "pbkdf2",
            kind: 2,
            detail: "Crypto.pbkdf2(password, salt, iterations, length) → integer[]",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "streamXor",
            kind: 2,
            detail: "Crypto.streamXor(data, key, nonce, offset) → integer[]",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "aes256CtrXor",
            kind: 2,
            detail: "Crypto.aes256CtrXor(data, key, nonce, offset) → integer[]",
            snippet: None,
        },
    ),
    (
        "Crypto",
        CatItem {
            label: "aes256EncryptBlock",
            kind: 2,
            detail: "Crypto.aes256EncryptBlock(key, block) → integer[]",
            snippet: None,
        },
    ),
    (
        "io",
        CatItem {
            label: "Console",
            kind: 9,
            detail: "console helpers",
            snippet: None,
        },
    ),
    (
        "io",
        CatItem {
            label: "Network",
            kind: 9,
            detail: "HTTP client",
            snippet: None,
        },
    ),
    (
        "Console",
        CatItem {
            label: "print",
            kind: 2,
            detail: "Console.print(…values)",
            snippet: None,
        },
    ),
    (
        "Console",
        CatItem {
            label: "input",
            kind: 2,
            detail: "Console.input(prompt?) → string",
            snippet: None,
        },
    ),
    (
        "Network",
        CatItem {
            label: "http",
            kind: 9,
            detail: "System.io.Network.http",
            snippet: None,
        },
    ),
    (
        "http",
        CatItem {
            label: "fetch",
            kind: 2,
            detail: "http.fetch(url, options?) — host builds only",
            snippet: None,
        },
    ),
    (
        "process",
        CatItem {
            label: "exit",
            kind: 2,
            detail: "process.exit(code?)",
            snippet: None,
        },
    ),
    (
        "process",
        CatItem {
            label: "args",
            kind: 10,
            detail: "process.args → string[]",
            snippet: None,
        },
    ),
    (
        "process",
        CatItem {
            label: "Environment",
            kind: 9,
            detail: "process.Environment",
            snippet: None,
        },
    ),
    (
        "Environment",
        CatItem {
            label: "has",
            kind: 2,
            detail: "Environment.has(name) → boolean",
            snippet: None,
        },
    ),
    (
        "Environment",
        CatItem {
            label: "all",
            kind: 2,
            detail: "Environment.all() → object",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "Stack",
            kind: 7,
            detail: "import System.utils.Collections.Stack",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "Queue",
            kind: 7,
            detail: "import System.utils.Collections.Queue",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "HashMap",
            kind: 7,
            detail: "import System.utils.Collections.HashMap",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "LinkedList",
            kind: 7,
            detail: "import System.utils.Collections.LinkedList",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "List",
            kind: 7,
            detail: "import System.utils.Collections.List",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "PriorityQueue",
            kind: 7,
            detail: "import System.utils.Collections.PriorityQueue",
            snippet: None,
        },
    ),
    (
        "Collections",
        CatItem {
            label: "Trie",
            kind: 7,
            detail: "import System.utils.Collections.Trie",
            snippet: None,
        },
    ),
    (
        "JSON",
        CatItem {
            label: "parse",
            kind: 2,
            detail: "parse(text)",
            snippet: None,
        },
    ),
    (
        "JSON",
        CatItem {
            label: "toJSON",
            kind: 2,
            detail: "toJSON(value, indent?)",
            snippet: None,
        },
    ),
];

/// Prefixes that should prefer type suggestions.
pub static TYPE_KEYWORDS: &[&str] = &[
    "integer",
    "int",
    "float",
    "string",
    "boolean",
    "any",
    "void",
    "var",
    "Promise",
    "Lock",
    "ThreadHandle",
];
