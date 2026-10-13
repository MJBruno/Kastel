// Barrière coopérative.

export func create(parties: int) -> Barrier {
    return __kastel_sync_barrier(parties);
}
