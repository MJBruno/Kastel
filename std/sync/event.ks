// Événement coopératif.

export func create() -> Event {
    return __kastel_sync_event();
}
