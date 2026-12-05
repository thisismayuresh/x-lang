import System.concurrent.Async

async string function label(string text) {
    return "ready: " + text;
}

async any function main() {
    print("Starting eager async work.");

    let string[] labels = await Async.all([
        label("first"),
        label("second"),
        label("third")
    ]);

    for (string label in labels) {
        print(label);
    }
}
