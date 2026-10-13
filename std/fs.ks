// std/fs.ks
// API des fichiers et des flux. Les erreurs récupérables sont des Result.
// Les lectures complètes sont limitées à 16 Mio ; read_lines limite aussi
// le nombre de lignes à 1 000 000. Utiliser buf_reader() pour traiter
// des fichiers plus volumineux par blocs.
//
// Les chemins sont traités dans std.path et les répertoires dans std.directory.
// Usage : import std.fs; puis fs.read_text("notes.txt").

export type FileMetadata = {
    size: int,
    is_file: bool,
    is_dir: bool,
    is_symlink: bool,
    readonly: bool
};

// Origine de positionnement pour File.seek(offset, origin).
export enum SeekFrom { Start, Current, End }

export func read_text(path: str) -> Result<str, str> {
    try {
        return Ok(file_read(path));
    } catch (error) {
        return Err(error);
    }
}

export func read_lines(path: str) -> Result<List<str>, str> {
    try {
        return Ok(file_read_lines(path));
    } catch (error) {
        return Err(error);
    }
}

export func read_bytes(path: str) -> Result<List<int>, str> {
    try {
        return Ok(file_read_bytes(path));
    } catch (error) {
        return Err(error);
    }
}

export func write_text(path: str, content: str) -> Result<bool, str> {
    try {
        file_write(path, content);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func write_bytes(path: str, data: List<int>) -> Result<bool, str> {
    try {
        file_write_bytes(path, data);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func append_text(path: str, content: str) -> Result<bool, str> {
    try {
        file_append(path, content);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func delete_file(path: str) -> Result<bool, str> {
    try {
        file_delete(path);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func size_of(path: str) -> Result<int, str> {
    try {
        return Ok(file_size(path));
    } catch (error) {
        return Err(error);
    }
}

export func copy_file(source: str, destination: str) -> Result<bool, str> {
    try {
        file_copy(source, destination);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func rename(source: str, destination: str) -> Result<bool, str> {
    try {
        file_rename(source, destination);
        return Ok(true);
    } catch (error) {
        return Err(error);
    }
}

export func metadata(path: str) -> Result<FileMetadata, str> {
    try {
        return Ok(file_metadata(path));
    } catch (error) {
        return Err(error);
    }
}

export func exists(path: str) -> bool {
    return path_exists(path);
}

export func is_file(path: str) -> bool {
    return path_is_file(path);
}

// ------------------------------------------------------------------
// Handles persistants et flux tamponnés.
// ------------------------------------------------------------------

export func open_file(path: str) -> File {
    return io_file_open(path);
}

export func create_file(path: str) -> File {
    return io_file_create(path);
}

export func open_options() -> OpenOptions {
    return io_open_options();
}

export func buf_reader(path: str) -> BufReader {
    return io_buf_reader(path);
}

export func buf_reader_with_capacity(path: str, capacity: int) -> BufReader {
    return io_buf_reader_with_capacity(path, capacity);
}

export func buf_writer(path: str) -> BufWriter {
    return io_buf_writer(path);
}

export func buf_writer_with_capacity(path: str, capacity: int) -> BufWriter {
    return io_buf_writer_with_capacity(path, capacity);
}

export func buf_writer_append(path: str) -> BufWriter {
    return io_buf_writer_append(path);
}

export func buf_writer_append_with_capacity(path: str, capacity: int) -> BufWriter {
    return io_buf_writer_append_with_capacity(path, capacity);
}

export func read_text_or(path: str, fallback: str) -> str {
    match read_text(path) {
        Ok(content) => {
            return content;
        }
        Err(_) => {
            return fallback;
        }
    }
}
