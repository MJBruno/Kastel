#![allow(clippy::missing_const_for_thread_local)]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::Instant;

use crate::module::module::ModuleInstance;
use crate::runtime::function::Function;
use crate::runtime::gc_handle::Gc;
use crate::runtime::object::Object;
use crate::runtime::upvalue::ObjUpvalue;
use crate::runtime::value::Value;
use crate::vm::machine::CallFrame;

fn trace_enabled() -> bool {
    // Traces are useful in a normal debug build, but libtest captures every
    // stderr write per test. With --all-features, large GC stress tests can
    // otherwise accumulate gigabytes of captured diagnostics. Set
    // KASTEL_TRACE_GC to opt back in while running tests.
    cfg!(feature = "trace_gc") && (!cfg!(test) || std::env::var_os("KASTEL_TRACE_GC").is_some())
}

pub(crate) type HeapId = u64;

thread_local! {
    // Every independent VM owns a heap domain. Tasks and imported modules inherit
    // the parent's domain, because their objects and roots are part of one runtime.
    static CURRENT_HEAP_ID: Cell<HeapId> = const { Cell::new(0) };
    static NEXT_HEAP_ID: Cell<HeapId> = const { Cell::new(1) };
    static REGISTRY: RefCell<GcRegistry> = RefCell::new(GcRegistry::new());
}

/// RAII guard that activates a VM heap while its bytecode/native code executes.
pub(crate) struct HeapScope {
    previous: HeapId,
}

impl Drop for HeapScope {
    fn drop(&mut self) {
        CURRENT_HEAP_ID.with(|current| current.set(self.previous));
    }
}

pub(crate) fn new_heap_id() -> HeapId {
    NEXT_HEAP_ID.with(|next| {
        let id = next.get();
        // Heap IDs are only compared against live registry entries on this thread.
        // Wrapping to zero is avoided because zero is the unowned/test fallback heap.
        let following = id.wrapping_add(1).max(1);
        next.set(following);
        id
    })
}

pub(crate) fn current_heap_id() -> HeapId {
    CURRENT_HEAP_ID.with(Cell::get)
}

pub(crate) fn enter_heap(heap_id: HeapId) -> HeapScope {
    let previous = CURRENT_HEAP_ID.with(|current| {
        let previous = current.get();
        current.set(heap_id);
        previous
    });
    HeapScope { previous }
}

#[derive(Clone, Copy)]
struct HeapStats {
    allocations_since_collect: usize,
    threshold: usize,
}

impl HeapStats {
    const fn new() -> Self {
        Self {
            allocations_since_collect: 0,
            threshold: 256,
        }
    }
}

struct GcRegistry {
    objects: Vec<Weak<RefCell<Object>>>,
    upvalues: Vec<Weak<RefCell<ObjUpvalue>>>,
    // Ownership is tracked separately from weak handles so a collection only
    // breaks cycles in its own heap domain, never in another live VM's heap.
    object_heaps: HashMap<usize, HeapId>,
    upvalue_heaps: HashMap<usize, HeapId>,
    heaps: HashMap<HeapId, HeapStats>,
}

impl GcRegistry {
    fn new() -> Self {
        Self {
            objects: Vec::new(),
            upvalues: Vec::new(),
            object_heaps: HashMap::new(),
            upvalue_heaps: HashMap::new(),
            heaps: HashMap::new(),
        }
    }

    fn stats_mut(&mut self, heap_id: HeapId) -> &mut HeapStats {
        self.heaps.entry(heap_id).or_insert_with(HeapStats::new)
    }
}

pub fn register_object(handle: &Gc<Object>) {
    let heap_id = current_heap_id();
    let id = handle.as_id();
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        registry.objects.push(handle.downgrade());
        registry.object_heaps.insert(id, heap_id);
        let stats = registry.stats_mut(heap_id);
        stats.allocations_since_collect = stats.allocations_since_collect.saturating_add(1);
    });
}

