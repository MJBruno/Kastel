//! Exécution de processus externes, native.
//!
//! `os.rs` documentait volontairement l'absence de `system(...)` (surface
//! d'injection de commande shell). Ce module répond au besoin réel
//! (lancer un programme, récupérer stdout/stderr/code) SANS shell :
//! `std::process::Command::new(program).args(arguments)` exécute le
//! programme directement, sans passer par `/bin/sh -c "..."`, donc sans
//! interpolation shell ni risque d'injection — chaque argument reste une
//! chaîne opaque passée telle quelle au programme.
//!
//! Reste hors de portée volontairement : pipes vers un processus déjà lancé,
//! entrée standard, exécution asynchrone/en arrière-plan et arrêt garanti de
//! tout un arbre de processus (le timeout tue le processus directement lancé).

use std::collections::HashMap;
use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::{error::runtime_error::RuntimeError, runtime::value::Value};

/// Limite les octets bruts capturés : au plus 8 Mio par flux, avant conversion
/// en chaînes Kastel. Le décodage UTF-8 avec pertes peut accroître la taille finale.
const MAX_PROCESS_STREAM_OUTPUT_SIZE: usize = 8 * 1024 * 1024;
/// Délai par défaut pour `process_run(program, arguments)` : 30 secondes.
const DEFAULT_PROCESS_TIMEOUT_MS: u64 = 30_000;
/// Un délai explicitement donné ne peut dépasser cinq minutes.
const MAX_PROCESS_TIMEOUT_MS: i64 = 300_000;
/// Après avoir tué l'enfant, ne pas bloquer indéfiniment si un descendant
/// a hérité des pipes de sortie et les garde ouverts.
const PROCESS_READER_DRAIN_GRACE: Duration = Duration::from_millis(250);

fn expect_string(value: &Value) -> Result<String, RuntimeError> {
    value.as_string_value().ok_or(RuntimeError::TypeError)
}

fn expect_string_array(value: &Value) -> Result<Vec<String>, RuntimeError> {
    match value {
        Value::Object(handle) => match &*handle.borrow() {
            crate::runtime::object::Object::Array(items) => {
                items.iter().map(expect_string).collect()
            }
            crate::runtime::object::Object::Tuple(items) => {
                items.iter().map(expect_string).collect()
            }
            _ => Err(RuntimeError::TypeError),
        },
        _ => Err(RuntimeError::TypeError),
    }
}

fn process_error(program: &str, error: io::Error) -> RuntimeError {
    RuntimeError::ModuleError(format!("process.run: {program}: {error}"))
}

/// Capture au plus `limit` octets. Au premier dépassement, ferme le flux en
/// retournant immédiatement et signale l'événement au parent, qui tue l'enfant.
/// Cela évite qu'un descendant conservant le pipe ouvert bloque la capture.
fn capture_bounded<R: Read>(
    mut reader: R,
    limit: usize,
    exceeded: &AtomicBool,
) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut chunk = [0_u8; 8192];

    loop {
        let count = match reader.read(&mut chunk) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            return Ok(output);
        }

        let remaining = limit.saturating_sub(output.len());
        let keep = count.min(remaining);
        if keep > 0 {
            output.try_reserve_exact(keep).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::Other,
                    format!("cannot reserve process output buffer: {error}"),
                )
            })?;
            output.extend_from_slice(&chunk[..keep]);
        }
        if keep < count {
            exceeded.store(true, Ordering::Release);
            return Ok(output);
        }
    }
}

fn spawn_output_reader<R: Read + Send + 'static>(
    reader: R,
    exceeded: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    name: &'static str,
) -> io::Result<JoinHandle<io::Result<Vec<u8>>>> {
    thread::Builder::new().name(name.to_string()).spawn(move || {
        let result = capture_bounded(reader, MAX_PROCESS_STREAM_OUTPUT_SIZE, &exceeded);
        if result.is_err() {
            failed.store(true, Ordering::Release);
        }
        result
    })
}

