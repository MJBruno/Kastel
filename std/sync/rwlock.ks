// Verrou lecture/écriture coopératif.

export func create() -> RwLock {
    return __kastel_sync_rwlock();
}
