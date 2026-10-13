// std.sync — façade publique des primitives de synchronisation coopératives.
// Les primitives natives internes ne sont pas exposées sous forme de globals.

export func channel<T>() -> Channel<T> {
    return __kastel_sync_channel<T>();
}

export func channel<T>(capacity: int) -> Channel<T> {
    return __kastel_sync_channel<T>(capacity);
}

export func mutex() -> Mutex {
    return __kastel_sync_mutex();
}

export func semaphore(capacity: int) -> Semaphore {
    return __kastel_sync_semaphore(capacity);
}

export func wait_group() -> WaitGroup {
    return __kastel_sync_wait_group();
}

export func barrier(parties: int) -> Barrier {
    return __kastel_sync_barrier(parties);
}

export func rwlock() -> RwLock {
    return __kastel_sync_rwlock();
}

export func event() -> Event {
    return __kastel_sync_event();
}

export func condvar(mutex: Mutex) -> Condvar {
    return __kastel_sync_condvar(mutex);
}

// Noms explicites, utiles pour du code qui préfère des constructeurs verbaux.
export func new_channel<T>() -> Channel<T> {
    return __kastel_sync_channel<T>();
}

export func new_mutex() -> Mutex {
    return __kastel_sync_mutex();
}