fn wait_after_termination(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn join_output_reader(
    handle: JoinHandle<io::Result<Vec<u8>>>,
    program: &str,
    stream: &str,
) -> Result<Vec<u8>, RuntimeError> {
    handle
        .join()
        .map_err(|_| {
            process_error(
                program,
                io::Error::new(
                    io::ErrorKind::Other,
                    format!("{stream} reader thread panicked"),
                ),
            )
        })?
        .map_err(|error| process_error(program, error))
}

/// `process_run(program, arguments[, timeout_ms])` : lance `program` avec la
/// liste d'arguments donnée (pas de shell), attend qu'il se termine, et
/// renvoie `{ stdout: str, stderr: str, code: int, success: bool }`.
/// Le délai vaut 30 secondes par défaut ; la troisième valeur peut le régler
/// entre 1 et 300000 millisecondes.
///
/// Un `code` de -1 signale un processus terminé par un signal (pas de
/// code de sortie côté Unix) plutôt qu'un vrai code de sortie 255 —
/// distinct et sans ambiguïté avec un `exit(255)` explicite du programme.
///
/// Lève une exception si le programme ne peut pas être lancé, si stdout/stderr
/// dépasse la limite de capture de 8 Mio par flux ou si le délai est dépassé.
/// Un code de sortie non nul reste un résultat normal : vérifier `success`.
pub fn native_process_run(args: &[Value]) -> Result<Value, RuntimeError> {
    if !(2..=3).contains(&args.len()) {
        return Err(RuntimeError::WrongArgumentCount {
            expected: if args.len() < 2 { 2 } else { 3 },
            found: args.len(),
        });
    }

    let program = expect_string(&args[0])?;
    let arguments = expect_string_array(&args[1])?;
    let timeout_ms = match args.get(2) {
        None => DEFAULT_PROCESS_TIMEOUT_MS,
        Some(Value::Integer(milliseconds))
            if (1..=MAX_PROCESS_TIMEOUT_MS).contains(milliseconds) =>
        {
            *milliseconds as u64
        }
        Some(Value::Integer(milliseconds)) => {
            return Err(RuntimeError::ModuleError(format!(
                "process.run: timeout_ms must be between 1 and {MAX_PROCESS_TIMEOUT_MS}, got {milliseconds}"
            )));
        }
        Some(_) => return Err(RuntimeError::TypeError),
    };
    let timeout = Duration::from_millis(timeout_ms);

    let mut child = Command::new(&program)
        .args(&arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| process_error(&program, error))?;

    // `Command::output()` conserve sans plafond toute la sortie du programme.
    // Deux lecteurs parallèles empêchent les deadlocks lorsque les deux pipes
    // sont alimentés simultanément, tout en bornant la mémoire consommée.
    let stdout_pipe = match child.stdout.take() {
        Some(pipe) => pipe,
        None => {
            wait_after_termination(&mut child);
            return Err(process_error(
                &program,
                io::Error::new(io::ErrorKind::Other, "stdout pipe was not available"),
            ));
        }
    };
    let stderr_pipe = match child.stderr.take() {
        Some(pipe) => pipe,
        None => {
            wait_after_termination(&mut child);
            return Err(process_error(
                &program,
                io::Error::new(io::ErrorKind::Other, "stderr pipe was not available"),
            ));
        }
    };

    let exceeded = Arc::new(AtomicBool::new(false));
    let capture_failed = Arc::new(AtomicBool::new(false));
    let stdout_reader = match spawn_output_reader(
        stdout_pipe,
        Arc::clone(&exceeded),
        Arc::clone(&capture_failed),
        "kastel-process-stdout",
    ) {
        Ok(handle) => handle,
        Err(error) => {
            wait_after_termination(&mut child);
            return Err(process_error(&program, error));
        }
    };
    let stderr_reader = match spawn_output_reader(
        stderr_pipe,
        Arc::clone(&exceeded),
        Arc::clone(&capture_failed),
        "kastel-process-stderr",
    ) {
        Ok(handle) => handle,
        Err(error) => {
            wait_after_termination(&mut child);
            let _ = stdout_reader.join();
            return Err(process_error(&program, error));
        }
    };

    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        if exceeded.load(Ordering::Acquire) || capture_failed.load(Ordering::Acquire) {
            let _ = child.kill();
            break child
                .wait()
                .map_err(|error| process_error(&program, error))?;
        }

        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() >= timeout => {
                timed_out = true;
                let _ = child.kill();
                break child
                    .wait()
                    .map_err(|error| process_error(&program, error))?;
            }
            Ok(None) => {
                let remaining = timeout.saturating_sub(started.elapsed());
                thread::sleep(Duration::from_millis(10).min(remaining));
            }
            Err(error) => {
                wait_after_termination(&mut child);
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(process_error(&program, error));
            }
        }
    };

    // Une sortie excessive ou un timeout a déjà tué le processus direct.
    // Attendre brièvement les lecteurs, mais ne jamais rester bloqué si un
    // descendant conserve un pipe hérité ouvert.
    if timed_out || exceeded.load(Ordering::Acquire) || capture_failed.load(Ordering::Acquire) {
        let drain_deadline = Instant::now() + PROCESS_READER_DRAIN_GRACE;
        while (!stdout_reader.is_finished() || !stderr_reader.is_finished())
            && Instant::now() < drain_deadline
        {
            thread::sleep(Duration::from_millis(5));
        }

        if exceeded.load(Ordering::Acquire) {
            return Err(RuntimeError::ModuleError(format!(
                "process.run: {program}: stdout or stderr exceeded the {}-byte per-stream capture limit; complete output was not returned",
                MAX_PROCESS_STREAM_OUTPUT_SIZE
            )));
        }
        if timed_out {
            return Err(RuntimeError::ModuleError(format!(
                "process.run: {program}: exceeded its timeout of {timeout_ms} ms; the direct child was terminated"
            )));
        }
        if !stdout_reader.is_finished() || !stderr_reader.is_finished() {
            return Err(RuntimeError::ModuleError(format!(
                "process.run: {program}: output reader did not stop after the child was terminated"
            )));
        }
    }

    // Joindre les deux lecteurs avant de propager une erreur évite de laisser
    // un thread de capture détaché si l'autre flux a échoué.
    let stdout_result = join_output_reader(stdout_reader, &program, "stdout");
    let stderr_result = join_output_reader(stderr_reader, &program, "stderr");
    let stdout_bytes = stdout_result?;
    let stderr_bytes = stderr_result?;

    let stdout = String::from_utf8_lossy(&stdout_bytes).into_owned();
    let stderr = String::from_utf8_lossy(&stderr_bytes).into_owned();
    let code = status.code().unwrap_or(-1) as i64;

    Ok(Value::new_record(vec![
        ("stdout".to_string(), Value::new_string(stdout)),
        ("stderr".to_string(), Value::new_string(stderr)),
        ("code".to_string(), Value::Integer(code)),
        (
            "success".to_string(),
            Value::Boolean(status.success()),
        ),
    ]))
}

