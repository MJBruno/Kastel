// Compteur coopératif de tâches.

export func create() -> WaitGroup {
    return __kastel_sync_wait_group();
}
