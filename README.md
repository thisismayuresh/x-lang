# X Language project

This project is a Rust implementation of **X Language Specification Draft
0.1**. The lexer, parser, compiler, bytecode VM, and formatter live in
`src/` (crate `x-lang`); the browser playground runs the same code compiled
to WebAssembly. It is a working language prototype and learning project, not
as a production compiler. The former Python package (`pyproject.toml`,
`xlang/`) has been removed — there is nothing to `pip install`.

The documentation site is published at
<https://thisismayuresh.github.io/x-lang/>, including the
**[browser playground](https://thisismayuresh.github.io/x-lang/playground.html)**
— it runs this repository's Rust compiler and VM compiled to WebAssembly, so
you can try X without installing anything.

## Setup

The implementation is pure Rust (edition 2024, zero external crates):

```sh
cargo build --release
cargo test --release
```

The `xrs` CLI binary (`src/main.rs`) runs X programs from the terminal.
The repo also ships an `./x` launcher at the root that rebuilds
`target/release/xrs` when `src/` is newer and then forwards its arguments:

```sh
./x path/to/main.x [arguments...]   # or: cargo run --release -- path/to/main.x
./x init myapp                      # scaffold a self-contained X project
./x run path/to/main.x a b          # explicit `run`; args land in `args[]`
./x check path/to/main.x            # lex + parse only
./x format path/to/main.x           # rewrite in place with canonical style
./x version
./x help
```

To use the bare `x` name, put the repo on your `PATH`
(`PATH=$PWD:$PATH`) or alias it (`alias x=$PWD/x`). Running `x file.x` is
shorthand for `x run file.x`. The process exit code comes from an integer
`main` returns (0 when `main` is void); errors print rustc-style
(`error[kind]: message` + ` --> file:line:column`) on stderr and exit 1.

The command reference below is the full intended CLI surface; `lint`,
`build`, and `compile` are **not yet implemented** in the Rust `xrs`
binary — those still describe the reference Python CLI (removed in 0.2.0)
and the roadmap. `--watch` works for `run`, `check`, and `format`, and
`x repl` is interactive. The configuration surface is implemented:
`x.toml` discovery, `--config <path>`, `--no-config`, and `[scripts]`
(see Project configuration below).

## Command-line interface

```sh
x run path/to/main.x [arguments...]
x path/to/main.x [arguments...]
x init [name]
x check path/to/main.x
x lint path/to/main.x
x build path/to/main.x
x format path/to/main.x
x compile path/to/main.x --target typescript --out dist/main.ts
x --watch format path/to/main.x
x -watch path/to/main.x
x --config path/to/x.toml --feature async=off check path/to/main.x
x run --profile development path/to/main.x -- --verbose "value with spaces"
x start
x start -- extra script arguments
x repl
x version
x help
```

- `run` executes an X source file and supplies remaining command-line values
  through the `string[] args` parameter to `main`.
- `init [name]` scaffolds a self-contained project in `./<name>/`: a named
  `x.<name>.toml` config, a starter entry file (`main.x`), an executable `x`
  launcher, a bundled copy of the `xrs` runtime, `README.md`, and a
  `.gitignore` for the binary. `x` is the project-local launcher; `xrs` is
  the interpreter binary it executes. The launcher prefers the bundled copy
  and falls back to an `xrs` on `PATH`. On a terminal it asks for the
  project name,
  entry file, strict typing, type checker, and whether to bundle the runtime;
  `--yes` accepts the defaults. `--directory`, `--entry`, `--name`,
  `--strict`/`--no-strict`, `--no-type-checker`, `--no-binary`, `--here`,
  `--force`, and `-y` make it scriptable. A non-empty target is refused
  unless `--force` is given. Run the result with `cd <name> && ./x run main.x`.
- Running `x file.x` is shorthand for `x run file.x`.
- The entry file may have any name; `main.x` is only the CLI/playground
  default. A zero- or one-argument `main` is auto-invoked when present;
  top-level statements run without one, and other function names are not
  auto-invoked.
- `check` lexes and parses the entry file and its imports.
- `lint` runs the `undeclared-variables` rule over the same loaded program:
  a name that resolves to no local, parameter, declaration, import, builtin,
  or enabled feature global is reported as a `lint error` (line and column
  included), and the command exits 1; a clean file prints
  `no lint issues` and exits 0. Runtime-provided names — `input` while
  `command_input` is on, the `[imports].default` aliases, builtins like
  `print` and `range`, exception classes, and the bindings introduced by
  `catch`, destructuring declarations, match patterns, and nested enums —
  all resolve, so the rule matches what `x run` would accept. Ordinary type
  errors belong to `check` and are not re-reported here. The rule can be
  switched off per project in the `[lint]` table of `x.toml` (see below).
- `check`, `build`, and `run` report all recoverable lexical and syntax errors
  found in the loaded source files before execution. A malformed construct can
  limit recovery, so errors after it may not be discoverable in that pass.
- `build` currently performs the same validation; it does not emit a native
  executable.
- `compile` type-checks the program like `check`, then emits a TypeScript
  translation of the entry file and its imports. It runs after type-checking
  succeeds, so type errors abort compilation before any output is written. The
  target language defaults to `typescript` (currently the only supported
  target); the output path defaults to the source file's name with a `.ts`
  extension. Both can be overridden with `--target`/`--out` flags or the
  `[compile]` table in `x.toml` (see below). Missing output directories are
  created automatically.
- `format` rewrites the source file in place with canonical formatting
  (implemented by `src/formatter.rs`, a port of the reference formatter):
  two-space indentation, normalized
  spacing around operators and commas, `if`/`else` and `try`/`catch` kept on
  one line, one statement per line, comments and string literals preserved
  verbatim, and at most one blank line between statements. Object literals
  that do not fit in 80 columns are broken one `key: value` field per line
  with a trailing comma; match-arm patterns are never broken. Formatting is
  idempotent; a file that is already formatted is left untouched. Files with
  syntax errors are diagnosed instead of rewritten.
- `-w`/`--watch` (also spelled `-watch`) runs the command once and re-runs it
  whenever the entry file, one of its imported files, or `x.toml` changes;
  press Ctrl+C to stop. Errors keep the watcher alive, so saving a fix
  triggers the next run. In the Rust binary watch mode works with `run`,
  `check`, and `format`, and must appear before the source file. Combined
  with `format` (`x --watch format file.x`), the file is automatically
  reformatted every time you save it while typing.
- `x repl` starts an interactive session. Declarations keep their state
  between entries, a trailing expression prints its value, and an entry
  continues onto the next line while brackets are open. `.help`, `.exit`,
  `.suggest <prefix>`, `exit(code)`/`quit(code)`, and Ctrl-D work; on a
  terminal, Tab completes names and Up/Down recall history. Each entry is
  parsed and type-checked together with the earlier entries, using the same
  `[features]` gates as `run` (pass `--no-config` or feature flags before
  `repl` to change them).
- Commands listed in the `[scripts]` table of `x.toml` run with `x <name>`,
  similar to `pnpm start` and package.json scripts.
- The process exit code is taken from an integer returned by `main`; a `void`
  or inferred-void `main` returns success. `System.process.exit(code)` stops
  immediately with that status from anywhere — in the REPL, `exit(code)` and
  `quit(code)` do the same. Inside a thread the exit takes effect when the
  thread handle is joined.

## Project configuration

The CLI discovers `x.toml` in the current directory by default, falling back
to the source file's directory when the current directory has none. A named
project config written by `x init`, `x.<project>.toml`, is also discovered
when no `x.toml` is present (`x.toml` always wins; `x.test.toml` is never
treated as a project config). Pass
`--config path/to/file.toml` to select another file, or `--no-config` to
disable discovery. Command-line `--feature NAME=on|off` settings override
feature values in TOML. The supported features are `access_modifiers`,
`array_push`, `arrow_functions`, `async`, `bulk_export`, `classes`,
`collections`, `command_input`, `concurrency_primitives`, `decorators`,
`destructuring`, `enhanced_input`, `enums`, `equality`, `exceptions`,
`filesystem`, `generics`, `interfaces`, `loops`, `math_library`,
`namespaces`, `network`, `object_literals`, `pattern_matching`, `records`,
`spread`, `static_methods`, `switch`, `threads`, `type_checker`, and
`unions`. They all default to enabled. The experimental `url_imports`,
`package_manager`, and `strict_typing` features are also supported but
default to disabled. `primitive_aliases` is also off by default; enabling it
makes built-in type spellings case-insensitive (`String` → `string`).

### Turning language features on and off

Feature flags are a core part of the language: every optional syntax and
standard-library area is gated by a boolean in `[features]`, so a project can
restrict itself to exactly the subset it needs. Disabling a feature makes its
syntax a **compile-time** diagnostic, reported before any statement executes.

```toml
[features]
classes = false
pattern_matching = false
primitive_aliases = true
```

Resolution runs in three layers, later ones winning:

1. **Interpreter defaults**: most features are on; the experimental
   `url_imports`, `package_manager` and `strict_typing` are off, as is
   `primitive_aliases`.
2. **`[features]` in `x.toml`**, discovered upward from the working directory
   (or the source file's directory), overrides those defaults.
3. **`--feature NAME=on|off`** on the command line overrides TOML. Repeat the
   flag for several features; it applies to `run`, `check`, `build`, `repl`,
   and `format`.

Values must be TOML booleans (`true` / `false`). An unknown feature name
fails with the list of supported features, and a program that uses a disabled
feature is stopped with a diagnostic naming the feature:

```text
error: Language feature 'classes' is disabled in x.toml
 --> main.x:1:1
  |
1 | class Point {
  | ^^^^^ Language feature 'classes' is disabled in x.toml
```

`--no-config` ignores `x.toml` entirely (defaults only) and
`--config path/to/file.toml` selects a specific file, so a single project can
keep several feature profiles.

The repository's [x.toml](./x.toml) demonstrates the schema:

```toml
[cli]
default-command = "run"
color = "auto" # auto, always, or never

[features]
classes = true
pattern_matching = false

[run]
args = ["from config", "argument with spaces"]

[run.environment]
APP_MODE = "development"

[run.profiles.test]
args = ["profile-specific argument"]

[run.profiles.test.environment]
APP_MODE = "test"

[scripts]
start = "x run path/to/main.x"
test = "x check path/to/main.x"

[compile]
target = "typescript"
out = "dist/main.ts"

[lint]
undeclared-variables = true
```

`[run].args` are passed to the program first, followed by profile arguments
and then any CLI arguments. Use `--` to mark the end of X CLI options and begin
program arguments. Each TOML array entry remains one argument; spaces are not
split. Environment values from the operating system are overlaid by
`[run].environment`, then by the selected profile. X code can read a value
directly as `System.process.Environment.APP_MODE`; the built-in `System` namespace is
available without an import. `System.process.Environment.has("APP_MODE")` and
`System.process.Environment.all()` are also available. Configured environment values
are scoped to the interpreter and do not modify the parent process.
Run profiles are selected with `--profile NAME`.

`[scripts]` maps script names to shell commands, mirroring the `scripts` table
in package.json. Run one with `x start` (or `x run start`); extra command-line
values are appended to the command after shell quoting, profile arguments are
appended when `--profile` is given, and profile/`.env`/`[run.environment]`
values are exported to the process. The command runs in the project root
(directory of `x.toml`) and its exit status becomes the `x` exit code, so
`x test` propagates a failing status exactly like `pnpm test`. Script names
must be single words that do not collide with the built-in commands
(`run`, `check`, `lint`, `build`, `compile`, `format`, `install`, `repl`).
`--watch` cannot be combined
with scripts because a shell command does not expose the files it depends on.

`[compile]` sets the defaults for the `compile` command. Both keys are
optional strings: `target` selects the output language (currently only
`"typescript"`) and `out` sets the output file path (relative to the current
directory). The `--target` and `--out` command-line flags override these
values; when neither is provided, the target falls back to `"typescript"` and
the output to the source file's name with a `.ts` extension. An unknown
target or an invalid key in `[compile]` is a configuration error reported
before compilation begins.

`[lint]` configures the `x lint` rules. The only rule today is
`undeclared-variables` (default `true`); setting it to `false` makes
`x lint` pass over every file, and an unknown rule name or a non-boolean
value is a configuration error reported before the lint runs, listing the
available rules.

The CLI also loads a project-root `.env` file when running a program. Copy the
safe demo values in [.env.example](./.env.example) to `.env`, then run the
configuration example:

```sh
cp .env.example .env
x run examples/configuration/configured_args.x
```

Read values directly as `System.process.Environment.VARIABLE_NAME`; no import or
`get()` call is needed. `.env` assignments support `KEY=VALUE`, optional
`export`, blank lines, full-line comments, and single- or double-quoted values.
The file is not loaded for `check` or `build`. When the script lives outside
the config root, `x run` also reads a `.env` next to the script, and those
values win over the project-root file; `x repl` loads the same files for the
session. Existing operating-system
variables take precedence over matching `.env` values; TOML run environment
settings and then the selected profile override both. `.env` is ignored by
Git, so keep credentials and machine-specific values there, never in the
tracked example.

An explicit subcommand (`run`, `check`, `build`, or `compile`) always wins.
The `[cli].default-command` setting applies to the shorthand `x file.x` form.
Unknown keys, feature names, types, and profile names fail with an actionable
configuration error.

## Language features implemented

Implemented and currently demonstrated features:

- [x] `.x` source files, `//` comments, and `/* ... */` comments.
- [x] Primitive literals: integers, floating point numbers, strings, booleans,
  `null`/`Null`, and `undefined`/`Undefined`.
- [x] Multiline backtick template literals with `{expression}` interpolation;
  `print` evaluates any number of arguments and separates their string forms
  with spaces.
- [x] `let` variables, `const` constants, inferred and explicit variable types,
  `int` as an alias for `integer` and `number` as an alias for `float`
  (built-in type spellings are case-sensitive;
  the optional `primitive_aliases` feature makes them case-insensitive),
  array literals/indexing, JavaScript-like
  object literals, array/object destructuring declarations and assignments,
  defaults, rest properties, and object spread.
- [x] `delete(target)` removes an object key *and* its value, splices out an
  array element (the array gets shorter), or drops a class-instance field.
  It is declared in Python as `Object.delete`, is available unqualified with
  no import, returns `true`, and reports a target that is not there with the
  same error reading it would raise.
- [x] Array methods — `length`, `add`, `push`, `pop`, `map`, `filter`,
  `reduce`, `forEach`, `find`, `some`, `every`, `indexOf`, `contains`,
  `sort` (natural order or a numeric comparator), `reverse`, `slice`,
  `concat`, `join`, `first`, `last`, `isEmpty`, and `clear` — matching
  the reference's `Array.{name}` builtins: callbacks receive
  `(value, index)` and are offered only the parameters they declare,
  `reduce` takes an optional initial value, `sort` is stable, and the
  error messages are the reference's verbatim.
- [x] Standalone functions, typed parameters, inferred/explicit return types,
  first-class function references, generic declaration/call syntax (with
  type-parameter substitution and inference at call sites, receiver, `new`,
  and member/field access — `List<string>` in a `List<integer>` slot is a
  type error), and overload resolution by argument count and runtime value
  types. Python-backed collection methods are checked too:
  `List<integer>.add("x")` reports `expected 'integer'`, and map
  `set`/`get` check key and value against `HashMap<K, V>` arguments. Generic
  `object<K, V>` annotations validate dictionary key/value types in the
  static checker and at runtime; object literals are checked key by key,
  interface literals must provide every required member, and an unknown
  key names the key, lists the allowed keys, and points at the entry.
- [x] `Function`/`function` callback annotations validate function values.
  `interface` declarations support comma- or semicolon-separated fields and
  method signatures, including nested interface types and typed arrays.
  Interface-typed values are checked structurally: `x check` rejects a value
  whose type lacks a compatible method or fields, and the interpreter applies
  the same conformance rules again at runtime. A method must exist with a
  compatible signature and fields must satisfy their declared types.
- [x] Nested named functions in blocks; their declarations bind functions without
  executing their bodies, and the functions can capture surrounding locals.
- [x] Typed rest parameters (`integer ...values`), array/call-argument spread, and
  object-literal spread.
- [x] Classes, nested classes, namespaces, fields, constructors, overloaded constructors, instance methods,
  static fields and methods, `new`, `this`, single inheritance, and explicit
  parent constructor/method calls through `super`.
- [x] Enforced `public`, `protected`, and `private` instance/static members.
  Unmodified properties and methods are public. `protected` members are
  available within their declaring class and derived classes; `private`
  members are restricted to the declaring class. `final class Name` cannot be
  extended.
- [x] Function, class, constructor, and method decorators. The built-in `@trace`
  decorator logs calls/construction; custom decorators can transform a
  function or class by returning the target they receive. The accepted forms
  and how to write your own are documented in
  [Decorators](#decorators).
- [x] Enums with implicit ordinal values, valid at module, class, function, and
  nested block scope.
- [x] Arithmetic, comparison, equality, logical, assignment, and increment/
  decrement operators.
- [x] Ternary conditional expressions, null-safe optional chaining for member
  access (`?.`), calls (`?.()`), and indexing (`?[index]`), and `??` nullish
  coalescing (`a ?? b` evaluates to `a` unless it is `null`/`undefined`, in
  which case it evaluates to `b`; mixing `??` with `&&`/`||` without
  parentheses is rejected, matching JavaScript).
- [x] `if`/`else`, `while`, `do ... while`, classic `for`, `for ... in`, `for ...
  of`, `break`, `continue`, and end-exclusive `range(start, end, step)`.
  `for (T item of collection)` iterates arrays, strings, `range`, and the
  collection classes (List, Stack, Queue, Set, and HashMap's keys) directly —
  no `.toArray()` needed — and the checker infers the element type
  (`for (Student s of students)` types `s` as `Student`).
- [x] Rust-inspired `match` expressions with wildcard, binding, literal, enum,
  array/object destructuring, alternatives, guards, and rest patterns.
- [x] Arrow functions (`let double = (value) => value * 2;`), `switch`
  statements, record type aliases (`type Point = record { int x; int y; };`),
  string-literal union type aliases (`type SettingsKey = "theme" | "backup";`)
  with value checking, the TypeScript-style colon annotation
  (`let n: integer = 1;`), array `.push(...)`, an `export` prefix on
  declarations (`export type`, `export const`, `export let`, `export function`,
  `export class`, `export enum`), bulk `export { ... };` lists, and typed
  `input()` validation when `enhanced_input` is enabled.
- [x] `try`/`catch`/`finally` and `throw`.
- [x] Automatic statement terminators at line breaks, closing braces, and EOF.
- [x] JavaScript-like `==` coercion for supported primitive values and strict
  `===` type/reference comparison. Enum members compare only within the same
  enum.
- [x] A compact `Object` helper namespace: `keys`, `values`, `entries`, `assign`,
  and `hasOwn`.
- [x] `async` functions and `await` (`Promise` values with `<Pending>`/`<Awaited>`
  display), `Async.delay`/`all`/`race`/`allSettled`/`any`, `for await (...)`,
  serialized `Thread.start`
  worker handles (`join`/`isAlive`), and re-entrant `System.concurrent.Lock`
  handles (`lock`/`tryLock`/`unlock`/`isLocked`).
- [x] Program arguments through `args`, plus the `print`, `range`, and `Exception`
  built-ins, and the `typeOf` runtime type helper.
- [x] Project-relative named imports, grouped imports, wildcard imports,
  import aliases, and calling an imported function from the import itself.
- [x] The `System.io` modules (Console, FileSystem, and the awaitable
  `Network.http` `fetch`), `System.process.Environment`, `System.concurrent`, and
  `System.utils` described below.
- [x] Fully-qualified catch types over importable `System.Throwable...`
  exception paths, and `JSON.stringify`-style `System.utils.JSON.toJSON`.

The interpreter executes code dynamically. `x run` applies the ported
pre-execution checks first: the conservative static type pass in
`src/type_checker.rs` rejects definite annotation/initializer, return,
assignment, and call-argument mismatches, and checks object literals
against `object<K, V>` maps and interface shapes (one-argument `Object<T>`
is the single-object shape `T`), while `strict_typing` requires explicit
annotations.
When that static pass is skipped (the bare library API, or a checker
gap), the VM validates declaration and argument annotations at runtime
(`check_runtime_type` in `src/vm.rs`), including typed-array element
checks and static-field assignments; disabling `type_checker` disables
both passes.
The reference's full checker (generic classes, definite assignment,
overloads) is not ported yet, so `x check` remains a lex/parse check and
`x run` can still accept type errors the reference would reject. Runtime
failures still stop execution at the point of failure.

### Diagnostics

Lexical errors identify invalid characters (for example,
`Unexpected character '$'`). Syntax errors identify tokens that cannot appear
in the current grammar position (for example,
`Unexpected token ')'; expected an expression`). The CLI prints each
recoverable source diagnostic with its own file location and excerpt, then
exits unsuccessfully without running the program.

Run `x check examples/errors/syntax_error.x` to see an unexpected-token
diagnostic. The invalid `;` after `=` is a valid character, but it is not a
valid expression token; by contrast, a character such as `$` is reported by
the lexer as an unexpected character. Contextual keywords are checked the
same way: a `return` outside any function body (for example at the top level
or inside a top-level loop) is a parse error —
`'return' is only valid inside a function` — in the same family as
`'await' is only valid inside an async function`.

Type errors use the same rustc-style block, with optional `= note:` and
`= help:` follow-up lines. Run `x check examples/errors/typed_array.x` to
see a note:

```text
error: Cannot assign '(integer|string)[]' to 'values' of type 'integer[]'
 --> examples/errors/typed_array.x:2:5
  |
2 |     let integer[] values = [1, 2, "name"];
  |     ^ Cannot assign '(integer|string)[]' to 'values' of type 'integer[]'
  = note: expected `integer[]`, found `(integer|string)[]`
x: found 1 type error(s)
```

and `x check examples/test/test_interface.x` to see a help:

```text
error: Class 'Animal' does not implement 'getGender()' from interface 'Person'
 --> examples/test/test_interface.x:5:1
  |
5 | class Animal implements Person{
  | ^ Class 'Animal' does not implement 'getGender()' from interface 'Person'
  = help: implement `string getGender()` on class `Animal`
x: found 1 type error(s)
```

When the target is an interface or a record annotation, the notes name
exactly what does not line up instead of only showing the two types: each
missing member is listed (``= note: missing required member `age: integer` ``,
``= note: missing required method `greet()` ``) and each mismatched one
(``member `name`: expected `string`, found `integer` ``). This applies to
returns, variable initialisers, and call arguments alike.

`x check` and `x run` report a type error identically, block for block, and
one run can report several errors at once:
`x check examples/test/test_multiple_errors.x` prints two independent
blocks — each with its own header, location, excerpt, and caret — followed
by the single line `x: found 2 type error(s)`. The excerpt is dropped by
`--no-context` (the location and hints stay), and `--color always`,
`--color never`, or `NO_COLOR` control whether the block carries ANSI
colours.

## The any and var annotations

 `any` and `var` are two spellings of the same escape hatch. The checker
maps both to one `any` type — diagnostics print `any` for either spelling —
and both are accepted in every annotation position: locals, parameters,
fields, return types, arrays (`any[]` / `var[]`), and nullable forms
(`any?` / `var?`).

```x any-vs-var.x
function store(any value) {
    return typeOf(value);
}

function main() {
    let var a = null;   // null leaves the variable open
    let any b;          // no initializer: stays any
    a = 5;
    a = "text";
    b = true;
    b = [1, 2];
    print(typeOf(a), typeOf(b));
    print(store(42), store("s"));
}
```

```output
string Array
number string
```

One sharp edge applies to **both**: a local initialized with a concrete,
non-null value narrows to that type for every later assignment —
`let var x = 5; x = "text";` fails with
`Cannot assign 'string' to 'x' of type 'integer'`. Declare the local
without an initializer, or start it from `null`, to keep it fully dynamic.
Parameters and fields are never narrowed: a `var`/`any` parameter or field
accepts every value you store through it.

They are interchangeable everywhere — `var` reads like "variable of any
type", `any` matches the TypeScript habit. Pick one and use it consistently;
internally there is no other difference.

## The number type and array annotations

`number` is the annotation for any numeric value: an alias of `float` that
accepts integers and floats alike, so `let number x = 5;` and
`let number y = 1.5;` share one type and `typeOf` reports `"number"` for
both. Use it when the integer/float split does not matter; `integer` and
`float` stay available when it does. Diagnostics echo the spelling the
source used — annotating with `number` reports `number`, with `int` reports
`int`, with `float` reports `float` — never an internal canonical name.

Array annotations carry their element type and nest to any depth:

```x number-arrays.x
number[] function row(number[][] matrix, integer index) {
    return matrix[index];
}

function main() {
    let number[] xs = [1, 2, 3.5];         // one dimension
    let number[][] grid = [[1, 2], [3]];    // two dimensions
    let number[][][] cube = [[[1]]];        // three dimensions
    xs.push(4);
    grid[0][1] = 9;
    print(xs, grid, cube, row(grid, 1));
}
```

```output
[1, 2, 3.5, 4] [[1, 9], [3]] [[[1]]] [3]
```

The checker enforces every element against the annotation:
`let number[] xs = ["a"];` fails with
`Cannot assign 'string[]' to 'xs' of type 'number[]'`.

A variable may also be named after its own type — `number number` reads "a
`number` named `number`". Type positions and value positions resolve
independently, so the annotation keeps working after the name is taken:

```x type-named-variable.x
function main() {
    let number number = 5;
    let string string = "Maya";
    let number[] numbers = [number, number + 1];
    print(number, string, numbers);
}
```

```output
5 Maya [5, 6]
```

## Runtime types and typed objects

`typeOf(value)` is a built-in and needs no import. It returns JavaScript-style
runtime type names: `"string"`, `"number"` for both integers and floats,
`"boolean"`, `"Array"` for every array, `"object"` for object literals, enum
members, `null`, and `undefined`, and the class name for instances of a user
class (for example `"User"`). Callable values are labelled by where they are
declared: class methods — instance or static, single or overloaded — report
`"method"`, while functions, lambdas, class objects, and builtins report
`"function"`. Collections report their collection name (`"HashMap"`,
`"Stack"`, `"Queue"`, ...). Both `null`/`Null` and `undefined`/`Undefined`
are accepted literal spellings. Optional access that finds no value produces
`undefined`, so `typeOf(profile[0]?.x)` returns `"object"` while printing that
value displays `undefined`. `typeOf` requires exactly one argument.

```x
let object profile = {
    "name": "Maya",
    age: 21
};

print(typeOf(profile)); // object
print(typeOf(profile.name)); // string
print(typeOf(profile.age)); // number
```

X's existing type annotation syntax puts the type before the variable name.
For example, `let object profile = ...` declares a variable named `profile`
with the broad `object` type, while `let profile object = ...` means a
variable named `object` annotated with type `profile`. The type checker
reports an unknown annotation in either order (`Unknown type 'profile'`), so
use the type-before-name order shown here.
For a dictionary whose keys and values are both strings, write
`let object<string, string> user = ...`; the key and value types are checked
when the value is created or assigned, passed to a typed parameter, or
mutated. This generic object type describes key/value types, not a fixed set
of named properties. The TypeScript-style colon form
(`let user: object<string, string> = ...`) is also accepted for variables and
fields, and a union of string literals (`type SettingsKey = "theme" |
"backup";`) pins the value to its members.

An object literal checked against a generic object type is validated key by
key, and each problem gets its own diagnostic instead of a generic
assignment error:

```text
error: Object key 'd' is not allowed in 'DEFAULT_SETTINGS'
 --> settings.x:4:5
  |
4 |     d: "e",
  |     ^^ Object key 'd' is not allowed in 'DEFAULT_SETTINGS'
  = note: 'DEFAULT_SETTINGS' is typed `object<SettingsKey, string>`
  = note: allowed keys: "theme", "backup_interval_min", "last_backup_at"
  = help: remove the 'd' entry, or allow 'd' in the key type
```

A value of the wrong type reports
`Value for key 'theme' in 'settings' has the wrong type` with a
`= note: expected \`string\`, found \`integer\`` line. The same message appears for literals passed
to typed parameters (`... in argument 1 of 'update'`) and for assignment
literals; the caret underlines the offending key or value, and the browser
playground renders the `note`/`help` lines the same way as `x check`.

Run the complete sample with:

```sh
x run examples/type_of.x
```

### Number parsing: parseFloat and parseInt

Two builtins turn strings into numbers, with no import needed:

- `parseFloat(text)` returns a `float` — optional sign, digits with an
  optional decimal point, an optional `e`-exponent, and surrounding
  whitespace are accepted (`"3.5"`, `"-42"`, `".5"`, `"1e3"`).
- `parseInt(text, radix?)` returns an `integer` in `radix` (default 10,
  valid 2–36): `parseInt("ff", 16)` is `255`, `parseInt("1011", 2)` is `11`.

Both parse the whole string. Empty input, trailing garbage (`"12px"`),
digits outside the radix, or a non-string argument raise
`IllegalArgumentException` — unlike JavaScript's parsers, nothing silently
produces `NaN` or a prefix value. The checker knows the result types
(`float` and `integer`), so `let string s = parseFloat(...)` is a type
error, and `typeOf(parseFloat("1"))` is `"number"`.

```x
function main() {
    let float ratio = parseFloat("0.75");
    let integer port = parseInt("8080");
    print(ratio, port);              // 0.75 8080
}
```

### Map interfaces

An interface whose only member is a `keyType key { fields }` entry is a
**map interface** — a named dictionary type whose keys fit the key type and
whose every value is an object shaped by the entry's fields. Use the
interface name anywhere a type goes; the literal is then checked key by
key with the same diagnostics as `object<K, V>`:

```x
enum Gender { FEMALE = "female", MALE = "male" }

interface Participants {
  integer key {
    string name,
    Gender gender,
    number age,
    any? foo,
    integer[] array,
    boolean isMarried,
  }
}

let Participants byId = {
  100: { name: "Maya", gender: Gender.FEMALE, age: 30,
         foo: null, array: [1, 2], isMarried: false },
  101: { name: "Bo", gender: Gender.MALE, age: 21,
         foo: null, array: [3], isMarried: true },
}

print(byId[100].name);      // Maya
print(byId.101.age);        // 21 (`.N` indexes like `object<K, V>`)
```

For an ordered, non-keyed collection of the same objects, spell the value
shape as its own interface and use it as an array element type instead —
every element literal is then checked field by field:

```x
interface IParticipantValue {
  string name, Gender gender, number age,
  any? foo, integer[] array, boolean isMarried,
}

type ParticipantList = IParticipantValue[]

let ParticipantList people = [
  { name: "Maya", gender: Gender.FEMALE, age: 30,
    foo: null, array: [1, 2], isMarried: false },
  { name: "Bo", gender: Gender.MALE, age: 21,
    foo: null, array: [3], isMarried: true },
]
print(people[0].name);      // Maya
```

`examples/participants/util.x` carries both spellings side by side
(`Participant` map interface, `ParticipantList` array alias).

`key` is contextual here: an interface field or method simply named `key`
(`integer key,`) still parses, and so does a class property block. A map
interface may declare nothing else — no sibling fields or methods, at most
one `key` entry — and its entry fields may not have initializers. String
keys work the same way (`string key { integer count, }`). Classes cannot
`implement` a map interface and `new Participants()` is rejected; at
runtime the annotation performs the same structural check as
`object<integer, Shape>` (every key fits, every value has the fields with
matching types). TypeScript compilation emits an index signature:
`interface Participants { [key: number]: { name: string; ... }; }`.

### Reading keys, indices and fields

Every read has three spellings with three strictness levels:

- **`object.field` (dot) is strict.** An instance field or dictionary
  property that is not there raises — `'Box' has no member 'label'`,
  `Object has no field 'p'` — instead of quietly reading `null`.
- **`container[index]` (plain index) reads a missing dictionary key as
  `null`** — the falsy-null rule, so `freqMap["p"]` on a map without `"p"`
  prints `null`. Sequences stay strict: an out-of-range array index raises
  `Cannot access index 5: out of range for array of length 2`, a
  non-integer index on an array raises `index must be an integer`, and
  indexing `null` itself raises
  `null values are not indexable`.
- **`container?[index]` and `value?.field` (optional) short-circuit to
  `undefined`** — never `null` — when the value at that point is
  `null`/`undefined`, the member is missing, or the index is absent. See
  [Optional chaining and ternary expressions](#optional-chaining-and-ternary-expressions).

### Deleting keys, indices and fields

`delete(target)` removes exactly one entry and returns `true`. It is a
builtin, so it needs no import: the Python side declares its origin as
`Object.delete` (`DELETE_BUILTIN_NAME` in
`xlang/interpreter/_native_builtins.py`), and — while the `object_literals`
feature is enabled — the qualified `Object.delete(target)` spelling works the
same way. `typeOf(delete)` reports `"function"`.

```x
let object<string, integer> freqMap = {};
freqMap.p = 34;
delete(freqMap.p);          // the key AND the value are gone
print("p" in freqMap);      // false

let integer[] values = [10, 20, 30];
delete(values[1]);          // spliced out: [10, 30], length 2

class Box {
    string label;
    public Box(string label) { this.label = label; }
}
let Box box = new Box("hi");
delete(box.label);          // that instance loses the field
```

| Target | What `delete` does |
| --- | --- |
| `object.key` / `object["key"]` | Removes the key and its value; `in`, `Object.keys`, and `Object.values` stop reporting it. |
| `array[index]` | Splices the element out — the array shrinks and later elements shift left. Negative indices are out of range. |
| `instance.field` | Removes the field from that instance only; visibility rules still apply. |

Delete never no-ops: a missing entry is an error even where the matching
read would be lenient (a plain index of a missing dictionary key reads
`null`, but deleting it raises), which is what makes a deleted value
report instead of quietly coming back:

- deleting a key, index, or field that is not there raises
  (`Cannot delete key p: object has no such key`,
  `Cannot delete index 3: out of range for array of length 2`,
  `'Box' has no member 'label'`) — so a second `delete(freqMap.p)` is
  reported rather than allowed to do nothing, even though reading that
  missing key plainly returns `null`;
- reading a deleted entry follows the reading rules above — a dot read
  raises (`Object has no field 'p'`, `'Box' has no member 'label'`), an
  out-of-range index raises, and a plain index of the removed dictionary
  key reads `null` like any missing key;
- `delete` takes exactly one key or index expression: `delete(x)`, `delete(5)`,
  and `delete(f())` report `delete expects an object key or array index`, and
  `delete()` / `delete(a, b)` report the argument count;
- containers that cannot lose an entry refuse with `TypeException`:
  `strings are immutable`, `tuples do not support index deletion`,
  `class members are shared by every instance`, `imports declare their own
  members`, and `builtins are declared in the standard library and cannot be
  removed` (so `delete(Math.abs)` fails).

Because `for (let key in object)` iterates a snapshot of the keys, deleting
inside the loop is safe and empties the object:

```x
for (let key in counts) {
    delete(counts[key]);
}
print(counts); // {}
```

## Optional chaining and ternary expressions

Use `?.member`, `?.(arguments)`, and `?[index]` to stop a chain and return
`undefined` when the value at that point is `null` or `undefined`. Optional
member access also returns `undefined` for a missing dictionary property.
Optional indexing returns `undefined` for an out-of-range sequence index or
a missing dictionary key. For
example, `users?[0]` is X's optional-index syntax; it does not require
JavaScript's `users?.[0]` punctuation. A non-null value of the wrong kind and
an invalid index type still report an error. Normal `users[0]` access remains
strict and continues to report invalid indexes (and reads a missing
dictionary key as `null` — see
[Reading keys, indices and fields](#reading-keys-indices-and-fields)).

```x
let users = ["Alice", "Bob"];
let profile = [{name: "Maya"}];
let missing = null;
let callback = null;

print(users?[0]); // Alice
print(typeOf(users?[5])); // object (the result is undefined)
print(profile?[0]?.name); // Maya
print(typeOf(missing?.profile?.name)); // object (the result is undefined)
print(callback?.()); // undefined; callback is not called

let first = true ? users?[0] : "no user";
```

Optional calls do not evaluate their arguments when the callee is `null`.
Chaining can protect both member access and invocation:
`user?.profile?.getName?.()`. Optional chaining is not a substitute for
guarding an undefined variable name; the identifier itself must first be
declared.
The ternary operator is already supported as `condition ? whenTrue : whenFalse`.
Whitespace-separated `? [` continues to be parsed as a ternary expression
whose true value begins with an array literal; contiguous `?[` is the distinct
optional-index operator.

Run the complete example with `x run examples/optional_chaining.x`.

Nested functions use the same declaration syntax and run only when called.
They can close over local variables:

```x
function main() {
    let integer multiplier = 3;

    integer function multiply(integer value) {
        return value * multiplier;
    }

    print(multiply(7)); // 21
}
```

Run the example with `x run examples/nested_functions.x`.

### Nullish coalescing: `??`

`a ?? b` (nullish coalescing) yields `a` when `a` is neither `null` nor
`undefined`, otherwise `b` — it only triggers on nullish values, unlike `||`
which also falls through on `0`, `""`, and `false`:

```x
let count = 0;
let nickname = null;

print(count ?? 10);       // 0 (count is not nullish, so ?? keeps it)
print(count || 10);       // 10 (|| treats 0 as falsy)
print(nickname ?? "n/a"); // n/a
```

Optional chaining composes with it: `user?.profile?.name ?? "anonymous"`.
As in JavaScript, mixing `??` with `&&` or `||` in the same expression
without parentheses is a parse error (`a ?? b || c` must be written
`a ?? (b || c)`).

The conditional operator does not interfere: precedence matches JavaScript,
so `??` binds tighter than `?:` — `a ?? b ? c : d` means `(a ?? b) ? c : d`
and `cond ? x : y ?? z` means `cond ? x : (y ?? z)` — while each ternary
branch is a fresh operand chain (`cond ? a && b : c ?? d` is legal; the
no-mixing rule applies only within a single chain such as the condition).
Parentheses override both, as usual: `a ?? (b ? c : d)`.

### Nullable and union types

A type may be written nullable with `?` or as a union with `|`, in both the
prefix and the `name: type` annotation styles:

```x
let string? maybeName = null;
let string | null altName = null;
let integer | string id = "abc";

function lengthOf(string? text) {
    if (text == null) { return 0; }
    return text.length;
}

string? function firstOrNull(string[] items) {
    if (items.length == 0) { return null; }
    return items[0];
}
```

- `T?` is shorthand for `T | null | undefined`. `null` and `undefined` are
  assignable to a nullable or union type that includes them; assigning
  `null` to a non-nullable `integer` reports
  `Cannot assign 'null' to 'x' of type 'integer'`.
- Union members are matched in declaration order at runtime, and argument
  errors report the whole union — `expected '(string|integer)'` — so a
  `string | integer` parameter accepts either, while a `string?` parameter
  message reads `expected 'string?'`.
- `??`, `?.`, and `if (x == null)` are the idioms for narrowing a nullable
  value before use; the checker does not yet narrow automatically inside
  `if` branches.

## Project module imports

Each named import first resolves to a source file beside the importing file;
if it is not found there, it resolves under the current project directory.
Dotted path parts map to folders. For example, `import greeting.sayHello`
loads `greeting.x` and selects its exported `sayHello` declaration.

```text
project/
├── main.x
└── tools/
    └── Greeting.x
```

```x
// tools/Greeting.x
export class Greeting {
    public string message() {
        return "Hello from another module";
    }
}
```

```x
// main.x
import tools.Greeting as Welcome

function main() {
    let Welcome greeting = Welcome();
    print(greeting.message());
}
```

`export` marks a declaration as public. It may prefix the declaration —
`export type`, `export const`, `export let`, `export function`, `export class`,
`export enum`, `export namespace` — or be a bulk list,
`export { name, other as alias };`, which also exports variables and names
declared inside a top-level namespace. A file cannot re-export a name it only
imported. A member import (`import tools.Greeting`) binds only the named
declaration; the imported module's other declarations stay private to that
module, and using one is a type error that suggests the missing import line.
Privacy holds at runtime as well: each file executes in its own environment,
so two files may declare the same top-level name and an imported function
still resolves its own file's helpers. The
[settings types example](./examples/settings_types/) declares types in one file,
imports them into a second, and uses them from a third.

Namespace chains work in member imports too: when the prefix before the last
dot is not a file, the loader looks for the shortest existing prefix file and
walks the remaining parts as namespaces inside it (see
`examples/namespace_demo`):

```x
// util.x
export namespace MyNamespace {
    string function greet(string who) {
        return "hi, " + who;
    }
}

// main.x
import util.MyNamespace.greet   // binds greet directly
print(greet("Ada"));            // "hi, Ada"
```

The exported namespace is the export boundary, like a class and its methods:
only the module-level namespace needs `export`, and everything inside it —
members and nested namespaces — is reachable through the chain. A missing
member reports `'greet' is not a member of namespace 'util.MyNamespace'`, and
an unexported module-level hop reports the usual
`'MyNamespace' is not exported by module 'util'`. `import util.MyNamespace`
binds the namespace itself, `import util.MyNamespace.greet("Ada")` calls the
member at import time (the result is discarded, as with top-level import
calls), and whole-module `import util` still exposes
`util.MyNamespace.greet()` through the module object.
`import util.MyNamespace.*` wildcard-imports every member of the namespace —
bare names and a `MyNamespace.greet` reference both work (the alias form
`import util.MyNamespace.* as N` collects them under `N` instead). Classes
and interfaces imported this way work in `extends` / `implements`, both by
flat name and through the namespace path (`extends Shapes.Square`,
`implements Shapes.Shape`).

Grouped imports are also supported:

```x
import tools.{Greeting, Printer as ConsolePrinter}
```

Use `*` to import all exports from a file. Add an alias to access them through
a namespace-like value:

```x
import greeting.* as Greet

Greet.sayGreet()
```

An imported function can be invoked straight from the import, which keeps
one-off helper calls to a single line (see `examples/import_function`):

```x
// import_function/B.x
export string function greet(string name, string greeting = "Hello") {
    print(greeting + ", " + name + "!");
    return greeting + ", " + name + "!";
}
```

```x
// import_function/A.x
import B.greet("Maya");   // imports greet and calls it -> "Hello, Maya!"
greet("Ada");             // the import stays bound, so greet is reusable
```

The import behaves exactly like `import B.greet`; the call runs where the
import is written, so statement order is kept, and it counts as a top-level
statement (no extra automatic `main()` on top of it). Aliases work too:
`import B.greet as hello("Maya")`. The result of the call is discarded — write
`greet("Maya")` if you need the value. A wrong argument count, a target that is
not callable, and the grouped/wildcard forms (`import B.{greet}(...)`,
`import B.*(...)`) are all rejected with a normal diagnostic.

An imported module runs its top-level statements once. If the module calls its
exported `main()` itself, the importing file only needs the import:

```text
project/
└── control_flow/
    ├── main.x
    └── main_file.x
```

```x
// control_flow/main.x
export function main() {
    print("Called by the module");
}
main()
```

```x
// control_flow/main_file.x
import main
```

Alternatively, when `main.x` only exports the function and does not call it,
the entry file can import and invoke it:

```x
import main
main()
```

Run the first example with `x run examples/control_flow/main_file.x`. The
import resolves to the sibling `main.x`, executes its top-level call, and
does not implicitly call `main` a second time. Use the second form to control
when the exported function is called.

X warns at each top-level `main()` call in an importer when the imported module
already calls `main()` during import; the warnings do not suppress execution.
It also flags `main//()`. Since `//` starts a line comment, that expression is
parsed as a bare `main` reference followed by a comment and does not invoke the
function. Write `main()` to call it or `// main()` to comment out the call.

The import loader currently combines project declarations into a shared runtime
namespace. Aliased wildcard imports provide a namespace-like object containing
the file's exports; they do not create an isolated module runtime.

## The System namespace

The built-in `System` tree is available without an import — importing a
standard-library module only brings its short name into scope
(`import System.io.FileSystem` binds `FileSystem`, so you can drop the
`System.io` prefix). Everything that ships with the runtime:

```text
System/
├── Environment                    # process environment (no import needed)
│   ├── has(key)                   # true when the variable exists
│   ├── all()                      # snapshot of every variable
│   └── X_MODE, PATH, HOME, ...    # each process variable as a value
├── io/
│   ├── Console                    # print(message), input(prompt)
│   ├── FileSystem                 # file operations, plus every *Async twin
│   │   ├── exists, isFile, isDirectory
│   │   ├── readText, writeText, appendText
│   │   ├── size, readBytes, writeBytes, overwriteBytes, appendBytes
│   │   ├── createDirectory, listDirectory
│   │   ├── deleteFile, deleteDirectory
│   │   └── existsAsync, readTextAsync, writeTextAsync, ...
│   └── Network/
│       └── http                   # fetch(url, options) — see HTTP client
├── concurrent/
│   ├── Async                      # async combinators and delay helpers
│   └── Thread                     # Thread.start and Thread.join
├── Throwable/                     # the exception hierarchy, node for node
│   ├── Error/                     #   DatabaseError
│   └── Exception/
│       ├── RuntimeException/      #   ArithmeticException, TypeException,
│       │                          #   IllegalArgumentException,
│       │                          #   IndexOutOfBoundsException
│       ├── IOException/           #   FileSystemException, HttpException
│       └── DatabaseException
└── utils/
    ├── Collections/
    │   ├── HashMap, LinkedList, List (alias of LinkedList)
    │   ├── Stack, Queue, PriorityQueue, Trie, Set
    │   ├── TreeMap, TreeSet, LinkedHashMap, LRUCache
    │   └── ThreadSafeMap, ThreadSafeSet
    ├── Math                       # abs, sqrt, pow, sin, cos, log, max, ...
    ├── JSON                       # toJSON(value, indent?), parse(text)
    └── Crypto                     # host only: randomBytes, sha256,
                                   #   hmacSha256, pbkdf2, streamXor
```

Top-level globals that need no namespace and no import: `print`, `range`,
`typeOf`, `parseFloat`, `parseInt`, `delete`, and `args`, plus `sleep` (when `async` is enabled), `input` (when
`command_input` is enabled), `trace` (when `decorators` is enabled), `Object`
(when `object_literals` is enabled), and the short collection names (`Stack`,
`HashMap`, `Queue`, ...) when `collections` is enabled.

The four import forms for the same module:

```x
import System.io.FileSystem              # binds FileSystem
import System.io.Network.http.fetch      # binds fetch
import System.io.Network.http            # binds http  -> http.fetch(...)
import System.io.Network.http.fetch as httpGet  # binds httpGet
import System.Throwable.Exception.IOException.HttpException  # binds HttpException
import System.utils.JSON.toJSON          # binds toJSON
```

The `network` feature (enabled by default) gates `System.io.Network`; with it
disabled, importing the module fails with
`feature 'network' is disabled`. The `exceptions` feature gates
`System.Throwable` the same way. `System.utils.JSON` is always available.

## Error and exception handling

All built-in thrown errors derive from `Throwable`:

```text
Throwable
├── Error
│   └── DatabaseError
└── Exception
    ├── RuntimeException
    │   ├── ArithmeticException
    │   ├── TypeException
    │   ├── IllegalArgumentException
    │   └── IndexOutOfBoundsException
    ├── IOException
    │   ├── FileSystemException
    │   └── HttpException
    └── DatabaseException
```

Catch a specific type first, then a parent type. `catch (Throwable error)` is
the broad fallback; `catch (Exception error)` catches checked and runtime
exceptions, while `Error` is a separate branch. Catch variables provide
`name`, `message`, `cause`, and `stack` properties. `stack` currently reports
the source location where the error was raised.

Every node of the hierarchy is also importable as a `System.Throwable` path,
and a catch clause may spell the full path inline — no cast or wrapper:

```x
import System.Throwable.Exception.IOException.HttpException

any function main() {
    try {
        throw HttpException("boom");
    } catch (System.Throwable.Exception.IOException.HttpException error) {
        print(error.message);   // boom
    }
}
```

Short and long catch types are interchangeable: a leaf path matches exactly,
a parent path (`System.Throwable.Exception.IOException`) matches its
subclasses, and `System.Throwable` matches every exception. Prefixes bind too —
`import System.Throwable.Exception.IOException` still gives you the ordinary
`IOException` constructor — while an alias (`import System.Throwable.Exception
as Errors`) exposes the subtree for `Errors.IOException.HttpException(...)`.

Errors can preserve a cause:

```x
try {
    throw new DatabaseException(
        "query failed",
        new IOException("connection unavailable")
    );
}
catch (DatabaseException error) {
    print(error.message);
    print(error.cause.message);
}
catch (Exception error) {
    print("Other exception: " + error.name);
}
```

Applications can define their own exception classes by extending `Exception`
or `Error`. Constructor arguments and ordinary public fields provide
application-specific details:

```x
class CustomException extends Exception {
    public integer statusCode;

    public CustomException(string message, integer statusCode) {
        super(message);
        this.statusCode = statusCode;
    }
}

class BadRequestException extends CustomException {
    public BadRequestException(string message) {
        super(message, 400);
    }
}

try {
    throw new BadRequestException("invalid user id");
}
catch (CustomException error) {
    print(error.name + ": " + error.message);
    print(error.statusCode);
}
```

Custom exception instances are catchable by their own class, any custom parent,
`Exception` or `Error`, and `Throwable`. A custom constructor should call
`super(message)` so the base exception's `name`, `message`, `cause`, and
`stack` properties are initialized.

Arithmetic failures use `ArithmeticException`; file-system operation failures
use `FileSystemException`, which can also be caught as `IOException`,
`Exception`, or `Throwable`. HTTP failures from `fetch` use `HttpException`,
which likewise extends `IOException`. See the runnable
[exception hierarchy example](./examples/exceptions/exception_hierarchy.x).

### Try with resources

`try (let name = resource) { ... }` binds a resource and calls its `close()`
method automatically when the block exits — on normal completion, on `return`,
and on throw (before any `catch`/`finally` runs). The resource type is
optional; the bound value just needs a `close()` method. Multiple bindings are
closed last-in-first-out.

```x
class Connection {
    private string id;

    public Connection(string id) {
        this.id = id;
        print("open   " + this.id);
    }

    public string getId() { return this.id; }

    public void close() {
        print("close  " + this.id);
    }
}

try (let Connection db = new Connection("db")) {
    print("using " + db.getId());
}
// prints: open db / using db / close db
```

See the runnable [try-with-resources example](./examples/exceptions/try_with_resources.x)
for the throw-before-catch and multi-resource LIFO cases, and the
[Aadhaar CSV generator](./examples/aadhar/main.x) for a file resource
opened in the try parens, written to across an infinite loop, with the
optional `catch` running after `close()`.

## File system standard library

Import the built-in file system class using the X module path:

```x
import System.io.FileSystem
```

`System.io.FileSystem` is a built-in module supplied by the language
runtime; it does not require a `System/io/FileSystem.x` file in the project.
Paths are interpreted relative to the process working directory unless they
are absolute (so `const string CSV_FILE = "data.csv"` writes `./data.csv`
in whichever directory you launch `x` from — not next to the source file).
Text operations use UTF-8. **CLI only:** the browser playground compiles
`FileSystem` out of `xrs.wasm`, so it is unavailable in the sandbox.

| Method | Signature | Behavior |
| --- | --- | --- |
| `exists` | `boolean exists(string path)` | Returns whether a path exists. |
| `isFile` | `boolean isFile(string path)` | Returns whether a path is a file. |
| `isDirectory` | `boolean isDirectory(string path)` | Returns whether a path is a directory. |
| `readText` | `string readText(string path)` | Reads a UTF-8 text file; reports missing, unreadable, or invalid UTF-8 files. |
| `writeText` | `void writeText(string path, string content)` | Creates or replaces a UTF-8 text file. Its parent directory must already exist. |
| `appendText` | `void appendText(string path, string content)` | Appends UTF-8 text, creating the file if needed. Its parent directory must already exist. |
| `size` | `integer size(string path)` | Returns the file size in bytes. |
| `readBytes` | `integer[] readBytes(string path, integer offset, integer length)` | Reads up to `length` raw bytes starting at `offset`; each element is `0..255`. One call is capped at 64 MiB so large files are streamed in chunks. |
| `writeBytes` | `void writeBytes(string path, integer[] bytes)` | Creates or replaces a file with raw bytes (or the UTF-8 bytes of a string). Its parent directory must already exist. |
| `overwriteBytes` | `void overwriteBytes(string path, integer offset, integer[] bytes)` | Writes raw bytes at `offset` in place without truncating, so an existing file can be streamed over chunk by chunk. Writing past EOF extends the file. |
| `appendBytes` | `void appendBytes(string path, integer[] bytes)` | Appends raw bytes, creating the file if needed. |
| `createDirectory` | `void createDirectory(string path)` | Creates a directory and missing parent directories; succeeds if it already exists. |
| `listDirectory` | `string[] listDirectory(string path)` | Returns immediate entry names in sorted order. |
| `deleteFile` | `void deleteFile(string path)` | Deletes one file; it does not recursively delete directories. |
| `deleteDirectory` | `void deleteDirectory(string path)` | Deletes an empty directory only. |

Each operation also has an asynchronous counterpart with the `Async` suffix,
such as `readTextAsync`, `writeTextAsync`, and `listDirectoryAsync`. These return
awaitable results and perform blocking filesystem work on a worker thread. Use
`await` on these operations inside an `async` function; the original methods
remain synchronous.

Example:

```x
import System.io.FileSystem

function main() {
    let string directory = "build/notes";
    let string filePath = directory + "/readme.txt";

    FileSystem.createDirectory(directory);
    FileSystem.writeText(filePath, "First line.\n");
    FileSystem.appendText(filePath, "Second line.\n");
    print(FileSystem.readText(filePath));
}
```

Asynchronous file operations can be awaited in an async function:

```x
import System.io.FileSystem

async function main() {
    await FileSystem.writeTextAsync("notes.txt", "First line.\n");
    let string contents = await FileSystem.readTextAsync("notes.txt");
    await sleep(100);
    print(contents);
}
```

`readText` and `writeText` are for UTF-8 text. For arbitrary binary data — or
to stream a file that is too large to fit in memory — use `size`, `readBytes`,
and `writeBytes`/`appendBytes`. Byte values are ordinary integers, so a chunk
round-trips through `readBytes` and `writeBytes` without becoming text:

```x
import System.io.FileSystem

function main() {
    let string path = "build/chunk.bin";
    FileSystem.createDirectory("build");
    FileSystem.writeBytes(path, [0, 159, 146, 150]);
    FileSystem.appendBytes(path, [255, 0]);
    print(FileSystem.size(path));               // 6
    print(FileSystem.readBytes(path, 1, 3));    // [159, 146, 150]
    FileSystem.deleteFile(path);
}
```

```output
6
[159, 146, 150]
```

The built-in `System.utils.Crypto` namespace provides the host-only building
blocks used by the file-vault example: `randomBytes`, `sha256`, `hmacSha256`,
`pbkdf2`, `streamXor` (HMAC-SHA-256 counter-mode keystream), and
`aes256CtrXor`/`aes256EncryptBlock` (AES-256). Like `FileSystem`, it is
compiled out of the browser playground.

File-system errors are reported as X runtime errors with the attempted
operation and path. File access is **not sandboxed**: X programs run with the
operating-system permissions of the process. Only run programs whose source you
trust.

## HTTP client: System.io.Network.http

`fetch` performs HTTP requests from X. It is asynchronous: call it inside an
`async function` and `await` the result. Every failure — refused connections,
DNS lookup failures, TLS errors, timeouts, bad URLs, bad options, invalid
JSON — raises `HttpException`, so `try` / `catch` / `finally` covers the
whole request lifecycle:

```x
import System.io.Network.http.fetch

async function main() {
    try {
        let response = await fetch("https://api.example.com/users", {
            method: "GET",
            // headers pass through verbatim; User-Agent here wins over
            // the userAgent option and the library default
            headers: {
                "Accept": "application/json",
                "User-Agent": "MyApp/1.0 (contact@example.com)"
            },
            timeout: 10
        });
        print(response.status);          // 200
        print(response.ok);              // true
        let users = response.json();
        print(users.length);
    } catch (HttpException error) {
        print("request failed: " + error.message);
    } finally {
        print("done");
    }
}
```

### Request options

All options are validated at the call site — a typo fails immediately with
the source location and the list of valid names, before any network traffic:

| Option           | Type                     | Default   | Meaning |
| ---------------- | ------------------------ | --------- | ------- |
| `method`         | string                   | `"GET"`   | `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS` |
| `headers`        | object                   | `{}`      | Extra headers; number/boolean values are stringified |
| `body`           | string / object / array  | none      | Objects and arrays are JSON-encoded with `Content-Type: application/json` |
| `userAgent`      | string                   | `"X/0.1.0"` | curl-style `User-Agent`; an explicit `headers` entry wins |
| `timeout`        | number (seconds)         | `30`      | `0` or `null` disables the limit (JS `fetch` can hang forever) |
| `followRedirects`| boolean                  | `true`    | Set `false` to receive `3xx` responses directly |
| `throwOnError`   | boolean                  | `false`   | Raise `HttpException` for `>= 400` responses, with a body excerpt |
| `verifySsl`      | boolean                  | `true`    | Set `false` to accept unverified TLS certificates |
| `query`          | object                   | none      | Appended as URL query parameters; array values repeat the key |

```x
let response = await fetch("https://api.example.com/search", {
    method: "POST",
    userAgent: "curl-like client",
    headers: {"Authorization": "Bearer token"},
    body: {query: "x language", limit: 10},
    query: {"pretty": true},
    timeout: 5,
    throwOnError: true
});
```

### Response

Every `await fetch(...)` resolves to a response object:

| Member               | Meaning |
| -------------------- | ------- |
| `status`, `statusText`, `ok` | e.g. `200`, `"OK"`, `true` for `2xx` |
| `url`                | final URL after redirects |
| `headers`            | object of lowercased header names to values |
| `body`, `bodyBytes`  | decoded text, and the raw bytes as an array of integers |
| `text()`             | the body text |
| `json()`             | the body parsed as JSON; raises `HttpException` when invalid |
| `header(name)`       | case-insensitive single-header lookup, `null` when absent |

### Errors

```x
try {
    await fetch("http://127.0.0.1:9/api", {timeout: 2});
} catch (HttpException error) {
    print(error.message);
    // Cannot reach '127.0.0.1:9': connection refused (while fetching ...)
} finally {
    print("always runs");
}
```

- Connection, DNS, TLS, timeout, URL, option, and JSON failures raise
  `HttpException`, catchable also as `IOException`, `Exception`, or
  `Throwable`.
- HTTP error statuses return a normal response (`status` `404`, `ok` `false`)
  unless `throwOnError: true` — closer to `curl --fail` with the status and a
  body excerpt in the message.
- Forgetting `await` is reported explicitly:
  `did you forget 'await'?` instead of silently handing back a promise-like
  value.

Compared with JavaScript's built-in `fetch`: no promise ceremony, a default
timeout, first-class `userAgent`, redirect control, `throwOnError`,
`bodyBytes`, case-insensitive `header(name)`, and call-site validation of
every option — all backed by `HttpException` rather than a grab bag of
`TypeError`/`NetworkError` values.

The `network` feature gates the module; the runnable
[fetch demo](./examples/fetch_demo.x) parses its body with `response.json()`,
prints the first post through `toJSON`, catches `HttpException` by its full
hierarchy path, and degrades into its `catch` clause cleanly when the network
is unavailable:

```sh
x run examples/fetch_demo.x
```

## JSON: System.utils.JSON.toJSON and System.utils.JSON.parse

`toJSON(value)` stringifies a value with JavaScript's `JSON.stringify`
semantics: compact by default, pretty-printed when given an indent
(`toJSON(value, 2)` spaces per level, or a literal string). Object keys are
quoted, functions and `undefined` members are omitted from objects, `undefined`
inside arrays renders as `null`, and circular structures are rejected with
`Converting circular structure to JSON`. Indent validation matches the
spec too: negative indents and boolean indents raise.

```x
import System.utils.JSON.toJSON

class Point {
    int x;
    public Point(int x) { this.x = x; }
}

any function main() {
    print(toJSON({ok: true, tags: ["http"], n: 200}));
    // {"ok":true,"tags":["http"],"n":200}
    print(toJSON({a: {b: 1}}, 2));
    // {
    //   "a": {
    //     "b": 1
    //   }
    // }
    print(toJSON(new Point(5)));
    // {"x":5}
}
```

Import forms: `import System.utils.JSON.toJSON` binds `toJSON`,
`import System.utils.JSON` binds `JSON` for `JSON.toJSON(...)`, and the
function needs no import at all as `System.utils.JSON.toJSON(...)`.

### Parsing JSON text: System.utils.JSON.parse

`JSON.parse(text)` is the inverse: strict RFC 8259 parsing that turns JSON
text back into plain X values — objects become objects, arrays become
arrays, and strings/numbers/booleans/`null` come back as themselves.

```x
import System.utils.JSON

any function main() {
    let parsed = JSON.parse("{\"ok\": true, \"n\": [1, 2]}");
    print(JSON.toJSON(parsed));   // {"ok":true,"n":[1,2]}
    print(typeOf(parsed.ok));      // boolean
}
```

Malformed JSON raises `IllegalArgumentException` carrying the parser's
message (for example `JSON.parse failed: Expecting ',' delimiter ...`), and
the non-standard `NaN`/`Infinity` extensions some parsers tolerate are
rejected as well. Documents nested deeper than `MAX_JSON_PARSE_DEPTH`
(500 levels) are rejected up front — `JSON.parse failed: input nests too
deeply (maximum nesting depth 500)` — a deterministic cap X enforces
itself rather than relying on the host json scanner, whose guard depends
on the C stack and became stack-sensitive on CPython 3.14;
`response.json()` and the collections' `fromJSON`/`from_json` share the
same cap. Import forms mirror `toJSON`:
`import System.utils.JSON.parse` binds `parse`, `import System.utils.JSON`
binds `JSON` for `JSON.parse(...)`, and the full
`System.utils.JSON.parse(...)` path needs no import.

## Data Structures and Algorithms (DSA) Library

X provides a robust collection of data structures through the `System.utils.Collections` namespace. Every structure supports three usage styles — choose the one that fits your code best.

### Usage Styles

All structures are constructed with `new` and used through instance methods —
there is no static call style (`HashMap.set(map, key, value)` raises an error).
The four spellings below differ only in how you *import* and *name* the type:

**1. Inline import + short name** — import one structure and use it directly:

```x
import System.utils.Collections.Stack

let Stack<string> history = new Stack<string>()
history.push("first")
history.push("second")
print(history.peek())   // second
print(history.size())   // 2
history.pop()
```

**2. Namespace import** — import the whole module; prefix the type name in `new`:

```x
import System.utils.Collections

let stack = new Collections.Stack()
stack.push("item")
print(stack.peek())  // item
```

**3. Full path** — no import needed:

```x
let stack = new System.utils.Collections.Stack()
stack.push("item")
print(stack.peek())  // item
```

**4. Alias** — `List` is a built-in alias for `LinkedList`:

```x
import System.utils.Collections.List

let List<string> names = new List<string>()
names.add("Alice")
names.add("Bob")
print(names.getFirst())  // Alice
```

### Generics

All structures accept a generic type parameter as a documentation/shape hint:

```x
let List<Student> students = new List<Student>()
let Stack<integer> ints    = new Stack<integer>()
let Queue<string>  names   = new Queue<string>()
```

The type parameter is enforced: the checker substitutes the element type, so
`let List<integer> nums = new List<string>()` reports
`Cannot assign 'List<string>' to 'nums' of type 'List<integer>'`, method
arguments are checked (`list.add("x")` on a `List<integer>` fails), and
generic type arguments are inferred at call sites and from `new`.

### Available Data Structures

| Structure | Alias | Description | Advanced Features |
|-----------|-------|-------------|-------------------|
| **HashMap** | — | True hash map with O(1) average-case operations | `computeIfAbsent`, `computeIfPresent`, `filter`, `map`, `reduce`, `merge`, functional operations |
| **LinkedList** | **List** | Doubly-linked list with O(1) insertions at ends | `addFirst`, `addLast`, `removeFirst`, `removeLast`, `reverse`, bidirectional traversal |
| **Stack** | — | LIFO stack with O(1) push/pop operations | Dot-call style, toArray conversion, isEmpty check |
| **Queue** | — | FIFO queue with O(1) enqueue/dequeue operations | Dot-call style, peek, toArray conversion |
| **PriorityQueue** | — | Min-heap based priority queue | Automatic ordering, peek at minimum element |
| **Set** | — | Hash set with O(1) average-case operations | `union`, `intersection`, `difference`, `toArray` |
| **Trie** | — | Prefix tree for efficient string operations | `startsWith`, `getAllWords`, prefix search, word count |

`List` is a built-in alias for `LinkedList` — `new List()` and `new LinkedList()` are identical.

### List (LinkedList)

A doubly-linked list. Import as `List` or `LinkedList` — they are the same structure.

```x
import System.utils.Collections.List

interface Student {
    string name;
    integer age;
    string major;
    float gpa;
}

function main() {
    let List<Student> students = new List<Student>()

    students.add({ name: "Alice", age: 20, major: "CS",   gpa: 3.9 })
    students.add({ name: "Bob",   age: 22, major: "Math", gpa: 3.5 })
    students.add({ name: "Carol", age: 21, major: "Data", gpa: 3.8 })

    print(students.size())        // 3
    print(students.getFirst().name)  // Alice
    print(students.getLast().name)   // Carol

    // for...in with range — index-based
    let Student[] arr = students.toArray()
    for (integer i in range(0, students.size())) {
        print(`[{i}] {arr[i].name}`)
    }

    // for...of — element-based
    for (Student s of arr) {
        print(s.name)
    }
}
```

**List / LinkedList Methods:**

| Method | Signature | Description |
|--------|-----------|-------------|
| `add` | `add(value)` | Adds to end |
| `addFirst` | `addFirst(value)` | Adds to beginning |
| `addLast` | `addLast(value)` | Adds to end (alias for `add`) |
| `remove` | `remove(value)` | Removes first occurrence |
| `removeFirst` | `removeFirst()` | Removes and returns first |
| `removeLast` | `removeLast()` | Removes and returns last |
| `get` | `get(index)` | Gets element at index |
| `getFirst` | `getFirst()` | Gets first element |
| `getLast` | `getLast()` | Gets last element |
| `size` | `size()` | Returns size |
| `isEmpty` | `isEmpty()` | Checks if empty |
| `clear` | `clear()` | Removes all elements |
| `contains` | `contains(value)` | Checks if value exists |
| `indexOf` | `indexOf(value)` | Returns index or -1 |
| `toArray` | `toArray()` | Converts to array |
| `reverse` | `reverse()` | Reverses in place |

### HashMap

The HashMap implementation provides a true hash map with advanced functional programming capabilities:

```x
import System.utils.Collections

// Create and use
let map = new Collections.HashMap()

// Basic operations
map.set("name", "Alice")
map.set("age", 30)
print(map.get("name"))  // Alice
print(map.has("age"))   // true
print(map.size())       // 2

// Advanced operations
print(map.getOrDefault("missing", "default"))

// Lazy initialization
let cache = new Collections.HashMap()
function compute(string key) {
    return key.length * 10
}
let value = cache.computeIfAbsent("test", compute)

// Functional operations — filter/map/reduce return fresh HashMaps,
// so they chain
function isLong(string[] entry) {
    return entry[0].length > 3
}
let filtered = map.filter(isLong)

function uppercase(string[] entry) {
    return [entry[0].toUpperCase(), entry[1]]
}
let mapped = map.map(uppercase)

function sum(any acc, any entry) {
    if (typeOf(entry[1]) === "number") {
        return acc + entry[1]
    }
    return acc
}
let total = map.reduce(0, sum)
```

**Note:** You can also use the full path without importing:
```x
let map = new System.utils.Collections.HashMap()
map.set("key", "value")
```

**HashMap Methods:**

| Method | Signature | Description |
|--------|-----------|-------------|
| `set` | `set(key, value)` | Sets a key-value pair |
| `get` | `get(key)` | Gets value by key (returns null if not found) |
| `has` | `has(key)` | Checks if key exists |
| `remove` | `remove(key)` | Removes and returns value by key |
| `size` | `size()` | Returns number of entries |
| `isEmpty` | `isEmpty()` | Checks if map is empty |
| `clear` | `clear()` | Removes all entries |
| `keys` | `keys()` | Returns array of all keys |
| `values` | `values()` | Returns array of all values |
| `entries` | `entries()` | Returns array of [key, value] pairs |
| `getOrDefault` | `getOrDefault(key, default)` | Gets value or default if not found |
| `computeIfAbsent` | `computeIfAbsent(key, function)` | Computes value if key absent |
| `computeIfPresent` | `computeIfPresent(key, function)` | Computes new value if key present |
| `merge` | `merge(otherMap, ...)` | Merges into a fresh HashMap |
| `filter` | `filter(predicate)` | Filters entries into a fresh HashMap |
| `map` | `map(mapper)` | Transforms entries into a fresh HashMap |
| `reduce` | `reduce(initial, reducer)` | Reduces entries to single value |
| `putAll` | `putAll(other)` | Copies all entries from other into this map |

**Keys:** `set` accepts only string, number, and boolean keys and stores
them stringified, so `5` and `"5"` are one entry. Every other method —
`get`, `has`, `remove`, `getOrDefault`, `computeIf*`, `map`, `groupBy`, …
— never rejects a key: it applies Python's `str()` and looks that text up.
`null` reads `"None"`, an array reads its printed form (`[1, 2]`), a range
reads `range(0, 5)`, an instance key carries its class, statics, and fields
(changing a static re-keys it), and a builtin uses its full
`BuiltinFunction(…)` text — so `map.get(print)` never matches a plain
`"print"` entry. Caught exceptions are told apart from fresh ones by their
stamped `stack`.

### LinkedList

### LinkedList / List

A doubly-linked list with efficient operations at both ends. `List` is a built-in alias — `new List()` and `new LinkedList()` are identical. See the **[List (LinkedList)](#list-linkedlist)** section above for the full OOP-style documentation and example with generics and `for` loop traversal.

Namespace-import style for construction (methods are always called on the instance):

```x
import System.utils.Collections

let list = new Collections.LinkedList()

// Add elements
list.add("middle")
list.addFirst("first")
list.addLast("last")

// Access
print(list.getFirst())  // first
print(list.getLast())   // last
print(list.get(1))      // middle

// Remove
list.remove("middle")
let removed = list.removeFirst()

// Utility
print(list.size())
print(list.contains("last"))
list.reverse()
print(list.toArray())
```

### Stack

LIFO (Last-In-First-Out) stack implementation.

```x
import System.utils.Collections.Stack

let Stack<string> history = new Stack<string>()
history.push("first")
history.push("second")
history.push("third")

print(history.peek())    // third
print(history.pop())     // third
print(history.size())    // 2
print(history.isEmpty()) // false
history.clear()
```

**Stack Methods:**

| Method | Description |
|--------|-------------|
| `push(value)` | Pushes value onto the top |
| `pop()` | Removes and returns top value |
| `peek()` | Returns top value without removing |
| `size()` | Returns stack size |
| `isEmpty()` | Returns true if empty |
| `clear()` | Removes all elements |
| `toArray()` | Returns all elements as an array |

### Queue

FIFO (First-In-First-Out) queue implementation.

```x
import System.utils.Collections.Queue

let Queue<string> q = new Queue<string>()
q.enqueue("first")
q.enqueue("second")
q.enqueue("third")

print(q.peek())     // first
print(q.dequeue())  // first
print(q.dequeue())  // second
print(q.size())     // 1
```

**Queue Methods:**

| Method | Description |
|--------|-------------|
| `enqueue(value)` | Adds value to the back |
| `dequeue()` | Removes and returns the front value |
| `peek()` | Returns front value without removing |
| `size()` | Returns queue size |
| `isEmpty()` | Returns true if empty |
| `clear()` | Removes all elements |
| `toArray()` | Returns all elements as an array |

### PriorityQueue

Min-heap based priority queue (smallest element has highest priority):

```x
import System.utils.Collections

let pq = new Collections.PriorityQueue()

pq.enqueue(5)
pq.enqueue(2)
pq.enqueue(8)

print(pq.peek())     // 2
print(pq.dequeue())  // 2
print(pq.dequeue())  // 5
```

**PriorityQueue Methods:**

| Method | Signature | Description |
|--------|-----------|-------------|
| `enqueue` | `enqueue(value)` | Adds value (maintains order) |
| `dequeue` | `dequeue()` | Removes and returns minimum |
| `peek` | `peek()` | Returns minimum without removing |
| `size` | `size()` | Returns queue size |
| `isEmpty` | `isEmpty()` | Checks if empty |
| `clear` | `clear()` | Clears queue |
| `toArray` | `toArray()` | Converts to array |

### Set

A hash set with value semantics for primitives and identity semantics for
objects and arrays (equal-content literals added twice are two members;
the same instance added twice stays one entry):

```x
import System.utils.Collections

let Set<string> names = new Collections.Set()
names.add("pear")
names.add("apple")
names.add("pear")            // duplicate — one entry

print(names.size())          // 2
print(names.has("fig"))      // false
print(names.remove("apple")) // true
print(names)                 // {pear}

let Set<string> more = new Collections.Set()
more.add("apple")
more.add("fig")
print(names.union(more).toArray())        // [apple, fig, pear] — sorted
print(names.intersection(more).toArray()) // []
print(names.difference(more).toArray())   // [pear]

print("pear" in names)       // true — `in` is Set's membership operator
```

**Set Methods:**

| Method | Signature | Description |
|--------|-----------|-------------|
| `add` | `add(value)` | Adds a value (duplicates are ignored) |
| `has` | `has(value)` | Tests membership |
| `remove` | `remove(value)` | Removes a value; `true` when it was there |
| `size` | `size()` | Returns member count |
| `isEmpty` | `isEmpty()` | Checks if empty |
| `clear` | `clear()` | Removes every member |
| `toArray` | `toArray()` | Members as a sorted array |
| `union` | `union(other)` | New set with the members of both |
| `intersection` | `intersection(other)` | Members present in both sets |
| `difference` | `difference(other)` | Members of this set not in `other` |

`new Set()` starts empty and `new Set([1, 2])` seeds from an array — a
non-iterable constructor argument rejects with
`Set.create initial value must be iterable`. Indexing
refuses (`Cannot access index 0: object values are not indexable`) — the
set-like data lives behind `add`/`has`/`toArray`, and `for (let v in set)`
iterates the members. The port keeps insertion order where CPython walks
its hash table, so multi-member iteration order can differ from the
reference (documented divergence; `toArray()` is sorted and comparable).

### Trie

Prefix tree for efficient string operations:

```x
import System.utils.Collections

let trie = new Collections.Trie()

trie.insert("hello")
trie.insert("world")
trie.insert("hey")

print(trie.search("hello"))     // true
print(trie.search("hel"))       // false
print(trie.startsWith("he"))    // true
print(trie.getAllWords())       // [hello, hey, world]
print(trie.size())              // 3

trie.remove("hey")
print(trie.size())              // 2
```

**Trie Methods:**

| Method | Signature | Description |
|--------|-----------|-------------|
| `insert` | `insert(word)` | Inserts a word |
| `search` | `search(word)` | Checks if exact word exists |
| `startsWith` | `startsWith(prefix)` | Checks if any word starts with prefix |
| `remove` | `remove(word)` | Removes a word |
| `size` | `size()` | Returns word count |
| `isEmpty` | `isEmpty()` | Checks if empty |
| `clear` | `clear()` | Clears all words |
| `getAllWords` | `getAllWords()` | Returns all words |

### Running DSA Tests

Comprehensive test suites are available in the `examples/dsa_tests` directory:

```sh
# Run all DSA tests
x run examples/dsa_tests/all_tests.x

# Run individual structure tests
x run examples/dsa_tests/hashmap_test.x
x run examples/dsa_tests/linkedlist_test.x
x run examples/dsa_tests/stack_test.x
x run examples/dsa_tests/queue_test.x
x run examples/dsa_tests/priorityqueue_test.x
x run examples/dsa_tests/trie_test.x
```

### Collections Implementation Status

This checklist covers both what is implemented and what remains. Items added or fixed in the current session are marked **[new]**.

#### Core API styles **[new]** ✅
- [x] OOP instance style — `new Stack()` returns an instance; methods called as `stack.push(x)` (the only style — static calls raise an error, e.g. `'Stack' is a class — construct with 'new Stack()'`)
- [x] Inline import — `import System.utils.Collections.Stack` binds `Stack` directly
- [x] Namespace import — `import System.utils.Collections` then `new Collections.Stack()`
- [x] Full path without import — `new System.utils.Collections.Stack()` always works
- [x] `List` as a built-in alias for `LinkedList` — `new List()` and `new LinkedList()` are identical
- [x] Generic type annotations — `let List<Student> students = new List<Student>()` (hint only, not statically enforced yet)
- [x] Short names globally available — `Stack`, `Queue`, `HashMap`, `LinkedList`, `List`, `PriorityQueue`, `Trie`, `Set` without any import
- [x] Re-importing an already-bound name does not crash — `import System.utils.Collections.Stack` is safe even when `Stack` is already in scope

#### HashMap ✅
- [x] Basic CRUD — `create`, `set`, `get`, `has`, `remove`
- [x] O(1) average-case get/set
- [x] String, number, and boolean key support
- [x] `getOrDefault` — safe access with fallback
- [x] `computeIfAbsent` — lazy initialization
- [x] `computeIfPresent` — conditional update
- [x] Functional operations — `filter`, `map`, `reduce`
- [x] `merge` — combine multiple maps **[fixed: now accepts XCollectionInstance]**
- [x] `putAll` — bulk copy from another map **[fixed: now accepts XCollectionInstance]**
- [x] `keys`, `values`, `entries` views
- [x] `size`, `isEmpty`, `clear`
- [x] Callbacks passed as X functions work correctly **[fixed: list[XFunction] normalized to OverloadedFunction]**

#### LinkedList / List ✅
- [x] OOP dot-call style — `list.add(x)`, `list.getFirst()`, `list.size()` **[new]**
- [x] O(1) insertions at both ends — `addFirst`, `addLast`
- [x] O(1) removals at both ends — `removeFirst`, `removeLast`
- [x] Random access by index — `get(index)`
- [x] Bidirectional access — `getFirst`, `getLast`
- [x] Contains and indexOf
- [x] Reverse in place
- [x] `toArray` conversion
- [x] `clear`
- [x] Create from initial array — `new List([1, 2, 3])`
- [x] Iterator protocol — `for (T item of collection)` iterates the instance directly, no `.toArray()` needed

#### Stack ✅
- [x] OOP dot-call style — `stack.push(x)`, `stack.pop()`, `stack.peek()` **[new]**
- [x] O(1) push and pop
- [x] Peek without removal
- [x] `size`, `isEmpty`, `clear`
- [x] `toArray`
- [x] Create from initial array
- [x] Iterator protocol — `for (T item of collection)` iterates the instance directly

#### Queue ✅
- [x] OOP dot-call style — `queue.enqueue(x)`, `queue.dequeue()` **[new]**
- [x] O(1) enqueue and dequeue
- [x] Peek without removal
- [x] `size`, `isEmpty`, `clear`
- [x] `toArray`
- [x] Create from initial array
- [x] Iterator protocol — `for (T item of collection)` iterates the instance directly

#### PriorityQueue ✅
- [x] OOP dot-call style **[new]**
- [x] Automatic ordering — true binary heap (sift-up on enqueue, sift-down on dequeue)
- [x] Peek at minimum element
- [x] `size`, `isEmpty`, `clear`, `toArray`
- [x] True O(log n) binary heap — the reference uses Python's `heapq`; the port sifts directly (no sort-based enqueue)
- [x] Custom comparator support — `new PriorityQueue((a, b) => a.length - b.length)` re-enters the VM during sift
- [x] Max-heap option — `new PriorityQueue("max")`

#### Trie ✅
- [x] OOP dot-call style **[new]**
- [x] O(k) insert/search (k = word length)
- [x] Exact word search
- [x] Prefix search — `startsWith`
- [x] Get all words
- [x] Remove
- [x] `size`, `isEmpty`, `clear`
- [x] Inline import — `import System.utils.Collections.Trie` **[fixed: no longer crashes on re-declaration]**
- [ ] Wildcard / regex search
- [ ] `getWordsWithPrefix(prefix)` — return only words starting with a given prefix

### Known Bugs Fixed This Session

| Bug | Status |
|-----|--------|
| Interpreter crashed on startup — `_create_wrapper_class` called `VariableDeclaration` with wrong arg count | ✅ Fixed |
| `Stack.create()` / bare short names undefined without import | ✅ Fixed — short names defined globally at startup |
| `import System.utils.Collections.Stack` caused "already declared" error | ✅ Fixed — re-import silently re-binds |
| `new Stack()` returned a raw list, not a callable instance | ✅ Fixed — returns `XCollectionInstance` with bound methods |
| `students.add(x)` style (OOP dot-call) not supported | ✅ Fixed — `_get_member` dispatches on `XCollectionInstance` |
| `HashMap.merge` / `putAll` rejected `XCollectionInstance` args | ✅ Fixed — `_unwrap_collection` normalizes before type check |
| `HashMap.computeIfAbsent/filter/map/reduce` rejected X function callbacks | ✅ Fixed — `_normalize_callable` wraps `list[XFunction]` into `OverloadedFunction` |
| `hashmap_test.x` used `typeof` (JS) instead of `typeOf` (X) | ✅ Fixed in test file |

### Remaining Work (Collections)

- [x] **Iterator protocol** — `for (Student s of students)` iterates the instance directly and the checker types `s` as `Student`
- [x] **True binary heap** for PriorityQueue — sift-up/sift-down, O(log n) enqueue (mirrors the reference's `heapq`)
- [x] **Custom comparator** for PriorityQueue — `new PriorityQueue((a, b) => a.priority - b.priority)`
- [x] **Max-heap** option for PriorityQueue — `new PriorityQueue("max")`
- [x] **Static type enforcement** for generics — type parameters substitute and mismatched arguments are reported
- [ ] **Immutable/frozen variants**
- [ ] **`fromJSON()` reachable from X** for the extended collections (TreeMap/TreeSet/LinkedHashMap/LRUCache) — currently only callable from the Python embedding API
- [ ] **Graph** — adjacency list and matrix representations
- [ ] **BST / AVL / Red-Black tree**
- [ ] **Union-Find (Disjoint Set)**
- [ ] **Bloom Filter**

## Asynchronous functions and threads

### Async/await

Import the asynchronous helpers and mark async functions with `async`, which
comes *after* the return type — exactly like a TypeScript method signature:

```x
import System.concurrent.Async

async string function loadName(string name, integer delayMilliseconds) {
    await Async.delay(delayMilliseconds);
    return name;
}

async any function main() {
    let string ada = await loadName("Ada", 30);
    let string grace = await loadName("Grace", 10);

    print(ada);
    print(grace);
}
```

```output
Ada
Grace
```

**Promise values.** Every `async` function returns a `Promise<T>` value. A
promise displays as `<Pending>` until `await` consumes it; the same binding
then displays as `<Awaited>`. `typeOf` reports `"Promise"`.

```x
async integer function compute(integer n) { return n * 2; }

async any function main() {
    let p = compute(21);
    print(typeOf(p));   // Promise
    print(p);           // <Pending>
    print(await p);     // 42
    print(p);           // <Awaited>
}
```

The annotation may say `Promise<T>` explicitly or just `T` — the two are the
same:

```x
async function loadName(string name) { return "Ada"; }   // call type Promise<string>

Promise<string> function wrap(string name) {             // non-async: returns a promise
    return loadName(name);                               // value, as in TypeScript
}

Promise<{ obj: { string name ; integer age } }> async function loadUser() {
    return { obj: { name: "Ada", age: 36 } };  // mixed record syntax works
}

async function plainName() { return "Grace"; }  // call type is Promise<string>
```

- With `async`, the body is checked against the unwrapped `T` (so
  `Promise<integer> async function outer() { return inner(); }` is fine —
  the returned promise is implicitly awaited). Without `async`, a `Promise<T>`
  function is a normal function that *returns* a promise value (the result of
  calling an async function), exactly as in TypeScript; returning a plain
  value is a type error.
- `await` unwraps a `Promise` and marks it awaited; awaiting a plain
  (non-promise) value yields the value itself, as in JavaScript.
- Returning a promise from an `async` function body is awaited implicitly,
  so promise results flatten one level (JavaScript semantics).
- `typeOf(promiseCall)` is `"Promise"`.
- There is deliberately **no `Promise` constructor and no `.then`/`.catch`**:
  `new Promise(...)`, `p.then(...)`, and `p.catch(...)` are rejected (the
  checker even parses `.catch` — keywords are legal member names — and fails
  at the call with a "did you forget `await`?" style error). Use `async`
  functions and `await`.
- Calling an async function and discarding the result as a plain statement
  raises a runtime error suggesting `await` (or assigning the promise),
  because the work would otherwise be silently dropped.

`Async.all` accepts one array and returns a pending `Promise` that resolves
to the results in input order. `Async.race` resolves to the first result,
`Async.any` to the first fulfilled result (identical in this eager VM), and
`Async.allSettled` to `{status, value}` objects. Since async bodies run
eagerly, these settle already-started work; they do not add parallelism.
`await` is valid only inside an `async` function. The built-in
`sleep(milliseconds)` waits for the specified non-negative number of
milliseconds (inf/NaN durations are rejected). Its API is:

| Method | Signature | Behavior |
| --- | --- | --- |
| `delay` | `delay(milliseconds, result?)` | Sleeps, then returns a pending `Promise` for the optional result, or `null`. |
| `all` | `all(operations)` | Returns a pending `Promise` resolving to every result in input order. |
| `race` | `race(operations)` | Returns a pending `Promise` resolving to the first result. |
| `allSettled` | `allSettled(operations)` | Returns a pending `Promise` of `{status, value}` objects. |
| `any` | `any(operations)` | Returns a pending `Promise` resolving to the first fulfilled result. |
| `sleep` | `sleep(milliseconds)` | Waits for the specified non-negative finite integer/float duration. |

An `async main` runs eagerly; its result is a `Promise`. `await` unwraps a
promise value and passes plain values through, but it does **not** suspend the
current function: the async body has already run before `await` returns. This
is eager promise compatibility, not a full event-loop/microtask scheduler.
`Async.delay` sleeps the current thread. The *type-level* model is TypeScript's `Promise<T>`, but
there is no microtask queue and CPU-heavy X code is not made faster by
`async`.

### Worker threads

The Rust VM is single-threaded: `Thread.start` runs the function immediately
and stores its result or failure for `join`; `async` functions likewise run
eagerly and `await` unwraps their `Promise` value. This preserves the
program-visible worker
API without OS-level parallelism. Use `System.concurrent.Thread` to start an
X function on a worker handle:

```x
import System.concurrent.Thread

integer function add(integer left, integer right) {
    return left + right;
}

function main() {
    let ThreadHandle worker = Thread.start(add, [20, 22]);
    print(worker.join());
}
```

- `Thread.start(function, arguments?)` runs the function immediately. The
  optional second argument is an array; when omitted, the function receives no
  arguments.
- `worker.join()` returns the stored function result.
  `worker.join(timeoutSeconds)` validates the timeout and returns the same
  result because the worker has already completed.
- `worker.isAlive()` is always `false` after `start` in this single-threaded
  implementation.
- A worker failure is reported when `join` is called.

### Locks

`System.concurrent.Lock` is a re-entrant lock handle for coordinating
logical workers (which currently run one at a time):

```x
import System.concurrent.Thread

let integer counter = 0;
let System.concurrent.Lock guard = System.concurrent.Lock();

integer function bump() {
    for (integer i in range(0, 1000)) {
        guard.lock();
        counter = counter + 1;
        guard.unlock();
    }
    return 0;
}

function main() {
    print(guard.isLocked());   // false
    let ThreadHandle a = Thread.start(bump, []);
    let ThreadHandle b = Thread.start(bump, []);
    a.join();
    b.join();
    print(counter);            // 2000 — increments are serialised
    print(guard.isLocked());   // false
}
```

| Method | Signature | Behavior |
| --- | --- | --- |
| `lock` | `lock()` | Acquires the lock and increments the holder count. Re-entrant: each successful lock needs one matching unlock. |
| `tryLock` | `tryLock()` / `tryLock(milliseconds)` | Validates the optional non-negative finite timeout, acquires the lock, and returns `true`. There is no contention in the single-threaded VM, so it always succeeds. |
| `unlock` | `unlock()` | Releases one acquisition. Unlocking when the holder count is zero raises a friendly error (not a host traceback). |
| `isLocked` | `isLocked()` | `true` while the holder count is greater than zero. |

- Creating a lock needs no import beyond the qualified path —
  `System.concurrent.Lock()` works anywhere (import `System.concurrent.Lock`
  to use the short name).
- `typeOf(guard)` is `"Lock"`; printing one yields the stable token `[Lock]`.
- Durations are validated: `tryLock(inf)`/`tryLock(NaN)` report
  `Lock.tryLock duration must be a finite number of milliseconds`.

Worker handles share the same interpreter and object values. Because workers
currently run one at a time, `Lock` mainly preserves the reference API and its
balanced `unlock` checks; it does not add protection for future parallel
execution. Collections have no separate thread-safe wrappers.

## Function arguments

### Rest parameters

The X parameter convention places types before names, so rest parameters are
written as `Type ...name`. A rest parameter must be the final parameter and is
available inside the function as an array:

```x
integer function sum(integer ...values) {
    let integer total = 0;
    for (integer value in values) {
        total += value;
    }
    return total;
}
```

### Optional parameters

Parameters can also be optional by using a default value or a nullable type.
Default expressions are evaluated when the argument is omitted, in the
function's parameter scope, so they can refer to earlier parameters:

```x
User function getUsers(string id = "10001") {
    return User(id);
}

User? function findUser(string? id) {
    if (id == null) {
        return null;
    }
    return User(id);
}

getUsers();       // uses "10001"
getUsers("20002"); // uses "20002"
findUser();       // receives null
findUser("30003");
```

Required parameters must come before optional parameters. A nullable parameter
without a default may be omitted and receives `null`; a parameter with a
default uses that value when omitted.

### General error handling

For unknown failures, a broad catch can inspect the concrete exception name:

```x
try {
    performOperation();
}
catch (Throwable error) {
    print(error.name + ": " + error.message);
}
```

Uncaught division by zero is reported as
`Cannot divide by zero: Division by zero for '/'`.

### Spread values

Spread expands iterable values in array literals and function calls. Object
spread copies fields from an object value; later fields override earlier ones:

```x
let integer[] first = [1, 2];
let integer[] all = [0, ...first, 3];
print(sum(...all));

let object defaults = {name: "Ada", role: "Engineer"};
let object profile = {...defaults, role: "Architect"};
```

Typed arrays validate their elements when initialized or passed to a typed
parameter. Their element type is also enforced by indexed writes and `add()`;
for example, `integer[] values = [1, 2, "name"]` reports the invalid string.

## Decorators

Decorators attach behaviour to a function, class, constructor, or method.
Write `@` and a decorator expression directly above the declaration; the
`decorators` feature (enabled by default) turns them on. Four syntactic forms
are accepted, from a plain lower-case name to a parametrised call on a nested
member path:

```x
function mydecorator(var target) {
    return target;
}

function Mydecorator(var target) {
    return target;
}

function MyDecorator() {
    return (target) => target;
}

@mydecorator                    // 1. lower-case, no parentheses
function greet() {
    return "hi";
}

@Mydecorator                    // 2. capitalised, no parentheses
function save() {
    return "saved";
}

@MyDecorator()                  // 3. with parentheses
function sync() {
    return 1;
}

function main() {
    print(greet());
    print(save());
    print(sync());
}
```

```x
function load_test_cases() {
    return ["a", "b"];
}

class MyDecorator {
    static var foo = {bar: {parametrizedDecorator: (name, cases) => (target) => target}};
}

@MyDecorator.foo.bar.parametrizedDecorator("case", load_test_cases())  // 4. dotted path + arguments
function demo() {
    return 0;
}

function main() {
    print(demo());
}
```

The grammar behind those shapes:

- `@name` — a bare identifier. Capitalisation is purely a naming choice; X is
  case-sensitive, so the spelling must match a declaration in scope.
- `@a.b.c.name` — a dotted member chain. Each segment is an identifier.
- `@decorator(...)` — at most one argument list. Arguments are ordinary
  expressions (literals, arrays, dictionaries, and calls such as
  `load_test_cases()`) evaluated **once when the declaration runs** — that is,
  at program load, before `main` starts. `@dec()()` (two argument lists) is a
  parse error.

### What a custom decorator must do

A decorator is an ordinary function that receives the decorated declaration
and **must return the replacement**. Returning anything that is not a
function (or a class, for class decorators) fails when the declaration loads:

```x
function identity(var target) {
    return target;
}

@identity
function twice(integer n) {
    return n * 2;
}

function main() {
    print(twice(21)); // 42
}
```

For a function, method, or constructor the return value must be a function
(`Decorator for 'f' must return a function`); for a class it must be a class
(`Decorator for class 'Thing' must return a class`). A decorator without a
`return` produces the same error because it returns `null`.

### Wrapping the original

To change what the decorated function does, return an arrow function that
closes over the value you received (X has no anonymous `function`
expressions, so arrows are the tool for wrappers):

```x
function logged(var target) {
    return (a, b) => {
        print("calling add(" + a + ", " + b + ")");
        return target(a, b);
    };
}

@logged
function add(integer a, integer b) {
    return a + b;
}

function main() {
    print(add(2, 3)); // calling add(2, 3) then 5
}
```

### Parametrised decorators (factories)

`@dec(args...)` evaluates `dec(args...)` first and uses whatever it returns
as the decorator. A function that returns the real decorator is therefore a
factory — and because arguments are evaluated at load time, the factory runs
once, before `main`:

```x
function load_test_cases() {
    return ["login", "checkout"];
}

function suite(string name, string[] cases) {
    return (target) => {
        print("running " + name + " (" + cases.length + " cases)");
        return target;
    };
}

@suite("smoke", load_test_cases())
function example() {
    return "ok";
}

function main() {
    print(example()); // running smoke (2 cases), then ok
}
```

### Dotted paths

The chain can resolve through static class fields, static class methods, and
namespace members. Class fields need an explicit type — use `var` for
dictionaries — and class methods need an explicit return type. This is the
full parametrised form:

```x
function load_test_cases() {
    return ["a", "b"];
}

class MyDecorator {
    static var foo = {bar: {parametrizedDecorator: (name, cases) => (target) => {
        print("suite " + name + " with " + cases.length + " cases");
        return target;
    }}};
}

@MyDecorator.foo.bar.parametrizedDecorator("case", load_test_cases())
function demo() {
    return 0;
}

function main() {
    print(demo()); // suite case with 2 cases, then 0
}
```

Namespaces work the same way:

```x
namespace Suite {
    function parametrized(string name) {
        return (target) => {
            print("checking " + name);
            return target;
        };
    }
}

@Suite.parametrized("case")
function demo() {
    return 0;
}

function main() {
    print(demo()); // checking case, then 0
}
```

### Placement

Decorators may appear above a top-level `function` (including `async`
functions), above a `class`, and above methods and constructors inside a
class — the decorator line comes before `public`, `static`, and the other
modifiers:

```x
function deco(var target) {
    return target;
}

class Widget {
    @deco
    public Widget() {}

    @deco
    public integer count() {
        return 1;
    }

    @deco
    static integer total() {
        return 2;
    }
}

function main() {
    print(new Widget().count()); // 1
    print(Widget.total());       // 2
}
```

Enums, type aliases, and variables do not accept decorators and raise a
parse error such as `Enum decorators are not implemented yet` or
`Variable decorators are not implemented yet`.

### Stacking

Several decorators may stack; they are applied bottom-up, so the one closest
to the declaration runs first:

```x
function audit(var target) {
    print("audit applies");
    return target;
}

function memoize(var target) {
    print("memoize applies");
    return target;
}

@audit
@memoize
function compute() {
    return 42;
}

function main() {
    print(compute());
    // memoize applies
    // audit applies
    // 42
}
```

### The built-in `@trace`

With the `decorators` feature enabled, `trace` is predefined: it flags a
function so every call logs `Calling <name>`, and flags a class so every
construction logs `Constructing <name>`:

```x
@trace
function greet() {
    return "hello";
}

@trace
class Greeter {
    public Greeter() {}
}

function main() {
    print(greet()); // Calling greet, hello
    let g = new Greeter(); // Constructing Greeter
    print("built");
}
```

Common mistakes and the exact failures they produce:

- Decorator name not in scope — `Name 'nope' is not defined`.
- Using a plain function where a factory is needed (`@Logged()` with
  `function Logged(var target)`) — `No overload of 'Logged' accepts 0
  argument(s)`.
- Forgetting to return the target — `Decorator for 'f' must return a
  function` or `Decorator for class 'Thing' must return a class`.
- Decorating an enum or a variable — a parse error, see Placement above.

A larger, fully commented example combining factories with arguments,
stateful `memoize` caching, validation guards, multi-argument wrappers,
load-time side effects, stacking order, composing one decorator out of
another (`@retry` over `@flaky`), method decorators, and class decorators
lives in
[`examples/decorators/complex.x`](./examples/decorators/complex.x):

```sh
x run examples/decorators/complex.x
```

## Strings, templates, and print

Single- and double-quoted strings remain single-line strings. Backticks create
multiline template literals. Interpolations contain X expressions, including
calls and arithmetic; calls are evaluated from left to right. Double braces
(`{{` and `}}`) produce literal braces. Interpolation is expression-based, so
it does not accept statement blocks.

`print` accepts zero or more comma-separated expressions. Each argument is
stringified and joined with one space; `+` concatenates values within an
argument:

```x
let string name = "Maya";
print("My Name " + "is", name); // My Name is Maya
print(`Hello {name}, the result is {1 + 2}.`);
print(`A multiline template:
line two has {name}.`);
```

Run the complete example with:

```sh
x run examples/templates_and_print.x
```

## Loops

Three loop forms plus the iterating pair. `break` leaves the nearest loop,
`continue` starts the next iteration.

```x loops.x
function main() {
    for (let i = 0; i < 3; i = i + 1) {
        print("tick", i);
    }

    let remaining = 2;
    while (remaining > 0) {
        print("wait", remaining);
        remaining = remaining - 1;
    }

    for (let step of ["start", "stop"]) {
        print(step);
    }
}
```

```output
tick 0
tick 1
tick 2
wait 2
wait 1
start
stop
```

`do ... while` runs the body at least once; `for ... in` walks an object's
keys, an array's elements, or a range's values:

```x iteration.x
function main() {
    let integer n = 0;
    do {
        print("do", n);
        n = n + 1;
    } while (n < 2);

    for (let k in {a: 1, b: 2}) {
        print("in", k);
    }

    for (let v in ["x", "y"]) {
        print("v", v);
    }
}
```

```output
do 0
do 1
in a
in b
v x
v y
```

`range(start, end, step)` is an end-exclusive range you can iterate — it
prints as `range(0, 5)` because it is a lazy sequence, not an array. It is
finite-only: bounds and step must be integers, so `range(1, Math.Infinity)`
is rejected instead of creating an unbounded sequence:

```x range.x
function main() {
    print(range(0, 5));
    for (let i of range(0, 6, 2)) {
        print("r", i);
    }
}
```

```output
range(0, 5)
r 0
r 2
r 4
```

Because `for ... in` over an object walks a snapshot of the keys, deleting
inside the loop is safe.

`for ... of` iterates the *values* of arrays, strings, ranges, and the
collection classes directly — no `.toArray()` call needed — and the checker
infers the element type from what is being iterated, so the annotation in
`for (Student s of students)` really is `Student`:

```x for-of-collections.x
import System.utils.Collections.LinkedList

function main() {
    let names = new LinkedList();
    names.add("Ada");
    names.add("Grace");

    for (string name of names) {
        print(name);
    }

    for (string key of {a: 1, b: 2}) {
        print(key);   // object keys: a, b
    }
}
```

```output
Ada
Grace
a
b
```

`for ... in` works the same way over a range — it yields the values:

```x for-in-range.x
function main() {
    for (let i in range(0, 3)) {
        print("in", i);
    }
}
```

```output
in 0
in 1
in 2
```

`break` leaves the nearest loop early and `continue` skips to the next
iteration:

```x break-continue.x
function main() {
    for (let i = 0; i < 5; i = i + 1) {
        if (i == 2) {
            continue;
        }
        if (i == 4) {
            break;
        }
        print("i", i);
    }

    let integer first = -1;
    for (let n of range(1, 100)) {
        if (n > 10) {
            first = n;
            break;
        }
    }
    print(first);
}
```

```output
i 0
i 1
i 3
11
```

## Switch statements

`switch` runs case bodies starting from the first `case` whose value equals
the scrutinee, then continues through every following body to the closing
brace. Each body is a block — `case` and `default` require `{ ... }`:

```x
function main() {
    let integer code = 2;
    switch (code) {
        case 1: {
            print("one");
        }
        case 2: {
            print("two");
        }
        default: {
            print("other");
        }
    }
    print("after");
}
// two
// other
// after
```

The rules, each covered by the test suite:

- Scanning is **positional**: execution starts at the first matching `case`,
  or at `default` when `default` appears first. A `default` placed before the
  matching case therefore wins, and a later matching case still runs its body
  after the default's body.
- From the start point, execution **falls through to the end** of the switch —
  every following body runs, including `default`. Order cases so the likely
  match comes last, or accept the fallthrough.
- There is no switch-level `break`. `break` only ever leaves a **loop**, so
  `break` directly inside a switch fails at runtime with
  `'break' used outside of a loop`. Inside a loop, `break` in a switch case
  exits the enclosing loop — that is the only early exit.
- Case values are ordinary expressions, compared with exact type matching
  (`1.0` does not match `1`). With no match and no `default`, nothing runs.

Bodies nest arbitrarily deep. This six-level example and its fallthrough
output are pinned by the test suite:

```x
function main() {
    let integer a = 1;
    let integer b = 6;
    switch (a) {
        case 1: {
            print("level 1");
            switch (b) {
                case 6: {
                    print("level 2");
                    switch (b) {
                        case 6: {
                            print("level 3");
                        }
                        default: { print("inner other"); }
                    }
                }
                default: { print("mid other"); }
            }
        }
        default: { print("outer other"); }
    }
}
// level 1
// level 2
// level 3
// inner other
// mid other
// outer other
```

To stop early, wrap the switch in a loop and break the loop:

```x
function main() {
    let integer result = 0;
    for (let i = 0; i < 5; i = i + 1) {
        switch (i) {
            case 3: { result = 100; break; }
            default: { result = i; }
        }
    }
    print(result); // 100
}
```

## Runnable examples

### Queue and language-feature demo

```sh
x run examples/queue_tests.x Alice
```

The project in `examples/queue/` and `examples/queue_tests.x` demonstrates
multi-file grouped imports, a generic queue class, enums, command-line
arguments, iterable loops, `range` loops, `while`, and exception handling. It
runs checks for FIFO order, peek, size, empty state, and dequeue-on-empty.

### File system demo

```sh
x run examples/filesystem_demo.x
```

The demo creates `build/filesystem-demo/notes.txt`, writes and appends text,
reads and lists it, then removes the file and its now-empty directory. The
`build/` directory is ignored by Git.

### Password-protected file vault

```sh
x run examples/file_vault/file_vault.x split archive.tar --pieces 8
x run examples/file_vault/file_vault.x split archive.tar --pieces 8 --shred
x run examples/file_vault/file_vault.x info archive.tar.xvault.json
x run examples/file_vault/file_vault.x merge archive.tar.xvault.json
```

[`examples/file_vault/`](./examples/file_vault/) splits a file or folder into N
encrypted pieces plus an authenticated JSON manifest, then verifies and merges
them back with the same password. It streams through bounded
`readBytes`/`appendBytes` chunks, so multi-gigabyte inputs do not have to fit in
memory, and it encrypts pieces with `System.concurrent.Thread` workers (bounded
by `--workers`). The manifest records the PBKDF2-HMAC-SHA-256 salt/iterations,
the AES-256-CTR nonce, the original name/kind/size, folder entries and empty
directories, per-piece lengths and HMAC tags, and a manifest MAC. Pass
`--shred` to overwrite the original file or folder with random bytes (default
three passes, tune with `--shred-passes`) and unlink it only after the vault is
written; this is best-effort, since copy-on-write, journaling, snapshots, and
SSD wear-levelling can retain old blocks. A wrong password, a missing piece, or
a modified byte fails the merge and removes the partial plaintext. See
[`examples/file_vault/README.md`](./examples/file_vault/README.md) for the
format, the worker model, and security notes.

### HTTP fetch demo

```sh
x run examples/fetch_demo.x
```

The demo awaits `fetch("https://example.com/")` with a custom `userAgent`
and prints the status, content type, and body size. When the network is
unavailable the same program reports the `HttpException` and still runs its
`finally` block — see [HTTP client](#http-client-systemionetworkhttp).

### Object-oriented, rest/spread, async, and threading demos

```sh
x run examples/oop_demo.x
x run examples/rest_spread_demo.x
x run examples/async_demo.x
x run examples/async_eager_demo.x
x run examples/async_batch_pipeline.x
x run examples/thread_demo.x
x run examples/lock_demo.x
x run examples/thread_race_pipeline.x
```

These examples demonstrate `new`, overloaded constructor dispatch, explicit
`super` calls, rest/spread parameters and values, eager async/await and
combinators, serialized `Thread.start` worker handles, and the re-entrant
`System.concurrent.Lock` guard. The two long pipeline examples include
unsynchronized shared-counter paths that would race in a truly parallel
runtime; the VM is single-threaded, so workers and async bodies run eagerly
and the output is deterministic until real parallelism lands.

The multi-file [payment project](./examples/payment_project/) exercises the
whole object model in one runnable program: an `interface` (`Gateway`), an
`abstract class` (`AbstractPayment` with abstract `makePayment` and concrete
`configurePaymentGateway`), `private` fields holding configuration read from
the project `.env` file, `extends`/`super` constructor chaining,
`virtual`/`override` dispatch, a `static` registry counter, a `final` class,
a custom `Exception` thrown and caught, an `enum` status, and polymorphic
`for ... of` iteration over mixed subclasses:

```sh
x run examples/payment_project/main.x
x check examples/payment_project/main.x
```

Copy `examples/payment_project/.env.example` to
`examples/payment_project/.env` to feed the demo credentials through the
loader; the program runs with safe fallback values either way.

The multi-file [banking platform](./examples/banking_platform/) is a
Java-to-X translation of a Spring-flavoured codebase: a five-level-deep
nested `PlatformConfig` hierarchy built with explicit getters, generic
interfaces (`EventHandler<E, C>`, `ProcessingStage<I, O>`, `Box`-style
hints), interface-typed arrays, a composition-root `TransactionConfiguration`
in place of `@Configuration`, and top-level `async` functions standing in
for `CompletionStage` results. Its README documents every adaptation
(`HashMap` instead of `Map`, underscore-prefixed backing fields where Java
records clash with X's no-field/method-name-clash rule, backtick string
interpolation, and more).

```sh
x run examples/banking_platform/main.x
```

## Interpreter architecture

The execution pipeline is:

```text
CLI arguments and x.toml
  -> configuration validates feature switches and run profiles
  -> ModuleLoader resolves project imports and built-in modules
  -> Lexer produces positioned tokens
  -> Parser produces AST declarations, statements, and expressions
  -> Interpreter registers functions, classes, and enums in environments
  -> Evaluator executes statements and expressions
  -> Runtime values enforce class access rules and model functions, classes,
     instances, enums, and threads
  -> diagnostics render source locations and caret excerpts on failure
```

Configuration parsing and feature defaults live in `xlang/config.py`; terminal
diagnostics live in `xlang/diagnostics.py`. The AST is defined in
`xlang/ast_nodes.py`; tokenization and grammar parsing
live in `xlang/lexer.py` and `xlang/parser.py`; import resolution lives in
`xlang/module_loader.py`; evaluation and built-ins live in
`xlang/runtime.py`; command handling lives in `xlang/cli.py`.

Runtime scopes are chained `Environment` objects. Namespace and class scopes
are nested environments, allowing qualified access such as `App.Models.User`
and `Container.Item`. Function calls create a new
scope whose parent is the function's defining environment, implementing
lexical name lookup. Class construction allocates an instance, initializes
parent fields before child fields, then selects and invokes the matching
constructor. A derived constructor calls `super(arguments...)` explicitly to
run a parent constructor. `super.method()` resolves to a parent implementation.

Loader-built programs execute with one top-level `Environment` per source
file: the module loader records what each file's imports bind
(`Program.import_bindings`) and the order in which files completed
(`Program.modules`), and the interpreter runs them dependencies-first with
every module environment chained to the builtins. A file's own declarations
and its import bindings land in that file's environment, so two files may
declare the same top-level name without colliding, an imported function
still resolves its own module's helpers through its closure, and sibling
declarations stay private to their file at runtime — the type checker's
per-file visibility and the runtime scope now agree. Programs built by hand
(the REPL) keep the single flat scope.

The Rust VM is single-threaded. Async functions compile like ordinary
functions and run eagerly, `await` unwraps their `Promise` value (marking it
awaited), `Async.delay` sleeps the current thread, and `Thread.start` runs the
worker eagerly and stores its outcome for `join`.
`Lock` tracks holders so `isLocked` and unbalanced `unlock` still behave like
the reference. This is observable compatibility, not a parallelism or
memory-safety model.

## Documentation site and browser playground

`docs-site/` is a static website (no build step) whose playground runs the
**real** Rust lexer/parser/compiler/VM (`src/`) compiled to WebAssembly
(`docs-site/xrs.wasm`). Because the playground `fetch`es that wasm binary
and loads a module Web Worker, it must be served over **HTTP** — opening
the files with `file://` will not work. Serve the repository root with any
static server:

```sh
python3 -m http.server 8080
```

Then open the docs at `http://127.0.0.1:8080/docs-site/` and the playground at
`http://127.0.0.1:8080/docs-site/playground.html`. The docs shell is plain
HTML/CSS/JS (no build step); the playground uses a **vendored** Monaco editor,
a **vendored Xterm.js terminal** for the output pane with an interactive `x>`
command prompt (Tab completion and dim inline suggestions), and the committed
wasm binary. Release notes live at
`http://127.0.0.1:8080/docs-site/?page=about/changelog.md` (source:
`docs-site/about/changelog.md`). The wasm binary does need a rebuild after
changing anything under `src/`:

```sh
cargo build --release --target wasm32-unknown-unknown --lib
cp target/wasm32-unknown-unknown/release/x_lang.wasm docs-site/xrs.wasm
```

The worker fetches `xrs.wasm` with `cache: "no-store"`, so the next page
reload always fetches the new interpreter. Skipping the rebuild means the
browser silently runs the old code; CI's **Playground WebAssembly matches current source**
job `cmp`s a fresh build against the committed file and fails when they differ
(release builds are byte-reproducible for the toolchain pinned in
`rust-toolchain.toml`).
See `docs-site/README.md` for the full pipeline.

The site is published to GitHub Pages by
`.github/workflows/deploy-docs.yml`, which uploads `docs-site/` as the Pages
artifact. GitHub Pages' branch-based picker only offers `/` or `/docs`, so
`docs-site/` is not selectable there — the Actions deploy is what ships the
folder and its WebAssembly playground. Enable it once under **Settings → Pages
→ Source = GitHub Actions**. The deployed site lives at
<https://thisismayuresh.github.io/x-lang/> (playground:
<https://thisismayuresh.github.io/x-lang/playground.html>).

## Tests

The test suite lives in two places: unit tests sit beside the modules they
cover (`#[cfg(test)]` under `src/`), and `tests/` holds the integration
suites — `tests/api.rs` exercises the embedding API end to end (run files,
diagnostics, multi-file merge, JSON encoding) and `tests/examples.rs`
golden-parses every program under `examples/`. One command runs everything:

```sh
cargo test --release
```

The release suite currently contains **3,492 tests** (3,488 passing,
4 ignored), including generated expression matrices for numbers, strings,
arrays, nullish/object behaviour, and Math/type operations.

### Continuous integration

`.github/workflows/tests.yml` runs on every push and pull request to
`development` and `main` with three jobs:

- **cargo test**: the full suite above.
- **Playground WebAssembly matches current source**: rebuilds the wasm library with
  `cargo build --release --target wasm32-unknown-unknown --lib` and `cmp`s
  it against the committed `docs-site/xrs.wasm`, then verifies the
  committed binary exposes the worker's C-ABI exports
  (`xrs_execute`, `xrs_format`, …). A stale committed wasm fails the check,
  so the browser playground can never silently run an old interpreter.
- **docs-site JS syntax**: `node --check` over every authored `.js` file,
  skipping the vendored `monaco/` tree.

Docs are deployed separately by `.github/workflows/deploy-docs.yml`.

## Feature examples

Runnable feature examples are organized by topic:

```text
examples/
├── aadhar/main.x
├── configuration/configured_args.x
├── control_flow/main.x
├── control_flow/main_file.x
├── decorators/trace.x
├── exceptions/try_catch_finally.x
├── exceptions/try_with_resources.x
├── namespaces/nested_classes.x
├── objects/destructuring.x
├── pattern_matching/match.x
├── settings_types/main.x
└── payment_project/main.x
```

For example:

```sh
x run examples/aadhar/main.x
x run examples/control_flow/main_file.x
x run examples/decorators/trace.x
x run examples/exceptions/try_catch_finally.x
x run examples/exceptions/try_with_resources.x
x run examples/filesystem_async_demo.x
x run examples/namespaces/nested_classes.x
x run examples/objects/destructuring.x
x run examples/pattern_matching/match.x
x run examples/settings_types/main.x
x run examples/payment_project/main.x
x run --profile feature-tour examples/configuration/configured_args.x
```

The [`examples/settings_types/`](./examples/settings_types/) project declares
types in one file, imports them into a second, and uses them from a third — the
X equivalent of a TypeScript `export type`/`export const` settings module. The
shared key type is a union of string literals (`type SettingsKey = "theme" |
"backup_interval_min" | "last_backup_at"`), the defaults object uses the
`object<SettingsKey, string>` form, and the middle file exposes a generic
lookup, `lookup<KeyT, ValueT>(object<KeyT, ValueT> store, KeyT key)`, next to
the concrete settings helpers.

The [`examples/dsa/`](./examples/dsa/README.md) folder contains 20 standalone
algorithm demonstrations grouped by common interview patterns, including
sliding windows, two pointers, binary search, stacks, recursion, matrix
traversal, and string encoding. Each `.x` file can be run independently.

`Object` currently operates on X object literals and dictionaries. Object
literals support identifier/string keys plus integer and float keys
(`{ 200: "a" }`, accessed as `m.200` or `m[200]` — integer and string keys
are distinct: `m[200]` and `m["200"]` are different entries), shorthand
properties, and spread; computed keys, symbols,
prototypes, getters/setters, and anonymous methods are not implemented.
Destructuring supports nested array/object bindings, defaults
in declarations, rest bindings, and variable-target assignment. It does not yet
support computed property targets or every JavaScript destructuring edge case.
ASI is statement-boundary insertion, not a complete ECMAScript parser rule
engine; semicolons remain necessary in classic `for` headers, and ambiguous
leading `[`/`(` continuations should be explicitly separated.

## Access control, final classes, and error reporting

Access modifiers are enforced by the type checker and the interpreter, not
just recorded as documentation. Members with no access modifier default to
public. Private and protected reads, writes, method lookups, and static
members follow the class rules above. `internal` is rejected because this
prototype does not yet have isolated module boundaries.

`final class` is checked when classes are registered; extending one fails
before `main` runs. Lexer, parser, type, runtime, and TOML configuration
errors use source-aware terminal diagnostics with file, line, column, the
relevant source line, and a caret, and type errors can add `= note:` and
`= help:` lines as shown above. Color is automatic for interactive terminals;
use `--color always`, `--color never`, or `NO_COLOR` to control it.

The following examples are deliberately invalid and demonstrate failure
output (`private_access.x`, `final_class_extension.x`, and `runtime_error.x`
are now rejected as type errors before the program starts):

```sh
x run examples/errors/private_access.x
x run examples/errors/final_class_extension.x
x run examples/errors/runtime_error.x
x check examples/errors/syntax_error.x
x check examples/errors/typed_array.x
```

## DSA examples and computational expressiveness

I’ve tried solving 20 data-structures-and-algorithms problems in X to show how
the language’s functions, loops, conditionals, arrays, objects, recursion, and
mutable state work together on practical problems. The collection includes
the longest substring without repeating characters, Container With Most
Water, and run-length encoding/decoding (`aaab` to `a3b`).

Browse the [DSA examples and pattern guide](./examples/dsa/README.md), then
run an individual problem from the repository root, for example:

```sh
x run examples/dsa/05_longest_unique_substring.x
x run examples/dsa/07_container_most_water.x
x run examples/dsa/20_run_length_codec.x
```

These programs are a hands-on demonstration of X's general-purpose
computational expressiveness and its Turing-completeness goal; the examples
themselves are not a formal proof of Turing completeness. The current Python
interpreter remains subject to practical memory, recursion, and execution-time
limits.

Strings are indexable and expose `.length`. Indexing counts Unicode code
points and accepts non-negative offsets only; a negative or otherwise
out-of-range index reports a runtime error, so the last character is
`text[text.length - 1]`. It does not count grapheme clusters, and this
differs from JavaScript's UTF-16 code-unit indexing for some characters.

## Security

X is a local scripting language: an X program can do anything the user
running it can do (read and write files through `System.io.FileSystem`, make
network requests, spawn threads). Treat running untrusted X code like running
an untrusted binary — use the browser playground (WebAssembly sandbox: no
`FileSystem`, no network, no OS threads are compiled into `xrs.wasm`) or a
container for untrusted input. Within that model the interpreter itself is
hardened, and the test suite pins each property:

- **No escape into the host runtime.** There is no `eval`, `exec`,
  `compile`, `Function` constructor, `open`, `globals`, `getattr`, or
  `__import__` — every Python entry point is `Name ... is not defined`.
  Dunder access (`().__class__`, `"x".__class__`, `o.__dict__`) is rejected
  by the parser or member resolution; tuple literals do not parse.
- **Import sandbox.** Imports resolve only to `.x` files inside the project;
  `import os`, `import subprocess`, absolute paths (`/etc/passwd`), and
  parent traversal (`../../secret`) are parse errors or "source file does
  not exist" errors.
- **No interpreter internals in output.** Printing functions, builtins,
  handles, or promises yields stable tokens (`[function greet]`, `[Lock]`,
  `[ThreadHandle]`, `[Promise]`) — never Python `repr`s with memory
  addresses or internal method names.
- **Resource limits fail cleanly.** Deep recursion, over-long strings
  (`MAX_STRING_LENGTH`), and over-deep source nesting raise X errors
  ("the program nests too deeply") rather than Python tracebacks. JSON
  input is depth-capped (`MAX_JSON_PARSE_DEPTH`, 500) at every entry
  point — `JSON.parse`, `response.json()`, and `fromJSON`/`from_json` —
  so hostile documents are rejected deterministically regardless of the
  host's stack or Python version; `Math.pow` overflow reports
  `math range error`; `sleep`/`tryLock` durations must be finite
  (`inf`/`NaN` are rejected).
- **Injection surfaces.** Null bytes cannot enter string or template
  literals — the `\0` escape is a parse error and a raw null byte in source
  is rejected by the lexer; `\r\n` inside strings stays data; exception
  messages and stack displays are X-level (no Python frames leak).
- **Equality.** `==` is JavaScript-loose (`1 == "1"`, `0 == ""` are `true`)
  — security-sensitive checks (tokens, roles, input validation) must use
  `===`, which also rejects `null === undefined`.

## Milestones

Development runs as two milestones. Milestone 1 has landed, so every item
under it is ticked; Milestone 2 stays unticked until it ships.

- [x] **Milestone 1 — production-grade hardening**
  - [x] Per-file module scopes: every source file executes with its own
    top-level environment, so imports expose exactly what they name
  - [x] `parseFloat`, `parseInt`, and `JSON.parse` builtins
  - [x] `typeOf` reports `function` for class and interface values
  - [x] `??` nullish coalescing
  - [x] Nullable (`string?`) and union (`A | B`) types
  - [x] `System.concurrent.Lock` reentrant mutex
  - [x] TypeScript-style `Promise<T>` async/await — no `Promise`
    constructor, no `.then`/`.catch`
  - [x] Generic type-parameter enforcement
  - [x] `for ... of` over collections with element-type inference
  - [x] Security hardening (lexer, printing, durations, literals) —
    covered by the Rust test suite
  - [x] The showcase passes `x check --feature strict_typing=on`
  - [x] Editor completions and hovers for every new feature, in the VS Code
    server and the playground catalog
  - [x] The `examples/aadhar/` try-with-resources CSV generator
  - [x] Documentation, changelog, and a rebuilt WebAssembly wheel for the
    playground
- [ ] **Milestone 2 — self-hosting: bootstrap X in itself**

Possible later directions — may or may not happen, nothing here is
committed:

- **`x-server`: an HTTP/QUIC server written in X**
- **Native Rust core** (bytecode VM later): replace the Python host so X
  runs without Python installed

## Current limitations

The specification includes features beyond this prototype. These are the
remaining implementation goals and documented constraints:

### Language / Compiler

- [ ] Native or bytecode compilation — `build` validates syntax, imports, and
  types, then reports that no executable was produced
- [ ] Automatic type narrowing — `if (x == null)` does not yet refine the
  type of `x` inside the branch (use `??`, `?.`, or an explicit annotation)
- [ ] Inline `record{...}` annotations are checked structurally rather than
  nominally (named `type X = record {...}` aliases are nominal)
- Interfaces have no TypeScript-style `[key: number]: T` *source* syntax —
  declare the map as a [map interface](#map-interfaces)
  (`interface Participants { integer key { ... } }`) or as an alias over the
  builtin: `type Participants = object<integer, IParticipant>`
- [ ] True parallel threads, atomics, thread-safe collection wrappers, and
  task cancellation — `Thread.start`, `Lock`, and `Promise<T>` async exist,
  but workers run serially and there are no lock-free primitives or
  `AbortController`-style cancellation yet
- [ ] A broader standard library beyond the built-ins documented here

### Collections (see full list in [Collections Implementation Status](#collections-implementation-status))

- [ ] True O(log n) binary heap for PriorityQueue
- [ ] Custom comparator and max-heap for PriorityQueue
- [ ] TreeMap/TreeSet, LinkedHashMap, LRU Cache
- [ ] Thread-safe collection wrappers
- [ ] Serialization round-trip (`toJSON` / `fromJSON`)

### Known correctness edges

- `&&` and `||` always produce a boolean (`0 || "x"` is `true`, not `"x"`),
  unlike JavaScript's operand-returning operators — conditions themselves do
  accept truthy values (see the documentation site's truthiness table)
- `/` performs floating-point division — code needing an integer index must ensure the calculation is integral
- String indexing counts Unicode code points, not grapheme clusters or UTF-16 code units
- Parser recovery reports multiple recoverable errors but malformed constructs can prevent discovery of later errors; runtime failures stop at the first failure
- Recursive algorithms (flood fill, deep trees) can hit Python's default recursion limit on large inputs
- The run-length codec example is intended for letter-only input, not a general-purpose escaping format

### Fixed: `import B.greet` no longer exposes the whole module scope

**Status:** fixed. A member import (`import lib.greet`) now binds only the
declaration it names. Sibling declarations of the imported module are no
longer visible in the importing file; using one is a type error that suggests
the exact import line to add:

```text
$ x check app.x
error: Name 'Marker' is not defined in this module
 --> app.x:3:1
  |
3 | interface Marker {
  | ^ Name 'Marker' is not defined in this module
  |
  = help: add `import lib.Marker`
```

Whole-module (`import lib`), grouped (`import lib.{A, B as C}`), alias
(`import lib.A as X`), and wildcard (`import lib.*`) imports behave as
before: they expose exactly what they name. Enum and interface names imported
by any form are types, not values — `print(Gender)` reports
`Enum 'Gender' is a type, not a value`, while `typeOf(Gender)` and
`Gender.MALE` are accepted. The runtime now agrees with the checker: every
source file executes with its own top-level environment (see
[Interpreter architecture](#interpreter-architecture)), so sibling
declarations are invisible across files at runtime too — calling an
unimported helper raises `Name 'greet' is not defined` instead of silently
working. Because bindings no longer land in one shared global scope, two
files may declare the same top-level name: `examples/main.x` and each
module it imports can have their own `interface Serializable` with no
`'Serializable' is already declared` crash. Helpers used by an imported
function still resolve through that function's defining module, so
isolation never breaks a module's own private state.

Historical note: this used to be an open limitation — the loader flattened
every imported module's declarations into the importer, so `import
main_tests.greet` also pulled in `main_tests`' interfaces, classes, and
helpers, colliding with any same-named local declaration. The first fix
recorded per-module visibility in the loader and enforced it in the
checker; the runtime side was completed afterwards by executing each file
in its own environment (`Program.modules`, `Program.import_bindings`)
instead of hoisting everything into one shared scope. Re-importing a module
now simply re-binds it in place of raising.

The detailed syntax proposal is in [Draft.md](./Draft.md). Where the interpreter
behavior is narrower than that draft, this README describes what can currently
be relied upon.

## Editor support (VS Code)

The language implementation (`src/` — lexer, parser, compiler, VM, formatter)
is Rust, and the browser playground runs it via WebAssembly. The VS Code
extension's language server is **also Rust now**: the `xlsp` binary built
from this repository (`cargo build --release --bin xlsp`, sources under
`src/lsp/`, entry `src/bin/xlsp.rs`) speaks LSP over stdio. The old Python
server (`vscode-xlang/server/server.py`, pygls) has been removed. TextMate
syntax highlighting in the extension is grammar-only and unaffected.

A bundled extension in [`vscode-xlang/`](./vscode-xlang/) provides syntax
highlighting, real-time diagnostics, completions, hover, go-to-definition,
Find All References, import quick fixes and formatting for `.x` files.
Install it as `xlang.xlang` and it activates automatically when you open any
`.x` file — no manual step, and nothing to re-do after a reboot. The
[VS Code extension architecture](docs-site/about/vscode-extension.md) page
compares the removed Python/pygls server with the current Rust `xlsp`:
process diagrams, request flow, feature parity, and the migration map.

Editor diagnostics come from the same `Lexer` → `Parser` → `compiler::compile`
pipeline behind `x check`, with error recovery so one bad line does not hide
the rest of the file. The nearest `x.toml` supplies `type_checker` and
`strict_typing`, and explicit `xlang.enableTypeChecking` /
`xlang.strictTyping` settings override it. Diagnostics and references are
single-file; go-to-definition and member completion follow direct imports,
and exported names from sibling modules are offered with auto-import edits.

Completions cover keywords, built-ins and snippets (the static catalog
shared with the playground), every declaration in the current document, and
type-aware `receiver.` members — after `let p = new Point();` the popup for
`p.` lists `Point`'s fields and methods, and `new HashMap()` gets the real
instance methods from the shared catalog. After `import ` the popup offers
the standard library paths and sibling `.x` module basenames. Hover shows
declaration details; Go to Definition and Find All References resolve within
the current file; `textDocument/formatting` runs the repository's formatter.

The extension spawns `xlsp` at startup. Resolution order for the binary:
`xlang.serverPath` setting → bundled `server/xlsp` → workspace
`target/release/xlsp` → `target/debug/xlsp` → `vscode-xlang/server/xlsp` →
the repository target one level above the extension → `PATH`. After editing
the server or the extension, rebuild, bundle the native server, repackage
and reload:

```sh
cargo build --release --bin xlsp
cd vscode-xlang
npm run bundle-server          # copies target/release/xlsp -> server/xlsp
npm run compile
npx --yes @vscode/vsce package --allow-missing-repository --skip-license \
    -o /tmp/opencode/xlang-0.1.7.vsix
code --install-extension /tmp/opencode/xlang-0.1.7.vsix --force
```

The packaged `.vsix` embeds the platform-specific `xlsp`, so a fresh install
works without a toolchain; build/bundle on each target OS (or set
`xlang.serverPath` / put `xlsp` on `PATH`).

Then `Ctrl/Cmd+Shift+P` → **Developer: Reload Window**. The reload is what
makes VS Code drop the old server process and start the new one; without it
the editor keeps running the copy it launched with. While developing you can
skip packaging entirely: open `vscode-xlang/` and press `F5` to launch an
Extension Development Host against the source tree.

See **[`vscode-xlang/README.md`](./vscode-xlang/README.md)** for the full
report: architecture, how the grammar and the server fit together, how to
rebuild them, and the current limitations (single-file analysis, no cross-file
imports in diagnostics, word-based Find All References).

**[`INTROSPECTION.md`](./INTROSPECTION.md)** documents the proposed next step:
the interpreter, the typechecker and the LSP each carry their own handwritten
list of builtin methods and the copies have drifted (the editor currently
offers 11 of the string type's 32 methods). The design replaces all copies
with one public `xlang.introspect` module the server already has the means to
call in-process, with the research, phased plan, industry comparison, and
trade-offs.
