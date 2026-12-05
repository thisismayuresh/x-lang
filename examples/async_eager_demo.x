import System.concurrent.Async

async string function label(string text) {
    return "ready: " + text;
}

async any function main() {
    print("Starting eager async work.");

    let string first = await label("first");
    let string second = await label("second");
    let string third = await label("third");

    print(first);
    print(second);
    print(third);
}
