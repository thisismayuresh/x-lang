/* Starter programs for the X playground. */

"use strict";

window.X_PLAYGROUND_EXAMPLES = [
  {
    id: "hello",
    label: "Hello, world",
    code: [
      "string function hello() {",
      "    return \"hello world\";",
      "}",
      "",
      "print(hello());"
    ].join("\n")
  },
  {
    id: "fibonacci",
    label: "Fibonacci",
    code: [
      "integer function fib(integer n) {",
      "    if (n <= 1) {",
      "        return n;",
      "    }",
      "    return fib(n - 1) + fib(n - 2);",
      "}",
      "",
      "for (let i = 0; i < 10; i = i + 1) {",
      "    print(`fib({i}) = {fib(i)}`);",
      "}"
    ].join("\n")
  },
  {
    id: "classes",
    label: "Classes & exceptions",
    code: [
      "class BankAccount {",
      "    string owner;",
      "    float balance;",
      "",
      "    public BankAccount(string owner, float balance) {",
      "        this.owner = owner;",
      "        this.balance = balance;",
      "    }",
      "",
      "    public void deposit(float amount) {",
      "        if (amount <= 0) {",
      "            throw new Exception(\"Deposit must be positive\");",
      "        }",
      "        this.balance = this.balance + amount;",
      "    }",
      "",
      "    public void describe() {",
      "        print(`{this.owner} owns {this.balance}`);",
      "    }",
      "}",
      "",
      "let account = new BankAccount(\"Ada\", 100.0);",
      "account.deposit(50.0);",
      "account.describe();",
      "",
      "try {",
      "    account.deposit(-5);",
      "} catch (error) {",
      "    print(`Error: {error.message}`);",
      "} finally {",
      "    print(\"Done.\");",
      "}"
    ].join("\n")
  },
  {
    id: "pattern-matching",
    label: "Pattern matching",
    code: [
      "enum Result {",
      "    SUCCESS,",
      "    FAILURE",
      "}",
      "",
      "any function describe(object value) {",
      "    return match value {",
      "        null => \"no result\",",
      "        [code, ...details] if code == 200 =>",
      "            \"success with \" + details.length + \" detail(s)\",",
      "        {kind: \"error\", message: message} => \"error: \" + message,",
      "        Result.SUCCESS => \"success enum\",",
      "        _ => \"unrecognized\"",
      "    };",
      "}",
      "",
      "print(describe([200, \"cached\", \"fast\"]));",
      "print(describe({kind: \"error\", message: \"offline\"}));",
      "print(describe(Result.SUCCESS));",
      "print(describe(42));"
    ].join("\n")
  },
  {
    id: "collections",
    label: "Collections",
    code: [
      "let names = new List();",
      "names.add(\"ada\");",
      "names.add(\"grace\");",
      "names.add(\"alan\");",
      "",
      "print(`size: {names.size()}`);",
      "for (let i = 0; i < names.size(); i = i + 1) {",
      "    print(`- {names.get(i)}`);",
      "}",
      "",
      "let scores = new HashMap();",
      "scores.set(\"ada\", 10);",
      "scores.set(\"grace\", 20);",
      "print(scores.get(\"grace\"));"
    ].join("\n")
  },
  {
    id: "math",
    label: "Math library",
    code: [
      "import System.utils.Math",
      "",
      "print(\"sqrt(16):\", Math.sqrt(16));",
      "print(\"pow(2, 10):\", Math.pow(2, 10));",
      "print(\"max(1, 5, 3):\", Math.max(1, 5, 3));",
      "print(\"factorial(5):\", Math.factorial(5));"
    ].join("\n")
  },
  {
    id: "threads-locks",
    label: "Threads & locks",
    code: [
      "import System.concurrent.Thread",
      "",
      "let integer counter = 0;",
      "let System.concurrent.Lock guard = System.concurrent.Lock();",
      "",
      "integer function bump() {",
      "    for (integer i in range(0, 1000)) {",
      "        guard.lock();",
      "        counter = counter + 1;",
      "        guard.unlock();",
      "    }",
      "    return 0;",
      "}",
      "",
      "function main() {",
      "    print(guard.isLocked());",
      "    let ThreadHandle first = Thread.start(bump, []);",
      "    let ThreadHandle second = Thread.start(bump, []);",
      "    first.join();",
      "    second.join();",
      "    print(counter);",
      "    print(guard.isLocked());",
      "}"
    ].join("\n")
  },
  {
    id: "async",
    label: "Async/await",
    code: [
      "import System.concurrent.Async",
      "",
      "async string function label(string text) {",
      "    return \"ready: \" + text;",
      "}",
      "",
      "async any function main() {",
      "    print(\"Starting eager async work.\");",
      "",
      "    let string first = await label(\"first\");",
      "    let string second = await label(\"second\");",
      "    let string third = await label(\"third\");",
      "",
      "    print(first);",
      "    print(second);",
      "    print(third);",
      "}"
    ].join("\n")
  },
  {
    id: "threads-race-pipeline",
    label: "Threads: race pipeline",
    code: [
      "import System.concurrent.Thread",
      "",
      "// Long-running worker pipeline. Each worker updates shared state; the",
      "// unlocked path is the race-condition probe. In a truly parallel VM two",
      "// workers could interleave between the read and the write, so the final",
      "// count would be < 500. This prototype runs Thread.start eagerly on one",
      "// thread, so the result is deterministic (500) until real parallelism lands.",
      "let integer unlockedTotal = 0;",
      "let integer lockedTotal = 0;",
      "let System.concurrent.Lock guard = System.concurrent.Lock();",
      "",
      "integer function processJob(string name, integer count, boolean useLock) {",
      "    for (integer i in range(0, count)) {",
      "        if (useLock) {",
      "            guard.lock();",
      "            lockedTotal = lockedTotal + 1;",
      "            guard.unlock();",
      "        } else {",
      "            unlockedTotal = unlockedTotal + 1;",
      "        }",
      "    }",
      "    print(`finished {name} ({count} updates)`);",
      "    return count;",
      "}",
      "",
      "any function main() {",
      "    print(\"Starting four eager workers...\");",
      "    let ThreadHandle alpha = Thread.start(processJob, [\"alpha\", 250, false]);",
      "    let ThreadHandle beta = Thread.start(processJob, [\"beta\", 250, false]);",
      "    let ThreadHandle gamma = Thread.start(processJob, [\"gamma\", 250, true]);",
      "    let ThreadHandle delta = Thread.start(processJob, [\"delta\", 250, true]);",
      "",
      "    print(\"alpha alive after start: \" + alpha.isAlive());",
      "    print(\"beta alive after start: \" + beta.isAlive());",
      "    alpha.join();",
      "    beta.join();",
      "    gamma.join();",
      "    delta.join();",
      "",
      "    print(\"unlocked total: \" + unlockedTotal);",
      "    print(\"locked total: \" + lockedTotal);",
      "    print(\"guard locked at end: \" + guard.isLocked());",
      "    print(\"expected unlocked total with true races: <= 500\");",
      "}"
    ].join("\n")
  },
  {
    id: "async-batch-pipeline",
    label: "Async: batch pipeline",
    code: [
      "import System.concurrent.Async",
      "",
      "// Long async batch: six tasks share a counter, then their results are",
      "// awaited one at a time. The shared updates are the race probe. The VM",
      "// resolves async work eagerly on one thread, so the counter is",
      "// deterministic until a real event loop / worker pool is implemented.",
      "let integer sharedUpdates = 0;",
      "",
      "async integer function batch(string name, integer count) {",
      "    for (integer i in range(0, count)) {",
      "        sharedUpdates = sharedUpdates + 1;",
      "    }",
      "    print(`completed {name}: {count}`);",
      "    return count;",
      "}",
      "",
      "async integer function runBatch() {",
      "    let integer alpha = await batch(\"alpha\", 120);",
      "    let integer beta = await batch(\"beta\", 150);",
      "    let integer gamma = await batch(\"gamma\", 180);",
      "    let integer delta = await batch(\"delta\", 210);",
      "    let integer epsilon = await batch(\"epsilon\", 240);",
      "    let integer zeta = await batch(\"zeta\", 270);",
      "",
      "    return alpha + beta + gamma + delta + epsilon + zeta;",
      "}",
      "",
      "async any function main() {",
      "    print(\"Starting long async batch...\");",
      "    let integer total = await runBatch();",
      "    print(\"batch total: \" + total);",
      "    print(\"shared updates: \" + sharedUpdates);",
      "    print(\"expected shared updates with true races: <= 1170\");",
      "}"
    ].join("\n")
  },
  {
    id: "errors",
    label: "Type error demo",
    code: [
      "// The playground type-checks before running.",
      "// Fix the annotation (or the value) and press Run again.",
      "let int count = \"many\";",
      "print(count);"
    ].join("\n")
  },
  {
    id: "multi-file",
    label: "Multi-file project",
    code: [
      "import util.greet;",
      "",
      "print(greet(\"Ada\"));"
    ].join("\n"),
    files: [
      {
        name: "main.x",
        content: [
          "import util.greet;",
          "",
          "print(greet(\"Ada\"));"
        ].join("\n")
      },
      {
        name: "util.x",
        content: [
          "export string function greet(string name) {",
          "    return `Hello, {name}!`;",
          "}"
        ].join("\n")
      }
    ]
  }
];
