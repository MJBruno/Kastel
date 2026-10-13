use std::sync::atomic::{AtomicUsize, Ordering};

use super::VirtualMachine;
use super::bytecode::frame_closure;
use crate::error::runtime_error::RuntimeError;

/// Nombre maximal de valeurs de pile affichées par instruction. Afficher
/// toute la pile rend la trace quadratique : avec une récursion profonde
/// (jusqu'à `MAX_CALL_DEPTH` frames), chaque instruction imprimait des
/// centaines de milliers de valeurs, et `cargo test` capture cette sortie
/// en mémoire (plusieurs dizaines de Go).
const TRACE_STACK_TOP: usize = 8;

/// Nombre maximal d'instructions tracées pour tout le process. Au-delà, la
/// trace est coupée une fois pour toutes avec un message explicite : la
/// sortie reste bornée quel que soit le programme exécuté.
const TRACE_MAX_INSTRUCTIONS: usize = 200_000;

static TRACED_INSTRUCTIONS: AtomicUsize = AtomicUsize::new(0);

impl VirtualMachine {
    fn print_stack(&self) {
        print!("          ");

        let len = self.stack.len();
        let skipped = len.saturating_sub(TRACE_STACK_TOP);

        if skipped > 0 {
            print!(" [ … +{skipped} ]");
        }

        for value in &self.stack[skipped..] {
            print!(" [ {} ]", value);
        }

        println!();
    }

    pub(crate) fn debug_machine(&mut self) -> Result<(), RuntimeError> {
        let traced = TRACED_INSTRUCTIONS.fetch_add(1, Ordering::Relaxed);

        if traced >= TRACE_MAX_INSTRUCTIONS {
            if traced == TRACE_MAX_INSTRUCTIONS {
                println!(
                    "[debug_trace] trace interrompue après {TRACE_MAX_INSTRUCTIONS} instructions"
                );
            }
            return Ok(());
        }

        self.print_stack();

        let (ip, chunk) = {
            let frame = self.current_frame()?;
            let closure = frame_closure(&frame.closure);
            // `chunk` est un `Rc<Chunk>` : ce clone ne copie pas le bytecode.
            (frame.ip, closure.function.chunk.clone())
        };

        chunk.disassemble_instruction(ip);
        Ok(())
    }
}
