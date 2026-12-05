import System.concurrent.Async

async string function loadLabel(string label, integer delayMilliseconds) {
    await Async.delay(delayMilliseconds);
    return label;
}

async any function main() {
    print("Starting concurrent async work.");

    let string first = await loadLabel("first", 40);
    let string second = await loadLabel("second", 10);
    let string third = await loadLabel("third", 20);

    print("Completed result: " + first);
    print("Completed result: " + second);
    print("Completed result: " + third);
}