pub fn register_upvalue(handle: &Rc<RefCell<ObjUpvalue>>) {
    let heap_id = current_heap_id();
    let id = Rc::as_ptr(handle) as usize;
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        registry.upvalues.push(Rc::downgrade(handle));
        registry.upvalue_heaps.insert(id, heap_id);
        let stats = registry.stats_mut(heap_id);
        stats.allocations_since_collect = stats.allocations_since_collect.saturating_add(1);
    });
}

fn adopt_unowned_object(id: usize, heap_id: HeapId) {
    if heap_id == 0 {
        return;
    }
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let should_adopt = registry.object_heaps.get(&id).copied().unwrap_or(0) == 0;
        if should_adopt {
            registry.object_heaps.insert(id, heap_id);
            let stats = registry.stats_mut(heap_id);
            stats.allocations_since_collect = stats.allocations_since_collect.saturating_add(1);
        }
    });
}

fn adopt_unowned_upvalue(id: usize, heap_id: HeapId) {
    if heap_id == 0 {
        return;
    }
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let should_adopt = registry.upvalue_heaps.get(&id).copied().unwrap_or(0) == 0;
        if should_adopt {
            registry.upvalue_heaps.insert(id, heap_id);
            let stats = registry.stats_mut(heap_id);
            stats.allocations_since_collect = stats.allocations_since_collect.saturating_add(1);
        }
    });
}

/// Reporte la collecte (racines momentanément illisibles) sans rien toucher
/// au tas : le compteur repart de zéro pour ne pas relancer le GC à chaque
/// allocation tant que l'obstacle persiste.
pub fn defer_collection() -> usize {
    let heap_id = current_heap_id();
    REGISTRY.with(|registry| {
        registry.borrow_mut().stats_mut(heap_id).allocations_since_collect = 0;
    });

    0
}

pub fn should_collect() -> bool {
    let heap_id = current_heap_id();
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .heaps
            .get(&heap_id)
            .is_some_and(|stats| stats.allocations_since_collect >= stats.threshold)
    })
}

/// Racines « épinglées » par une VM qui en lance une AUTRE (un `import`
/// exécute le module dans une VM imbriquée). Pendant que la VM imbriquée
/// tourne, ses collectes doivent aussi considérer comme vivantes les valeurs
/// de la VM appelante (pile, globales, frames...) : sans cela, le GC vidait
/// les structures du programme principal.
#[derive(Default)]
pub struct ExternalRoots {
    pub values: Vec<Value>,
    pub upvalues: Vec<Rc<RefCell<ObjUpvalue>>>,
}

thread_local! {
    static EXTERNAL_ROOTS: RefCell<Vec<ExternalRoots>> = const { RefCell::new(Vec::new()) };
}

/// Garde RAII : les racines épinglées le restent tant qu'elle existe.
/// Les gardes s'imbriquent (pile LIFO) : un module qui en importe un autre
/// conserve les racines de toute la chaîne d'appelants.
pub struct PinnedRoots(());

impl Drop for PinnedRoots {
    fn drop(&mut self) {
        EXTERNAL_ROOTS.with(|roots| {
            roots.borrow_mut().pop();
        });
    }
}

pub fn pin_roots(roots: ExternalRoots) -> PinnedRoots {
    EXTERNAL_ROOTS.with(|external| external.borrow_mut().push(roots));

    PinnedRoots(())
}

pub struct GcRoots<'a> {
    /// Valeurs tenues par du code natif pendant un rappel Kastel
    /// (`VirtualMachine::temp_roots`).
    pub temp: &'a [Value],

    pub stack: &'a [Value],
    pub globals: &'a HashMap<String, Value>,
    pub modules: &'a [Rc<ModuleInstance>],
    pub frames: &'a [CallFrame],
    pub open_upvalues: &'a [Rc<RefCell<ObjUpvalue>>],

    pub(crate) extra_values: &'a [Value],
    pub(crate) extra_upvalues: &'a [Rc<RefCell<ObjUpvalue>>],
}

#[derive(Default)]
struct MarkState {
    heap_id: HeapId,
    objects: HashSet<usize>,
    upvalues: HashSet<usize>,