fn register_one(globals: &mut HashMap<String, Value>, name: &str, function: super::NativeFn) {
    globals.insert(name.to_string(), Value::NativeFunction(function));
}

pub fn register(globals: &mut HashMap<String, Value>) {
    register_one(globals, "process_run", native_process_run);
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::object::Object;

    fn string(value: &str) -> Value {
        Value::new_string(value.to_string())
    }

    fn strings(values: &[&str]) -> Value {
        Value::new_array(values.iter().map(|value| string(value)).collect())
    }

    #[test]
    fn bounded_capture_accepts_exact_limit_and_preserves_bytes() {
        let input = b"abcdef";
        let exceeded = AtomicBool::new(false);
        let output = capture_bounded(&input[..], input.len(), &exceeded).unwrap();
        assert_eq!(&output[..], &input[..]);
        assert!(!exceeded.load(Ordering::Acquire));
    }

    #[test]
    fn bounded_capture_stops_at_limit_and_signals_oversized_output() {
        let input = b"abcdef";
        let exceeded = AtomicBool::new(false);
        let output = capture_bounded(&input[..], 3, &exceeded).unwrap();
        assert_eq!(&output[..], &b"abc"[..]);
        assert!(exceeded.load(Ordering::Acquire));
    }

    #[test]
    fn process_run_rejects_invalid_shapes_before_launching() {
        assert!(matches!(native_process_run(&[]), Err(RuntimeError::WrongArgumentCount { .. })));
        assert!(matches!(
            native_process_run(&[string("echo")]),
            Err(RuntimeError::WrongArgumentCount { .. })
        ));
        assert!(matches!(
            native_process_run(&[Value::Integer(1), strings(&[])]),
            Err(RuntimeError::TypeError)
        ));
        assert!(matches!(
            native_process_run(&[string("echo"), Value::Integer(1)]),
            Err(RuntimeError::TypeError)
        ));
    }

    #[test]
    fn process_run_rejects_invalid_timeout_values_before_launching() {
        assert!(matches!(
            native_process_run(&[string("unused"), strings(&[]), Value::Integer(0)]),
            Err(RuntimeError::ModuleError(message)) if message.contains("between 1 and 300000")
        ));
        assert!(matches!(
            native_process_run(&[string("unused"), strings(&[]), Value::Integer(300_001)]),
            Err(RuntimeError::ModuleError(message)) if message.contains("between 1 and 300000")
        ));
        assert!(matches!(
            native_process_run(&[string("unused"), strings(&[]), Value::new_string("slow".to_string())]),
            Err(RuntimeError::TypeError)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn process_run_terminates_direct_child_when_timeout_expires() {
        let started = Instant::now();
        let result = native_process_run(&[
            string("/bin/sleep"),
            strings(&["5"]),
            Value::Integer(100),
        ]);
        let elapsed = started.elapsed();
        let error = result.expect_err("sleep must exceed the requested timeout");
        assert!(format!("{error}").contains("exceeded its timeout"));
        assert!(elapsed < Duration::from_secs(3), "timeout took too long: {elapsed:?}");
    }

    #[cfg(windows)]
    #[test]
    fn process_run_terminates_direct_child_when_timeout_expires() {
        let started = Instant::now();
        let result = native_process_run(&[
            string("powershell.exe"),
            strings(&[
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 5",
            ]),
            Value::Integer(100),
        ]);
        let elapsed = started.elapsed();
        let error = result.expect_err("Start-Sleep must exceed the requested timeout");
        assert!(format!("{error}").contains("exceeded its timeout"));
        assert!(elapsed < Duration::from_secs(3), "timeout took too long: {elapsed:?}");
    }

    #[test]
    fn process_run_executes_the_current_test_binary_without_a_shell() {
        let executable = std::env::current_exe().expect("current_exe disponible");
        let executable = executable.to_string_lossy().into_owned();

        let result = native_process_run(&[string(&executable), strings(&["--help"])])
            .expect("le binaire de test doit pouvoir être lancé");

        match result {
            Value::Object(handle) => match &*handle.borrow() {
                Object::Record(fields) => {
                    let success = fields
                        .iter()
                        .find(|(name, _)| name == "success")
                        .map(|(_, value)| value);
                    assert_eq!(success, Some(&Value::Boolean(true)));
                }
                other => panic!("record attendu, reçu {other:?}"),
            },
            other => panic!("record attendu, reçu {other:?}"),
        }
    }
}
