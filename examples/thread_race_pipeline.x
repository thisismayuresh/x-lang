import System.concurrent.Thread

// Long-running worker pipeline. Each worker updates shared state; the
// unlocked path is the race-condition probe. In a truly parallel VM two
// workers could interleave between the read and the write, so the final
// count would be < 500. This prototype runs Thread.start eagerly on one
// thread, so the result is deterministic (500) until real parallelism lands.
let integer unlockedTotal = 0;
let integer lockedTotal = 0;
let System.concurrent.Lock guard = System.concurrent.Lock();

integer function processJob(string name, integer count, boolean useLock) {
    for (integer i in range(0, count)) {
        if (useLock) {
            guard.lock();
            lockedTotal = lockedTotal + 1;
            guard.unlock();
        } else {
            unlockedTotal = unlockedTotal + 1;
        }
    }
    print(`finished {name} ({count} updates)`);
    return count;
}

any function main() {
    print("Starting four eager workers...");
    let ThreadHandle alpha = Thread.start(processJob, ["alpha", 250, false]);
    let ThreadHandle beta = Thread.start(processJob, ["beta", 250, false]);
    let ThreadHandle gamma = Thread.start(processJob, ["gamma", 250, true]);
    let ThreadHandle delta = Thread.start(processJob, ["delta", 250, true]);

    print("alpha alive after start: " + alpha.isAlive());
    print("beta alive after start: " + beta.isAlive());
    alpha.join();
    beta.join();
    gamma.join();
    delta.join();

    print("unlocked total: " + unlockedTotal);
    print("locked total: " + lockedTotal);
    print("guard locked at end: " + guard.isLocked());
    print("expected unlocked total with true races: <= 500");
}