    /// File des objets marqués dont les enfants restent à parcourir. Le
    /// marquage est ITÉRATIF : une structure imbriquée sur des dizaines de
    /// milliers de niveaux ne fait plus déborder la pile native.
    pending: Vec<Gc<Object>>,

    /// Un emprunt runtime est temporairement actif. Le balayage doit alors
    /// être annulé en entier : poursuivre risquerait de libérer des enfants
    /// qu'il est impossible d'inspecter.
    incomplete: bool,
}

pub fn collect(roots: GcRoots<'_>) -> usize {
    let started_at = Instant::now();

    if trace_enabled() {
        eprintln!("-- gc begin");
    }

    let heap_id = current_heap_id();
    let mut state = MarkState {
        heap_id,
        ..MarkState::default()
    };

    // Valeurs tenues par du code natif (rappels en cours)
    for value in roots.temp {
        mark_value(value, &mut state);
    }

    // Racines des VM appelantes (import en cours)
    EXTERNAL_ROOTS.with(|external| {
        for external_roots in external.borrow().iter() {
            for value in &external_roots.values {
                mark_value(value, &mut state);
            }

            for upvalue in &external_roots.upvalues {
                mark_upvalue(upvalue, &mut state);
            }
        }
    });

    // VM stack
    for value in roots.stack {
        mark_value(value, &mut state);
    }

    // Globals
    for value in roots.globals.values() {
        mark_value(value, &mut state);
    }

    // Environnements globaux des modules chargés.
    // Ils sont conservés par le cache du ModuleLoader, mais leurs valeurs
    // doivent tout de même être considérées comme des racines du GC.
    for module in roots.modules {
        match module.globals.try_borrow() {
            Ok(globals) => {
                for value in globals.values() {
                    mark_value(value, &mut state);
                }
            }
            Err(_) => {
                state.incomplete = true;
                break;
            }
        }

        for value in module.exports.values() {
            mark_value(value, &mut state);
        }
    }

    // Closures des frames actifs
    for frame in roots.frames {
        mark_object(&frame.closure, &mut state);
    }

    // Upvalues ouvertes
    for upvalue in roots.open_upvalues {
        mark_upvalue(upvalue, &mut state);
    }

    for value in roots.extra_values {
        mark_value(value, &mut state);
    }
    for upvalue in roots.extra_upvalues {
        mark_upvalue(upvalue, &mut state);
    }

    // Parcours (itératif) de tout ce qui est atteignable depuis les racines.
    drain_pending(&mut state);

    // Un RefCell emprunté ne permet pas de tracer tous ses enfants avec
    // certitude. Ne rien collecter est plus sûr qu'une libération incorrecte.
    // Après un report, repartir du compteur zéro évite de relancer le GC à
    // chaque allocation tant que l'emprunt actif n'est pas encore libéré.
    if state.incomplete {
        REGISTRY.with(|registry| {
            registry.borrow_mut().stats_mut(heap_id).allocations_since_collect = 0;
        });
        if trace_enabled() {
            eprintln!("   gc deferred: runtime borrow active; heap left untouched");
        }
        return 0;
    }

    if trace_enabled() {
        eprintln!(
            "   mark: {} objets, {} upvalues atteignables",
            state.objects.len(),
            state.upvalues.len(),
        );
    }

    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();

        let objects_before = registry
            .objects
            .iter()
            .filter(|weak| {
                registry.object_heaps.get(&(weak.as_ptr() as usize)) == Some(&heap_id)
            })
            .count();
        let mut unreachable_objects: Vec<Rc<RefCell<Object>>> = Vec::new();
        {
            let registry_mut: &mut GcRegistry = &mut registry;
            let (objects, owners) = (&mut registry_mut.objects, &registry_mut.object_heaps);
            objects.retain(|weak| match weak.upgrade() {
                Some(rc) => {
                    let id = Rc::as_ptr(&rc) as usize;
                    if owners.get(&id).copied().unwrap_or(0) == heap_id
                        && !state.objects.contains(&id)
                    {
                        unreachable_objects.push(Rc::clone(&rc));
                    }
                    true
                }
                None => false,
            });
        }

        let upvalues_before = registry
            .upvalues
            .iter()
            .filter(|weak| {
                registry.upvalue_heaps.get(&(weak.as_ptr() as usize)) == Some(&heap_id)
            })
            .count();
        let mut unreachable_upvalues: Vec<Rc<RefCell<ObjUpvalue>>> = Vec::new();
        {
            let registry_mut: &mut GcRegistry = &mut registry;
            let (upvalues, owners) = (&mut registry_mut.upvalues, &registry_mut.upvalue_heaps);
            upvalues.retain(|weak| match weak.upgrade() {
                Some(rc) => {
                    let id = Rc::as_ptr(&rc) as usize;
                    if owners.get(&id).copied().unwrap_or(0) == heap_id
                        && !state.upvalues.contains(&id)
                    {
                        unreachable_upvalues.push(Rc::clone(&rc));
                    }
                    true
                }
                None => false,
            });
        }

        // Prévalider tout le balayage AVANT la première mutation. Si un objet,
        // une ressource interne ou un upvalue est emprunté, interrompre la
        // collecte entière : certains descendants pourraient encore être
        // référencés par cet objet et ne doivent pas être nettoyés séparément.
        let objects_ready = unreachable_objects.iter().all(|object| {
            object
                .try_borrow_mut()
                .map(|object| object.can_break_cycle())
                .unwrap_or(false)
        });
        let upvalues_ready = unreachable_upvalues
            .iter()
            .all(|upvalue| upvalue.try_borrow_mut().is_ok());

        if !objects_ready || !upvalues_ready {
            // A deferred sweep must not cause another full mark/sweep on every
            // following allocation while the same runtime borrow is active.
            registry.stats_mut(heap_id).allocations_since_collect = 0;
            if trace_enabled() {
                eprintln!("   gc deferred: borrowed unreachable value; heap left untouched");
            }
            return 0;
        }

        // Toutes les ressources nécessaires sont désormais accessibles ;
        // aucun code utilisateur ne s'exécute pendant cette phase.
        let mut objects_broken = 0usize;
        for object in &unreachable_objects {
            if let Ok(mut object) = object.try_borrow_mut()
                && object.break_cycle()
            {
                objects_broken += 1;
            }
        }
        drop(unreachable_objects);

        let mut upvalues_broken = 0usize;
        for upvalue in &unreachable_upvalues {
            if let Ok(mut upvalue) = upvalue.try_borrow_mut() {
                upvalue.closed = None;
                upvalues_broken += 1;
            }
        }
        drop(unreachable_upvalues);

        let broken = objects_broken + upvalues_broken;

        // Retirer les entrées Weak mortes et leurs métadonnées de propriété.
        registry.objects.retain(|weak| weak.strong_count() > 0);
        let live_object_ids: HashSet<usize> = registry
            .objects
            .iter()
            .map(|weak| weak.as_ptr() as usize)
            .collect();
        registry.object_heaps.retain(|id, _| live_object_ids.contains(id));

        registry.upvalues.retain(|weak| weak.strong_count() > 0);
        let live_upvalue_ids: HashSet<usize> = registry
            .upvalues
            .iter()
            .map(|weak| weak.as_ptr() as usize)
            .collect();
        registry.upvalue_heaps.retain(|id, _| live_upvalue_ids.contains(id));

        // Seuls les objets vivants de CE tas déterminent le prochain seuil.
        // Les objets d'une autre VM ne sont ni balayés ni comptés ici.
        let live_objects = registry
            .objects
            .iter()
            .filter_map(|weak| weak.upgrade())
            .filter(|rc| {
                let id = Rc::as_ptr(rc) as usize;
                registry.object_heaps.get(&id) == Some(&heap_id) && state.objects.contains(&id)
            })
            .count();
        let live_upvalues = registry
            .upvalues
            .iter()
            .filter_map(|weak| weak.upgrade())
            .filter(|rc| {
                let id = Rc::as_ptr(rc) as usize;
                registry.upvalue_heaps.get(&id) == Some(&heap_id)
                    && state.upvalues.contains(&id)
            })
            .count();
        let live_count = live_objects.saturating_add(live_upvalues);
        let next_threshold = live_count.saturating_mul(8).max(4096);
        {
            let stats = registry.stats_mut(heap_id);
            stats.threshold = next_threshold;
            stats.allocations_since_collect = 0;
        }

        if trace_enabled() {
            let objects_after = registry
                .objects
                .iter()
                .filter(|weak| {
                    registry.object_heaps.get(&(weak.as_ptr() as usize)) == Some(&heap_id)
                })
                .count();
            let upvalues_after = registry
                .upvalues
                .iter()
                .filter(|weak| {
                    registry.upvalue_heaps.get(&(weak.as_ptr() as usize)) == Some(&heap_id)
                })
                .count();
            eprintln!(
                "   mark: {} objets, {} upvalues atteignables dans le tas {}",
                live_objects, live_upvalues, heap_id,
            );
            eprintln!(
                "   sweep: objets {} -> {} ({} cycles cassés)",
                objects_before, objects_after, objects_broken
            );
            eprintln!(
                "          upvalues {} -> {} ({} cycles cassés)",
                upvalues_before, upvalues_after, upvalues_broken
            );
            eprintln!(
                "-- gc end ({} cycles cassés, {:.3}ms, prochain seuil: {})",
                broken,
                started_at.elapsed().as_secs_f64() * 1000.0,
                next_threshold
            );
        }

        broken
    })
}

