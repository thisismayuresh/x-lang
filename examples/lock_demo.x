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
    print(guard.isLocked());
    let ThreadHandle first = Thread.start(bump, []);
    let ThreadHandle second = Thread.start(bump, []);
    first.join();
    second.join();
    print(counter);
    print(guard.isLocked());
}
