// std/io.ks
// Entrées/sorties de console uniquement. Les opérations fichier et chemin
// sont centralisées dans std.fs.

export func print_value(value: dynamic) -> str {
    return print(value);
}

export func println_value(value: dynamic) -> str {
    return println(value);
}

export func read_line() -> str {
    return input();
}

export func read_line_with_prompt(prompt: str) -> str {
    return input(prompt);
}
