// Sample X language file for testing syntax highlighting
// in the VS Code extension.

// Imports
import System.utils.Collections.HashMap;

// Types
type UserId = int;
type UserMap = HashMap<UserId, User>;

/* A block comment
   spanning several lines. */

// Interface
interface Serializable {
    void serialize();
    void deserialize(string data);
}

// Enum
enum Status {
    ACTIVE,
    INACTIVE,
    PENDING
}

// Class
class User {
    private string name;
    private Status status;

    public User(UserId id, string name) {
        this.name = name;
        this.status = Status.ACTIVE;
    }

    public string getName() {
        return this.name;
    }

    public Status getStatus() {
        return this.status;
    }
}

// Class with generics
class Repository<T> implements Serializable {
    private HashMap<UserId, T> items = new HashMap<UserId, T>();
    private int nextId = 0;

    // Constructor
    public Repository() {
        print("Repository initialized");
    }

    // Method with generics
    public T add(T item) {
        let int id = this.nextId++;
        this.items.set(id, item);
        return item;
    }

    public T? get(UserId id) {
        return this.items.get(id);
    }

    public void remove(UserId id) {
        this.items.remove(id);
    }

    public int size() {
        return this.items.size();
    }

    // Interface implementation
    public void serialize() {
        print("Serializing repository with " + this.items.size() + " items");
    }

    public void deserialize(string data) {
        print("Deserializing: " + data);
    }
}

// Decorators
function deprecated(var target) {
    return target;
}

// Decorated function
@deprecated
function oldApi() {
    print("Old API");
}

// Async function
async Promise<User> function fetchUser(UserId id) {
    await sleep(100);
    return new User(id, "User " + id);
}

// Function that throws (caught in main)
function riskyOperation() {
    throw new Exception("planned failure");
}

// Pattern matching
function statusLabel(Status status) {
    return match (status) {
        Status.ACTIVE => "active",
        Status.INACTIVE => "inactive",
        _ => "unknown"
    }
}

// Main function
function main() {
    let Repository<User> repo = new Repository<User>();

    // Loop
    for (let int i = 0; i < 10; i++) {
        let User user = new User(i, "User " + i);
        repo.add(user);
    }

    // Conditionals and match
    let Status status = Status.ACTIVE;
    print(statusLabel(status));

    // Template strings
    let message = `Repository has {repo.size()} users`;
    print(message);
    print(`use {{ and }} for literal braces`);

    // Try-catch
    try {
        let result = riskyOperation();
        print("Result: " + result);
    } catch (e) {
        print("Error: " + e.message);
    } finally {
        print("Cleanup");
    }

    // Lambda/arrow functions
    let numbers = [1, 2, 3, 4, 5];
    let doubled = numbers.map(x => x * 2);
    let evens = numbers.filter(x => x % 2 == 0);
    let sum = numbers.reduce((a, b) => a + b, 0);

    print("Doubled: " + doubled);
    print("Evens: " + evens);
    print("Sum: " + sum);
}

// Run
main();