fn mark_value(value: &Value, state: &mut MarkState) {
    if let Value::Object(handle) = value {
        mark_object(handle, state);
    }
}

/// Marque `handle` et le met en file ; ses enfants sont parcourus par
/// `drain_pending` (pas de récursion).
fn mark_object(handle: &Gc<Object>, state: &mut MarkState) {
    let id = handle.as_id();
    // Objects produced while compiling a Function may have been registered
    // before the VM heap scope existed. Claim only these unowned entries when
    // they first become reachable from a VM; never steal from another VM.
    adopt_unowned_object(id, state.heap_id);

    if state.objects.insert(id) {
        state.pending.push(handle.clone());
    }
}

fn drain_pending(state: &mut MarkState) {
    while !state.incomplete {
        let Some(handle) = state.pending.pop() else {
            break;
        };
        trace_object(&handle, state);
    }
}

/// Marque les enfants directs de `handle` (ils sont mis en file, pas
/// visités ici).
fn trace_object(handle: &Gc<Object>, state: &mut MarkState) {
    let object = match handle.try_borrow() {
        Ok(object) => object,
        Err(_) => {
            state.incomplete = true;
            return;
        }
    };

    match &*object {
        Object::String(_) | Object::Bytes(_) => {}

        Object::List(elements) | Object::Tuple(elements) => {
            for value in elements.iter() {
                mark_value(value, state);
            }
        }

        Object::Option(value) => {
            if let Some(value) = value.as_ref() {
                mark_value(value, state);
            }
        }

        Object::Result { value, .. } => {
            mark_value(value, state);
        }

        Object::Error { .. } => {}
        Object::Task(_) => {}

        Object::Channel(channel) => match channel.try_borrow() {
            Ok(channel) => {
                for value in channel.queue.iter() {
                    mark_value(value, state);
                }
            }
            Err(_) => state.incomplete = true,
        },

        Object::Mutex(_)
        | Object::Semaphore(_)
        | Object::WaitGroup(_)
        | Object::Barrier(_)
        | Object::RwLock(_)
        | Object::Event(_)
        | Object::Condvar(_)
        | Object::Network(_)
        | Object::File(_)
        | Object::OpenOptions(_)
        | Object::BufReader(_)
        | Object::BufWriter(_) => {}

        Object::Dict(fields) => {
            for (key, value) in fields.iter() {
                mark_value(key, state);
                mark_value(value, state);
            }
        }

        Object::Set(elements) => {
            for value in elements.iter() {
                mark_value(value, state);
            }
        }

        Object::Record(fields) => {
            for (_, value) in fields.iter() {
                mark_value(value, state);
            }
        }

        Object::Overloads { functions, .. } => {
            for function in functions.iter() {
                mark_value(function, state);
            }
        }

        Object::Function(function) => {
            mark_function(function.as_ref(), state);
        }

        Object::Closure(closure) => {
            mark_function(closure.function.as_ref(), state);

            for upvalue in closure.upvalues.iter() {
                mark_upvalue(upvalue, state);
            }

            if let Some(owner_class) = closure.owner_class.as_ref() {
                mark_object(owner_class, state);
            }
        }

        Object::BoundMethod { method, receiver } => {
            if let Some(method) = method.as_ref() {
                mark_object(method, state);
            }

            mark_value(receiver, state);
        }

        Object::Iterator(iterator) => {
            iterator.visit_values(|value| mark_value(value, state));
        }

        Object::Module(module) => {
            match module.globals.try_borrow() {
                Ok(globals) => {
                    for value in globals.values() {
                        mark_value(value, state);
                    }
                }
                Err(_) => state.incomplete = true,
            }

            for value in module.exports.values() {
                mark_value(value, state);
            }
        }

        Object::Class {
            interfaces,
            methods,
            static_methods,
            statics,
            ..
        } => {
            for interface in interfaces.iter() {
                mark_object(interface, state);
            }

            for overloads in methods.values() {
                for value in overloads.iter() {
                    mark_value(value, state);
                }
            }

            for overloads in static_methods.values() {
                for value in overloads.iter() {
                    mark_value(value, state);
                }
            }

            for value in statics.values() {
                mark_value(value, state);
            }
        }

        Object::Interface { bases, .. } => {
            for base in bases.iter() {
                mark_object(base, state);
            }
        }

        Object::Enum { variants, .. } => {
            for value in variants.values() {
                mark_value(value, state);
            }
        }

        Object::EnumVariant { methods, .. } => {
            for overloads in methods.values() {
                for value in overloads.iter() {
                    mark_value(value, state);
                }
            }
        }

        Object::Instance { class, fields } => {
            if let Some(class) = class.as_ref() {
                mark_object(class, state);
            }

            for value in fields.values() {
                mark_value(value, state);
            }
        }
    }
}

