import std.thread

func needs_argument(value: int) -> int { return value; }

let failed = false;

try {
    let invalid = thread.spawn(needs_argument, 12);
    println(invalid.join())

} catch (e: Err) {
    failed = true;
}

func work() -> int { return 42; }
let task = thread.spawn(work);
let value = task.join();
println(value)