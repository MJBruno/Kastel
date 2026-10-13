// std/io.ks
// Entrées/sorties de console uniquement. Les opérations de fichiers sont
// dans std.fs, les chemins dans std.path et les répertoires dans std.directory.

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
