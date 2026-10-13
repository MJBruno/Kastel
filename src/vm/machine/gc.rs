use super::VirtualMachine;
use crate::error::runtime_error::RuntimeError;
use crate::runtime::gc;
use crate::runtime::value::Value;

impl VirtualMachine {
    pub fn collect_garbage(&mut self) -> usize {
        let _gc_scope = gc::enter_heap(self.gc_heap_id);
        // Emprunts NON paniquants : si une racine est momentanément illisible,
        // collecter avec des racines incomplètes viderait des objets vivants.
        // On reporte donc la collecte entière.
        let Ok(globals) = self.globals.try_borrow() else {
            return gc::defer_collection();
        };
        let Some(modules) = self.module_loader.try_loaded_modules() else {
            return gc::defer_collection();
        };

        let mut scheduler_values = Vec::new();
        let mut scheduler_upvalues = Vec::new();

        if let Some(scheduler) = self.scheduler.upgrade() {
            match scheduler.try_borrow() {
                Ok(scheduler) => {
                    scheduler.append_gc_roots(&mut scheduler_values, &mut scheduler_upvalues);
                }
                Err(_) => return gc::defer_collection(),
            }
        }

        // Valeurs en attente tenues par CETTE VM (hors du scheduler tant
        // qu'elle s'exécute) : canal/verrou attendu, valeur à envoyer, erreur
        // lancée par une autre tâche, dernier résultat.
        self.append_pending_roots(&mut scheduler_values);

        gc::collect(gc::GcRoots {
            temp: &self.temp_roots,
            stack: &self.stack,
            globals: &globals,
            modules: &modules,
            frames: &self.frames,
            open_upvalues: &self.open_upvalues,
            extra_values: &scheduler_values,
            extra_upvalues: &scheduler_upvalues,
        })
    }

    fn append_pending_roots(&self, values: &mut Vec<Value>) {
        let singles = [
            &self.waiting_channel,
            &self.waiting_channel_send,
            &self.waiting_mutex,
            &self.waiting_semaphore,
            &self.waiting_wait_group,
            &self.waiting_barrier,
            &self.waiting_rwlock,
            &self.waiting_event,
            &self.waiting_condvar,
            &self.last_result,
        ];
        values.extend(singles.into_iter().flatten().cloned());

        if let Some(channels) = &self.waiting_select_channels {
            values.extend(channels.iter().cloned());
        }

        if let Some(send_values) = &self.waiting_select_send_values {
            values.extend(send_values.iter().flatten().cloned());
        }

        if let Some(error) = &self.waiting_error {
            super::scheduler::Scheduler::root_runtime_error(error, values);
        }
    }

    /// Épingle les racines de CETTE VM tant que la garde renvoyée existe.
    ///
    /// À prendre avant de lancer une VM imbriquée (`import` : le module
    /// s'exécute dans sa propre VM) : ses collectes verront ainsi aussi la
    /// pile, les globales et les frames de la VM appelante, qui restent
    /// figées pendant ce temps.
    pub(crate) fn pin_roots(&self) -> gc::PinnedRoots {
        self.pin_roots_with(&[])
    }

    /// Comme `pin_roots`, en épinglant en plus `extra` : valeurs tenues
    /// uniquement par une variable Rust (récepteur dépilé, par exemple)
    /// pendant qu'une AUTRE VM (tâche) s'exécute et peut collecter.
    /// Cette variante ne copie pas les piles des tâches sœurs : le collecteur
    /// les parcourt déjà directement quand il dispose du scheduler.
    pub(crate) fn pin_roots_with(&self, extra: &[Value]) -> gc::PinnedRoots {
        self.pin_roots_internal(extra, false)
    }

    /// Épingle aussi les racines des autres tâches. Réservé au chargement d'un
    /// module, dont la VM imbriquée ne partage pas nécessairement le scheduler
    /// de la VM appelante. Ne pas utiliser pour chaque `join` ou callback :
    /// recopier toutes les piles à chaque attente rendrait les charges de tâches
    /// répétées quadratiques.
    pub(crate) fn pin_roots_with_scheduler(&self) -> gc::PinnedRoots {
        self.pin_roots_internal(&[], true)
    }

    fn pin_roots_internal(
        &self,
        extra: &[Value],
        include_scheduler_tasks: bool,
    ) -> gc::PinnedRoots {
        let mut values = Vec::with_capacity(self.stack.len() + self.temp_roots.len() + extra.len());

        values.extend(extra.iter().cloned());

        values.extend(self.stack.iter().cloned());
        values.extend(self.temp_roots.iter().cloned());
        values.extend(self.globals.borrow().values().cloned());

        for frame in &self.frames {
            values.push(Value::Object(frame.closure.clone()));
        }

        // Valeur lancée par une autre tâche (join/recv...) et pas encore
        // livrée : elle n'est plus qu'ici jusqu'à la prochaine exécution.
        if let Some(error) = &self.waiting_error {
            super::scheduler::Scheduler::root_runtime_error(error, &mut values);
        }

        let mut upvalues = self.open_upvalues.clone();
        if include_scheduler_tasks {
            // La tâche active a été retirée de `scheduler.tasks` pendant son
            // quantum : sa pile est épinglée ci-dessus. Les tâches sœurs restent
            // dans le scheduler et doivent survivre aux collectes de la VM
            // imbriquée qui charge le module.
            let mut scheduler_values = Vec::new();
            let mut scheduler_upvalues = Vec::new();
            if let Some(scheduler) = self.scheduler.upgrade()
                && let Ok(scheduler) = scheduler.try_borrow()
            {
                scheduler.append_gc_roots(&mut scheduler_values, &mut scheduler_upvalues);
            }
            values.extend(scheduler_values);
            upvalues.extend(scheduler_upvalues);
        }

        gc::pin_roots(gc::ExternalRoots { values, upvalues })
    }

    // ============================================================
    //              RACINES TEMPORAIRES (code natif)
    // ============================================================
    //
    // Le GC ne collecte qu'entre deux instructions (et pendant `invoke_sync`).
    // Toute valeur tenue UNIQUEMENT par une variable Rust pendant un rappel
    // Kastel doit donc être enracinée, sinon elle serait vidée.

    /// Enracine `value` jusqu'à la fin de l'appel natif englobant
    /// (voir `with_temp_roots`).
    pub(crate) fn protect(&mut self, value: &Value) {
        self.temp_roots.push(value.clone());
    }

    /// Exécute `f` en gardant `values` enracinées ; toutes les racines
    /// ajoutées pendant `f` (par `protect`) sont retirées au retour, y
    /// compris en cas d'erreur.
    pub(crate) fn with_temp_roots<R>(
        &mut self,
        values: &[Value],
        f: impl FnOnce(&mut Self) -> Result<R, RuntimeError>,
    ) -> Result<R, RuntimeError> {
        let mark = self.temp_roots.len();

        self.temp_roots.extend(values.iter().cloned());

        let result = f(self);

        self.temp_roots.truncate(mark);

        result
    }
}