fn mark_function(function: &Function, state: &mut MarkState) {
    for constant in &function.chunk.constants {
        mark_value(constant, state);
    }
}

fn mark_upvalue(upvalue: &Rc<RefCell<ObjUpvalue>>, state: &mut MarkState) {
    let id = Rc::as_ptr(upvalue) as usize;
    adopt_unowned_upvalue(id, state.heap_id);

    if !state.upvalues.insert(id) {
        return;
    }

    let upvalue_ref = match upvalue.try_borrow() {
        Ok(upvalue) => upvalue,
        Err(_) => {
            state.incomplete = true;
            return;
        }
    };

    if let Some(value) = &upvalue_ref.closed {
        mark_value(value, state);
    }
}

#[cfg(test)]
mod borrow_safety_tests {
    use super::*;

    fn collect_with_roots(stack: &[Value]) -> usize {
        let temp = Vec::new();
        let globals = HashMap::new();
        let modules: Vec<Rc<ModuleInstance>> = Vec::new();
        let frames: Vec<CallFrame> = Vec::new();
        let upvalues: Vec<Rc<RefCell<ObjUpvalue>>> = Vec::new();
        let extras = Vec::new();
        let extra_upvalues: Vec<Rc<RefCell<ObjUpvalue>>> = Vec::new();

        collect(GcRoots {
            temp: &temp,
            stack,
            globals: &globals,
            modules: &modules,
            frames: &frames,
            open_upvalues: &upvalues,
            extra_values: &extras,
            extra_upvalues: &extra_upvalues,
        })
    }

