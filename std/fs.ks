// std/fs.ks
// API officielle du système de fichiers. Les erreurs récupérables sont des Result.
// Les lectures complètes sont limitées à 16 Mio ; read_lines limite aussi
// le nombre de lignes à 1 000 000. Utiliser buf_reader() pour traiter
// des fichiers plus volumineux par blocs.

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

export func canonicalize(path: str) -> Result<str, str> {
    try {
        return Ok(file_canonicalize(path));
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

export func exists(path: str) -> bool {
    return path_exists(path);
}

// ------------------------------------------------------------------
// Chemins : l’API publique de fichiers et de chemins est centralisée ici.
// ------------------------------------------------------------------

export func is_file(path: str) -> bool {
    return path_is_file(path);
}

export func is_dir(path: str) -> bool {
    return path_is_dir(path);
}

export func join(segments: List<str>) -> str {
    return path_join(segments);
}

export func is_absolute(path: str) -> bool {
    return path_is_absolute(path);
}

export func is_relative(path: str) -> bool {
    return path_is_relative(path);
}

export func has_root(path: str) -> bool {
    return path_has_root(path);
}

export func starts_with(path: str, base: str) -> bool {
    return path_starts_with(path, base);
}

export func ends_with(path: str, suffix: str) -> bool {
    return path_ends_with(path, suffix);
}

export func absolute(path: str) -> Result<str, str> {
    try {
        return Ok(path_absolute(path));
    } catch (error) {
        return Err(error);
    }
}

export func basename(path: str) -> str {
    return path_basename(path);
}

export func dirname(path: str) -> str {
    return path_dirname(path);
}

export func extension(path: str) -> Option<str> {
    let value = path_extension(path);
    if value.size() == 0 {
        return None;
    }
    return Some(value);
}

export func stem(path: str) -> Option<str> {
    let value = path_stem(path);
    if value.size() == 0 {
        return None;
    }
    return Some(value);
}

export func strip_prefix(path: str, prefix: str) -> Result<str, str> {
    try {
        return Ok(path_strip_prefix(path, prefix));
    } catch (error) {
        return Err(error);
    }
}

export func with_extension(path: str, extension: str) -> str {
    return path_with_extension(path, extension);
}

export func with_file_name(path: str, name: str) -> str {
    return path_with_file_name(path, name);
}

// ------------------------------------------------------------------
// Handles persistants et flux tamponnés : toute l'API fichier vit ici.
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
