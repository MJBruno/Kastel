// std/directory.ks
// API des répertoires. Les erreurs récupérables sont renvoyées sous Result.
// read_dir renvoie les noms des entrées, triés, avec une limite de sécurité.
// Usage : import std.directory; puis directory.read_dir("data").

export func create_dir(path: str) -> Result<bool, str> {
    try {
        file_create_dir(path);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func create_dir_all(path: str) -> Result<bool, str> {
    try {
        file_create_dir_all(path);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func remove_dir(path: str) -> Result<bool, str> {
    try {
        file_remove_dir(path);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func remove_dir_all(path: str) -> Result<bool, str> {
    try {
        file_remove_dir_all(path);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func read_dir(path: str) -> Result<List<str>, str> {
    try {
        return Ok(file_read_dir(path));
    } catch (error) {
        return Err(error);
    }
}

export func is_dir(path: str) -> bool {
    return path_is_dir(path);
}
