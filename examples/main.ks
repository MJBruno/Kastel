let number = 7

for i in range(number) {
    let x = " ".repeat(number - i - 1)
    let y = "*".repeat(2 * i - 1)
    // println("{}{}", x, y)
    println(type(x))
    println(type(y))
}