    #[test]
    fn gc_defers_mark_and_sweep_when_an_object_is_borrowed() {
        let leaf = Value::new_string("must survive".to_string());
        let child = Value::new_array(vec![leaf.clone()]);
        let handle = Gc::new(Object::List(vec![child.clone()]));
        register_object(&handle);

        let stack = vec![Value::Object(handle.clone())];
        let borrowed = handle.borrow_mut();

        // During marking, the collector cannot inspect this root. It must
        // cancel the entire collection rather than sweep its children.
        assert_eq!(collect_with_roots(&stack), 0);

        // Even if it is no longer a root, a busy RefCell must not panic during
        // sweep or have its contents cleared. The object is retried later.
        let _ = collect_with_roots(&[]);
        drop(borrowed);

        match &*handle.borrow() {
            Object::List(items) => {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0], child);
            }
            other => panic!("liste attendue après collecte différée, reçu {other:?}"),
        }
        match child {
            Value::Object(child_handle) => match &*child_handle.borrow() {
                Object::List(items) => {
                    assert_eq!(items.len(), 1);
                    assert_eq!(items[0], leaf);
                }
                other => panic!("liste enfant attendue après collecte différée, reçu {other:?}"),
            },
            other => panic!("valeur objet attendue, reçu {other:?}"),
        }
    }

    fn cyclic_garbage(count: usize) {
        for _ in 0..count {
            let handle = Gc::new(Object::List(Vec::new()));
            register_object(&handle);

            if let Object::List(items) = &mut *handle.borrow_mut() {
                items.push(Value::Object(handle.clone()));
            }
        }
    }

    fn current_threshold() -> usize {
        let heap_id = current_heap_id();
        REGISTRY.with(|registry| {
            registry
                .borrow()
                .heaps
                .get(&heap_id)
                .map(|stats| stats.threshold)
                .unwrap_or(256)
        })
    }

    #[test]
    fn threshold_follows_live_heap_not_cyclic_garbage() {
        // Régression : le seuil était calculé sur les objets encore présents
        // AVANT le balayage (cycles inaccessibles compris), donc ×8 à chaque
        // collecte de déchets cycliques.
        for _ in 0..4 {
            cyclic_garbage(20_000);
            collect_with_roots(&[]);
            assert_eq!(current_threshold(), 4096);
        }
    }

    #[test]
    fn sweep_releases_registry_entries_of_destroyed_objects() {
        cyclic_garbage(5_000);
        collect_with_roots(&[]);

        let heap_id = current_heap_id();
        let remaining = REGISTRY.with(|registry| {
            let registry = registry.borrow();
            registry
                .objects
                .iter()
                .filter(|weak| {
                    registry.object_heaps.get(&(weak.as_ptr() as usize)) == Some(&heap_id)
                })
                .count()
        });
        assert_eq!(remaining, 0);
    }

    #[test]
    fn collecting_one_heap_never_breaks_another_vms_objects() {
        let heap_a = new_heap_id();
        let heap_b = new_heap_id();

        let foreign_cycle = {
            let _scope = enter_heap(heap_b);
            let value = Value::new_array(Vec::new());
            let Value::Object(handle) = &value else {
                panic!("objet liste attendu");
            };
            if let Object::List(items) = &mut *handle.borrow_mut() {
                items.push(value.clone());
            }
            value
        };

        {
            let _scope = enter_heap(heap_a);
            // This VM does not have the foreign cycle among its roots. The old
            // thread-wide sweep broke it anyway, corrupting the other VM.
            collect_with_roots(&[]);
        }

        let Value::Object(handle) = foreign_cycle else {
            panic!("objet liste attendu");
        };
        match &*handle.borrow() {
            Object::List(items) => {
                assert_eq!(items.len(), 1);
                let Value::Object(child_handle) = &items[0] else {
                    panic!("l’élément du cycle doit être un objet");
                };
                // Structural equality on a self-referential collection recurses
                // indefinitely. This regression concerns allocation identity.
                assert!(
                    Gc::ptr_eq(&handle, child_handle),
                    "la référence interne doit pointer vers le même objet"
                );
            }
            other => panic!("cycle appartenant à une autre VM altéré : {other:?}"),
        }
    }

    #[test]
    fn defer_collection_resets_the_allocation_counter() {
        cyclic_garbage(10);
        assert_eq!(defer_collection(), 0);
        assert!(!should_collect());
    }
}
