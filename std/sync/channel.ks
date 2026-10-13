// Canal coopératif générique, accessible via std.sync ou std.sync.channel.

export func create<T>() -> Channel<T> {
    return __kastel_sync_channel<T>();
}

export func create_bounded<T>(capacity: int) -> Channel<T> {
    return __kastel_sync_channel<T>(capacity);
}
