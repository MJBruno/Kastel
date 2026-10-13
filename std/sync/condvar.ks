// Variable de condition associée à un Mutex.

export func create(mutex: Mutex) -> Condvar {
    return __kastel_sync_condvar(mutex);
}
