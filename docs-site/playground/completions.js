/* Completion catalog for the X playground editor.
   Each entry: { text, displayText?, type, detail?, snippet? }
   type: keyword | type | builtin | class | method | property | namespace | snippet
*/

"use strict";

window.X_COMPLETIONS = {
  /* Primitive / declaration types — offered in type positions. */
  types: [
    { text: "integer", type: "type", detail: "whole number" },
    { text: "int", type: "type", detail: "alias for integer" },
    { text: "float", type: "type", detail: "decimal number" },
    { text: "string", type: "type", detail: "text" },
    { text: "boolean", type: "type", detail: "true / false" },
    { text: "any", type: "type", detail: "any value" },
    { text: "void", type: "type", detail: "no return value" },
    { text: "var", type: "type", detail: "inferred variable" },
    { text: "Promise<T>", type: "type", detail: "async call result type" },
    { text: "Lock", type: "type", detail: "System.concurrent.Lock handle" },
    { text: "ThreadHandle", type: "type", detail: "running thread handle" }
  ],

  keywords: [
    { text: "abstract", type: "keyword", detail: "abstract class member" },
    { text: "as", type: "keyword", detail: "import alias" },
    { text: "async", type: "keyword", detail: "async function" },
    { text: "await", type: "keyword", detail: "wait for async result" },
    { text: "break", type: "keyword", detail: "exit loop / switch" },
    { text: "case", type: "keyword", detail: "switch branch" },
    { text: "catch", type: "keyword", detail: "handle exception" },
    { text: "class", type: "keyword", detail: "declare a class" },
    { text: "const", type: "keyword", detail: "immutable binding" },
    { text: "continue", type: "keyword", detail: "next loop iteration" },
    { text: "default", type: "keyword", detail: "switch default" },
    { text: "do", type: "keyword", detail: "do…while loop" },
    { text: "else", type: "keyword", detail: "alternate branch" },
    { text: "enum", type: "keyword", detail: "enumerate values" },
    { text: "export", type: "keyword", detail: "export declaration" },
    { text: "extends", type: "keyword", detail: "inherit a class" },
    { text: "finally", type: "keyword", detail: "always run block" },
    { text: "for", type: "keyword", detail: "for loop" },
    { text: "function", type: "keyword", detail: "declare a function" },
    { text: "if", type: "keyword", detail: "conditional" },
    { text: "import", type: "keyword", detail: "import a module" },
    { text: "implements", type: "keyword", detail: "implement interfaces" },
    { text: "in", type: "keyword", detail: "for-in / membership" },
    { text: "interface", type: "keyword", detail: "declare an interface" },
    { text: "let", type: "keyword", detail: "mutable binding" },
    { text: "match", type: "keyword", detail: "pattern match" },
    { text: "namespace", type: "keyword", detail: "namespace block" },
    { text: "new", type: "keyword", detail: "construct instance" },
    { text: "of", type: "keyword", detail: "for-of loop" },
    { text: "override", type: "keyword", detail: "override method" },
    { text: "private", type: "keyword", detail: "private access" },
    { text: "protected", type: "keyword", detail: "protected access" },
    { text: "public", type: "keyword", detail: "public access" },
    { text: "return", type: "keyword", detail: "return from function" },
    { text: "static", type: "keyword", detail: "static member" },
    { text: "super", type: "keyword", detail: "parent constructor / method" },
    { text: "switch", type: "keyword", detail: "switch statement" },
    { text: "this", type: "keyword", detail: "current instance" },
    { text: "throw", type: "keyword", detail: "raise exception" },
    { text: "try", type: "keyword", detail: "try block" },
    { text: "virtual", type: "keyword", detail: "virtual method" },
    { text: "while", type: "keyword", detail: "while loop" },
    { text: "with", type: "keyword", detail: "with statement" },
    { text: "null", type: "keyword", detail: "null value" },
    { text: "true", type: "keyword", detail: "boolean true" },
    { text: "false", type: "keyword", detail: "boolean false" }
  ],

  builtins: [
    { text: "print", type: "builtin", detail: "print(…values)", snippet: "print($1)$0" },
    { text: "println", type: "builtin", detail: "print with newline" },
    { text: "typeOf", type: "builtin", detail: "typeOf(value) → string" },
    { text: "parseFloat", type: "builtin", detail: "parseFloat(text) → float" },
    { text: "parseInt", type: "builtin", detail: "parseInt(text, radix?) → integer" },
    { text: "length", type: "property", detail: "array / string length" },
    { text: "sleep", type: "builtin", detail: "sleep(ms) → Promise" },
    { text: "Math", type: "namespace", detail: "System.utils.Math — auto-imports on accept", importPath: "System.utils.Math" },
    { text: "System", type: "namespace", detail: "standard library root" }
  ],

  /* Classes / constructors you can `new`. */
  classes: [
    { text: "List", type: "class", detail: "dynamic array", snippet: "new List()" },
    { text: "LinkedList", type: "class", detail: "linked list", snippet: "new LinkedList()" },
    { text: "HashMap", type: "class", detail: "key → value map", snippet: "new HashMap()" },
    { text: "LinkedHashMap", type: "class", detail: "ordered map", snippet: "new LinkedHashMap()" },
    { text: "TreeMap", type: "class", detail: "sorted map", snippet: "new TreeMap()" },
    { text: "Set", type: "class", detail: "unique values", snippet: "new Set()" },
    { text: "TreeSet", type: "class", detail: "sorted set", snippet: "new TreeSet()" },
    { text: "Stack", type: "class", detail: "LIFO stack", snippet: "new Stack()" },
    { text: "Queue", type: "class", detail: "FIFO queue", snippet: "new Queue()" },
    { text: "PriorityQueue", type: "class", detail: "priority queue", snippet: "new PriorityQueue()" },
    { text: "LinkedList", type: "class", detail: "linked list", snippet: "new LinkedList()" },
    { text: "Trie", type: "class", detail: "prefix tree", snippet: "new Trie()" },
    { text: "LRUCache", type: "class", detail: "LRU cache", snippet: "new LRUCache()" },
    { text: "Exception", type: "class", detail: "base exception", snippet: "new Exception(\"message\")" },
    { text: "IOException", type: "class", detail: "I/O exception", snippet: "new IOException(\"message\")" }
  ],

  snippets: [
    {
      text: "function",
      type: "snippet",
      detail: "function name(args) { … }",
      snippet: "function $1($2) {\n    $0\n}"
    },
    {
      text: "void function",
      type: "snippet",
      detail: "void function name(args) { … }",
      snippet: "void function $1($2) {\n    $0\n}"
    },
    {
      text: "class",
      type: "snippet",
      detail: "class Name { … }",
      snippet: "class $1 {\n    $0\n}"
    },
    {
      text: "interface",
      type: "snippet",
      detail: "interface Name { … }",
      snippet: "interface $1 {\n    $0\n}"
    },
    {
      text: "for",
      type: "snippet",
      detail: "for (let i = 0; …)",
      snippet: "for (let $1 = 0; $1 < $2; $1 = $1 + 1) {\n    $0\n}"
    },
    {
      text: "for-in",
      type: "snippet",
      detail: "for (item of items)",
      snippet: "for (let $1 of $2) {\n    $0\n}"
    },
    {
      text: "while",
      type: "snippet",
      detail: "while (cond) { … }",
      snippet: "while ($1) {\n    $0\n}"
    },
    {
      text: "if",
      type: "snippet",
      detail: "if (cond) { … }",
      snippet: "if ($1) {\n    $0\n}"
    },
    {
      text: "try",
      type: "snippet",
      detail: "try / catch / finally",
      snippet: "try {\n    $1\n} catch ($2) {\n    $0\n}"
    }
  ],

  /* After a `.` — members by receiver (matched loosely on the token name). */
  members: {
    "*": [
      { text: "length", type: "property", detail: "size of array/string" },
      { text: "size", type: "method", detail: "collection size()" },
      { text: "toString", type: "method", detail: "stringify value" },
      { text: "message", type: "property", detail: "exception message" },
      { text: "name", type: "property", detail: "type / exception name" }
    ],
    Lock: [
      { text: "lock", type: "method", detail: "lock() — block until held" },
      { text: "tryLock", type: "method", detail: "tryLock() / tryLock(ms)" },
      { text: "unlock", type: "method", detail: "unlock() — release once" },
      { text: "isLocked", type: "method", detail: "isLocked() → boolean" }
    ],
    ThreadHandle: [
      { text: "join", type: "method", detail: "join(timeoutSeconds?)" },
      { text: "isAlive", type: "method", detail: "isAlive() → boolean" }
    ],
    concurrent: [
      { text: "Lock", type: "class", detail: "re-entrant mutex", snippet: "System.concurrent.Lock()" },
      { text: "Thread", type: "namespace", detail: "System.concurrent.Thread" },
      { text: "Async", type: "namespace", detail: "System.concurrent.Async" }
    ],
    Async: [
      { text: "delay", type: "method", detail: "delay(ms, result?) → Promise" },
      { text: "all", type: "method", detail: "all(operations) → Promise" },
      { text: "race", type: "method", detail: "race(operations) → Promise" },
      { text: "allSettled", type: "method", detail: "allSettled(operations) → Promise" },
      { text: "any", type: "method", detail: "any(operations) → Promise" },
      { text: "run", type: "method", detail: "run(fn)" }
    ],
    Thread: [
      { text: "start", type: "method", detail: "start(fn, args?)" }
    ],
    List: [
      { text: "add", type: "method", detail: "add(...)" },
      { text: "addFirst", type: "method", detail: "addFirst(...)" },
      { text: "addLast", type: "method", detail: "addLast(...)" },
      { text: "clear", type: "method", detail: "clear()" },
      { text: "concat", type: "method", detail: "concat(...)" },
      { text: "contains", type: "method", detail: "contains(...)" },
      { text: "every", type: "method", detail: "every(...)" },
      { text: "filter", type: "method", detail: "filter(...)" },
      { text: "find", type: "method", detail: "find(...)" },
      { text: "first", type: "method", detail: "first(...)" },
      { text: "forEach", type: "method", detail: "forEach(...)" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "getFirst", type: "method", detail: "getFirst()" },
      { text: "getLast", type: "method", detail: "getLast()" },
      { text: "groupBy", type: "method", detail: "groupBy(...)" },
      { text: "indexOf", type: "method", detail: "indexOf(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "join", type: "method", detail: "join(...)" },
      { text: "last", type: "method", detail: "last(...)" },
      { text: "map", type: "method", detail: "map(...)" },
      { text: "partition", type: "method", detail: "partition(...)" },
      { text: "pop", type: "method", detail: "pop()" },
      { text: "push", type: "method", detail: "push(...)" },
      { text: "reduce", type: "method", detail: "reduce(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "removeFirst", type: "method", detail: "removeFirst()" },
      { text: "removeLast", type: "method", detail: "removeLast()" },
      { text: "reverse", type: "method", detail: "reverse()" },
      { text: "size", type: "method", detail: "size()" },
      { text: "slice", type: "method", detail: "slice(...)" },
      { text: "some", type: "method", detail: "some(...)" },
      { text: "sort", type: "method", detail: "sort(...)" },
      { text: "toArray", type: "method", detail: "toArray()" }
    ],
    LinkedList: [
      { text: "add", type: "method", detail: "add(...)" },
      { text: "addFirst", type: "method", detail: "addFirst(...)" },
      { text: "addLast", type: "method", detail: "addLast(...)" },
      { text: "clear", type: "method", detail: "clear()" },
      { text: "concat", type: "method", detail: "concat(...)" },
      { text: "contains", type: "method", detail: "contains(...)" },
      { text: "every", type: "method", detail: "every(...)" },
      { text: "filter", type: "method", detail: "filter(...)" },
      { text: "find", type: "method", detail: "find(...)" },
      { text: "first", type: "method", detail: "first(...)" },
      { text: "forEach", type: "method", detail: "forEach(...)" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "getFirst", type: "method", detail: "getFirst()" },
      { text: "getLast", type: "method", detail: "getLast()" },
      { text: "groupBy", type: "method", detail: "groupBy(...)" },
      { text: "indexOf", type: "method", detail: "indexOf(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "join", type: "method", detail: "join(...)" },
      { text: "last", type: "method", detail: "last(...)" },
      { text: "map", type: "method", detail: "map(...)" },
      { text: "partition", type: "method", detail: "partition(...)" },
      { text: "pop", type: "method", detail: "pop()" },
      { text: "push", type: "method", detail: "push(...)" },
      { text: "reduce", type: "method", detail: "reduce(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "removeFirst", type: "method", detail: "removeFirst()" },
      { text: "removeLast", type: "method", detail: "removeLast()" },
      { text: "reverse", type: "method", detail: "reverse()" },
      { text: "size", type: "method", detail: "size()" },
      { text: "slice", type: "method", detail: "slice(...)" },
      { text: "some", type: "method", detail: "some(...)" },
      { text: "sort", type: "method", detail: "sort(...)" },
      { text: "toArray", type: "method", detail: "toArray()" }
    ],
    HashMap: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "computeIfAbsent", type: "method", detail: "computeIfAbsent(...)" },
      { text: "computeIfPresent", type: "method", detail: "computeIfPresent(...)" },
      { text: "entries", type: "method", detail: "entries()" },
      { text: "filter", type: "method", detail: "filter(...)" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "getOrDefault", type: "method", detail: "getOrDefault(...)" },
      { text: "has", type: "method", detail: "has(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "keys", type: "method", detail: "keys()" },
      { text: "map", type: "method", detail: "map(...)" },
      { text: "merge", type: "method", detail: "merge(...)" },
      { text: "putAll", type: "method", detail: "putAll(...)" },
      { text: "reduce", type: "method", detail: "reduce(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "set", type: "method", detail: "set(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "values", type: "method", detail: "values()" }
    ],
    Set: [
      { text: "add", type: "method", detail: "add(...)" },
      { text: "clear", type: "method", detail: "clear()" },
      { text: "difference", type: "method", detail: "difference(...)" },
      { text: "has", type: "method", detail: "has(...)" },
      { text: "intersection", type: "method", detail: "intersection(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toArray", type: "method", detail: "toArray()" },
      { text: "union", type: "method", detail: "union(...)" }
    ],
    Stack: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "peek", type: "method", detail: "peek()" },
      { text: "pop", type: "method", detail: "pop()" },
      { text: "push", type: "method", detail: "push(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toArray", type: "method", detail: "toArray()" }
    ],
    Queue: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "dequeue", type: "method", detail: "dequeue()" },
      { text: "enqueue", type: "method", detail: "enqueue(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "peek", type: "method", detail: "peek()" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toArray", type: "method", detail: "toArray()" }
    ],
    PriorityQueue: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "dequeue", type: "method", detail: "dequeue()" },
      { text: "enqueue", type: "method", detail: "enqueue(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "peek", type: "method", detail: "peek()" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toArray", type: "method", detail: "toArray()" }
    ],
    Trie: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "getAllWords", type: "method", detail: "getAllWords()" },
      { text: "getWordsWithPrefix", type: "method", detail: "getWordsWithPrefix(...)" },
      { text: "insert", type: "method", detail: "insert(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "search", type: "method", detail: "search(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "startsWith", type: "method", detail: "startsWith(...)" }
    ],
    TreeMap: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "containsKey", type: "method", detail: "containsKey(...)" },
      { text: "firstKey", type: "method", detail: "firstKey()" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "items", type: "method", detail: "items()" },
      { text: "iterator", type: "method", detail: "iterator()" },
      { text: "keysInOrder", type: "method", detail: "keysInOrder()" },
      { text: "lastKey", type: "method", detail: "lastKey()" },
      { text: "put", type: "method", detail: "put(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toJSON", type: "method", detail: "toJSON()" },
      { text: "valuesInOrder", type: "method", detail: "valuesInOrder()" }
    ],
    TreeSet: [
      { text: "add", type: "method", detail: "add(...)" },
      { text: "clear", type: "method", detail: "clear()" },
      { text: "contains", type: "method", detail: "contains(...)" },
      { text: "first", type: "method", detail: "first(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "iterator", type: "method", detail: "iterator()" },
      { text: "last", type: "method", detail: "last(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toArray", type: "method", detail: "toArray()" },
      { text: "toJSON", type: "method", detail: "toJSON()" }
    ],
    LinkedHashMap: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "containsKey", type: "method", detail: "containsKey(...)" },
      { text: "entries", type: "method", detail: "entries()" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "iterator", type: "method", detail: "iterator()" },
      { text: "keys", type: "method", detail: "keys()" },
      { text: "put", type: "method", detail: "put(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toJSON", type: "method", detail: "toJSON()" },
      { text: "values", type: "method", detail: "values()" }
    ],
    LRUCache: [
      { text: "capacity", type: "method", detail: "capacity()" },
      { text: "clear", type: "method", detail: "clear()" },
      { text: "containsKey", type: "method", detail: "containsKey(...)" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "iterator", type: "method", detail: "iterator()" },
      { text: "keysInOrder", type: "method", detail: "keysInOrder()" },
      { text: "put", type: "method", detail: "put(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toJSON", type: "method", detail: "toJSON()" }
    ],
    ThreadSafeMap: [
      { text: "clear", type: "method", detail: "clear()" },
      { text: "containsKey", type: "method", detail: "containsKey(...)" },
      { text: "entries", type: "method", detail: "entries()" },
      { text: "get", type: "method", detail: "get(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "iterator", type: "method", detail: "iterator()" },
      { text: "put", type: "method", detail: "put(...)" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toJSON", type: "method", detail: "toJSON()" }
    ],
    ThreadSafeSet: [
      { text: "add", type: "method", detail: "add(...)" },
      { text: "clear", type: "method", detail: "clear()" },
      { text: "contains", type: "method", detail: "contains(...)" },
      { text: "isEmpty", type: "method", detail: "isEmpty()" },
      { text: "iterator", type: "method", detail: "iterator()" },
      { text: "remove", type: "method", detail: "remove(...)" },
      { text: "size", type: "method", detail: "size()" },
      { text: "toArray", type: "method", detail: "toArray()" },
      { text: "toJSON", type: "method", detail: "toJSON()" }
    ],
    Math: [
      { text: "pi", type: "property", detail: "π constant" },
      { text: "e", type: "property", detail: "Euler's number" },
      { text: "tau", type: "property", detail: "τ = 2π" },
      { text: "inf", type: "property", detail: "positive infinity" },
      { text: "nan", type: "property", detail: "not-a-number" },
      { text: "Infinity", type: "property", detail: "positive infinity (JS-style alias)" },
      { text: "NaN", type: "property", detail: "not-a-number (JS-style alias)" },
      { text: "abs", type: "method", detail: "abs(x)" },
      { text: "sin", type: "method", detail: "sin(x)" },
      { text: "cos", type: "method", detail: "cos(x)" },
      { text: "tan", type: "method", detail: "tan(x)" },
      { text: "asin", type: "method", detail: "asin(x)" },
      { text: "acos", type: "method", detail: "acos(x)" },
      { text: "atan", type: "method", detail: "atan(x)" },
      { text: "atan2", type: "method", detail: "atan2(y, x)" },
      { text: "sinh", type: "method", detail: "sinh(x)" },
      { text: "cosh", type: "method", detail: "cosh(x)" },
      { text: "tanh", type: "method", detail: "tanh(x)" },
      { text: "exp", type: "method", detail: "exp(x)" },
      { text: "log", type: "method", detail: "log(x)" },
      { text: "log2", type: "method", detail: "log2(x)" },
      { text: "log10", type: "method", detail: "log10(x)" },
      { text: "sqrt", type: "method", detail: "sqrt(x)" },
      { text: "cbrt", type: "method", detail: "cbrt(x)" },
      { text: "pow", type: "method", detail: "pow(base, exp)" },
      { text: "hypot", type: "method", detail: "hypot(a, b, …)" },
      { text: "floor", type: "method", detail: "floor(x)" },
      { text: "ceil", type: "method", detail: "ceil(x)" },
      { text: "round", type: "method", detail: "round(x)" },
      { text: "trunc", type: "method", detail: "trunc(x)" },
      { text: "sign", type: "method", detail: "sign(x)" },
      { text: "min", type: "method", detail: "min(a, b, …)" },
      { text: "max", type: "method", detail: "max(a, b, …)" },
      { text: "random", type: "method", detail: "random()" },
      { text: "randomInt", type: "method", detail: "randomInt(max)" },
      { text: "degrees", type: "method", detail: "degrees(radians)" },
      { text: "radians", type: "method", detail: "radians(degrees)" },
      { text: "isclose", type: "method", detail: "isclose(a, b, relTol?, absTol?)" },
      { text: "factorial", type: "method", detail: "factorial(n)" },
      { text: "gcd", type: "method", detail: "gcd(a, b)" },
      { text: "lcm", type: "method", detail: "lcm(a, b)" },
      { text: "perm", type: "method", detail: "perm(n, k)" },
      { text: "comb", type: "method", detail: "comb(n, k)" }
    ],
    string: [
      { text: "length", type: "property", detail: "character count" },
      { text: "toString", type: "method", detail: "toString() → string" },
      { text: "valueOf", type: "method", detail: "valueOf() → string" },
      { text: "toUpperCase", type: "method", detail: "toUpperCase()" },
      { text: "toLowerCase", type: "method", detail: "toLowerCase()" },
      { text: "trim", type: "method", detail: "trim()" },
      { text: "strip", type: "method", detail: "strip() — alias of trim()" },
      { text: "stripLeading", type: "method", detail: "stripLeading()" },
      { text: "stripTrailing", type: "method", detail: "stripTrailing()" },
      { text: "isEmpty", type: "method", detail: "isEmpty() → boolean" },
      { text: "isBlank", type: "method", detail: "isBlank() → boolean" },
      { text: "startsWith", type: "method", detail: "startsWith(prefix) → boolean" },
      { text: "endsWith", type: "method", detail: "endsWith(suffix) → boolean" },
      { text: "contains", type: "method", detail: "contains(text) → boolean" },
      { text: "includes", type: "method", detail: "includes(text) → boolean" },
      { text: "indexOf", type: "method", detail: "indexOf(text) → integer" },
      { text: "lastIndexOf", type: "method", detail: "lastIndexOf(text, from?) → integer" },
      { text: "replace", type: "method", detail: "replace(from, to)" },
      { text: "replaceAll", type: "method", detail: "replaceAll(from, to)" },
      { text: "split", type: "method", detail: "split(separator?) → string[]" },
      { text: "charAt", type: "method", detail: "charAt(index) → string" },
      { text: "codePointAt", type: "method", detail: "codePointAt(index) → integer" },
      { text: "substring", type: "method", detail: "substring(start, end?)" },
      { text: "slice", type: "method", detail: "slice(start?, end?)" },
      { text: "repeat", type: "method", detail: "repeat(count)" },
      { text: "padStart", type: "method", detail: "padStart(length, fill?)" },
      { text: "padEnd", type: "method", detail: "padEnd(length, fill?)" },
      { text: "toCharArray", type: "method", detail: "toCharArray() → string[]" },
      { text: "chars", type: "method", detail: "chars() → string[]" },
      { text: "codePoints", type: "method", detail: "codePoints() → integer[]" },
      { text: "lines", type: "method", detail: "lines() → string[]" },
      { text: "indent", type: "method", detail: "indent(spaces)" }
    ],
    System: [
      { text: "io", type: "namespace", detail: "System.io" },
      { text: "utils", type: "namespace", detail: "System.utils" },
      { text: "process", type: "namespace", detail: "System.process" },
      { text: "concurrent", type: "namespace", detail: "System.concurrent" },
      { text: "Throwable", type: "class", detail: "base throwable" },
      { text: "Exception", type: "class", detail: "Exception" },
      { text: "IOException", type: "class", detail: "IOException" }
    ],
    utils: [
      { text: "Math", type: "namespace", detail: "import System.utils.Math" },
      { text: "JSON", type: "namespace", detail: "import System.utils.JSON" },
      { text: "Collections", type: "namespace", detail: "collections root" }
    ],
    io: [
      { text: "Console", type: "namespace", detail: "console helpers" },
      { text: "Network", type: "namespace", detail: "HTTP client" }
    ],
    Console: [
      { text: "print", type: "method", detail: "Console.print(…values)" },
      { text: "input", type: "method", detail: "Console.input(prompt?) → string" }
    ],
    Network: [
      { text: "http", type: "namespace", detail: "System.io.Network.http" }
    ],
    http: [
      { text: "fetch", type: "method", detail: "http.fetch(url, options?) — host builds only" }
    ],
    process: [
      { text: "exit", type: "method", detail: "process.exit(code?)" },
      { text: "args", type: "property", detail: "process.args → string[]" },
      { text: "Environment", type: "namespace", detail: "process.Environment" }
    ],
    Environment: [
      { text: "has", type: "method", detail: "Environment.has(name) → boolean" },
      { text: "all", type: "method", detail: "Environment.all() → object" }
    ],
    Collections: [
      { text: "Stack", type: "class", detail: "import System.utils.Collections.Stack" },
      { text: "Queue", type: "class", detail: "import System.utils.Collections.Queue" },
      { text: "HashMap", type: "class", detail: "import System.utils.Collections.HashMap" },
      { text: "LinkedList", type: "class", detail: "import System.utils.Collections.LinkedList" },
      { text: "List", type: "class", detail: "import System.utils.Collections.List" },
      { text: "PriorityQueue", type: "class", detail: "import System.utils.Collections.PriorityQueue" },
      { text: "Trie", type: "class", detail: "import System.utils.Collections.Trie" }
    ],
    JSON: [
      { text: "parse", type: "method", detail: "parse(text)" },
      { text: "toJSON", type: "method", detail: "toJSON(value, indent?)" }
    ]
  },

  /* Tokens that should prefer type suggestions when typed as a prefix. */
  typeKeywords: ["integer", "int", "float", "string", "boolean", "any", "void", "var", "Promise", "Lock", "ThreadHandle"]
};
