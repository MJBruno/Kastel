// Sémaphore coopératif.

export func create(capacity: int) -> Semaphore {
    return __kastel_sync_semaphore(capacity);
}
