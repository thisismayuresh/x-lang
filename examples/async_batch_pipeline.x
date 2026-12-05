import System.concurrent.Async

// Long async batch: six tasks share a counter, then their results are
// awaited one at a time. The shared updates are the race probe. The VM
// resolves async work eagerly on one thread, so the counter is
// deterministic until a real event loop / worker pool is implemented.
let integer sharedUpdates = 0;

async integer function batch(string name, integer count) {
    for (integer i in range(0, count)) {
        sharedUpdates = sharedUpdates + 1;
    }
    print(`completed {name}: {count}`);
    return count;
}

async integer function runBatch() {
    let integer alpha = await batch("alpha", 120);
    let integer beta = await batch("beta", 150);
    let integer gamma = await batch("gamma", 180);
    let integer delta = await batch("delta", 210);
    let integer epsilon = await batch("epsilon", 240);
    let integer zeta = await batch("zeta", 270);

    return alpha + beta + gamma + delta + epsilon + zeta;
}

async any function main() {
    print("Starting long async batch...");
    let integer total = await runBatch();
    print("batch total: " + total);
    print("shared updates: " + sharedUpdates);
    print("expected shared updates with true races: <= 1170");
}
