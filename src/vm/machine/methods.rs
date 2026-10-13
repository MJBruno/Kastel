use std::{cell::RefCell, rc::Rc};

use super::VirtualMachine;
use super::bytecode::frame_closure;

use crate::{
    error::runtime_error::RuntimeError,
    frontend::ast::CONSTRUCTOR_NAME,
    runtime::{channel::ChannelState, gc_handle::Gc, object::Object, value::Value},
    stdlib::{dict, list},
    vm::machine::scheduler::{MAIN_TASK_ID, PollOutcome, Scheduler},
};

impl VirtualMachine {
    pub(crate) fn select_channels(&mut self) -> Result<(), RuntimeError> {
        let collection = self.pop()?;
        let timeout_value = self.pop()?;

        let timeout_ms = match timeout_value {
            Value::None => None,
            Value::Integer(milliseconds) if milliseconds >= 0 => Some(milliseconds as u64),
            _ => return Err(RuntimeError::TypeError),
        };

        let count = collection.array_len()?;
        if count == 0 {
            return Err(RuntimeError::InvalidFunction);
        }

        // Syntax des cas :
        //   channel             => réception
        //   (channel, value)    => envoi
        // `waiting_select_channels` conserve uniquement les channels ; la
        // seconde liste parallèle indique les valeurs d'envoi éventuelles.
        let mut channels: Vec<(Rc<RefCell<ChannelState>>, Value)> = Vec::with_capacity(count);
        let mut send_values: Vec<Option<Value>> = Vec::with_capacity(count);

        for index in 0..count {
            let case = collection.array_get(index)?;

            let Value::Object(handle) = &case else {
                return Err(RuntimeError::TypeError);
            };

            let (channel, channel_value, send_value) = {
                let object = handle.borrow();
                match &*object {
                    Object::Channel(channel) => (channel.clone(), case.clone(), None),
                    Object::Tuple(elements) if elements.len() == 2 => {
                        let channel_value = elements[0].clone();
                        let send_value = elements[1].clone();
                        let Value::Object(channel_handle) = &channel_value else {
                            return Err(RuntimeError::TypeError);
                        };
                        let channel = {
                            let channel_object = channel_handle.borrow();
                            match &*channel_object {
                                Object::Channel(channel) => channel.clone(),
                                _ => return Err(RuntimeError::TypeError),
                            }
                        };
                        (channel, channel_value, Some(send_value))
                    }
                    Object::Tuple(_) => return Err(RuntimeError::TypeError),
                    _ => return Err(RuntimeError::TypeError),
                }
            };

            channels.push((channel, channel_value));
            send_values.push(send_value);
        }

        let deadline = timeout_ms
            .map(|milliseconds| {
                std::time::Instant::now()
                    .checked_add(std::time::Duration::from_millis(milliseconds))
                    .ok_or(RuntimeError::InvalidFunction)
            })
            .transpose()?;

        let scheduler = self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

        loop {
            for (index, (channel, _)) in channels.iter().enumerate() {
                match &send_values[index] {
                    None => {
                        let received = { channel.borrow_mut().try_recv() };
                        if let Some(value) = received {
                            self.push(Value::new_tuple(vec![
                                Value::Integer(index as i64),
                                value,
                                Value::Boolean(false),
                            ]));
                            Scheduler::wake_one_channel_sender_for_public(&scheduler, channel);
                            return Ok(());
                        }

                        if channel.borrow().is_closed() {
                            self.push(Value::new_tuple(vec![
                                Value::Integer(index as i64),
                                Value::None,
                                Value::Boolean(true),
                            ]));
                            return Ok(());
                        }
                    }

                    Some(value) => {
                        if channel.borrow().is_closed() {
                            self.push(Value::new_tuple(vec![
                                Value::Integer(index as i64),
                                Value::None,
                                Value::Boolean(true),
                            ]));
                            return Ok(());
                        }

                        // Un send est immédiatement prêt s'il peut réveiller
                        // un receveur, ou s'il reste de la place dans le buffer.
                        if Scheduler::wake_one_channel(&scheduler, channel, value.clone())? {
                            self.push(Value::new_tuple(vec![
                                Value::Integer(index as i64),
                                Value::None,
                                Value::Boolean(false),
                            ]));
                            return Ok(());
                        }

                        if !channel.borrow().is_full() {
                            channel.borrow_mut().send(value.clone());
                            self.push(Value::new_tuple(vec![
                                Value::Integer(index as i64),
                                Value::None,
                                Value::Boolean(false),
                            ]));
                            return Ok(());
                        }
                    }
                }
            }

            if let Some(stop_at) = deadline
                && std::time::Instant::now() >= stop_at
            {
                self.push(Value::new_tuple(vec![
                    Value::Integer(-1),
                    Value::None,
                    Value::Boolean(false),
                ]));
                return Ok(());
            }

            if self.task_id.is_some() {
                self.wait_on_select(channels.clone(), send_values.clone())?;

                if let Some(stop_at) = deadline {
                    let remaining = stop_at.saturating_duration_since(std::time::Instant::now());
                    let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                    let timer_deadline = Scheduler::sleep_task(&scheduler, task_id, remaining)?;
                    self.waiting_timer = Some(timer_deadline);
                }

                return Ok(());
            }

            let mut roots = Vec::with_capacity(channels.len() * 2);
            for (index, (_, value)) in channels.iter().enumerate() {
                roots.push(value.clone());
                if let Some(send_value) = &send_values[index] {
                    roots.push(send_value.clone());
                }
            }
            let _pinned = self.pin_roots_with(&roots);

            match Scheduler::poll_until(&scheduler, deadline)? {
                PollOutcome::Progressed => {}
                PollOutcome::DeadlineReached => {
                    self.push(Value::new_tuple(vec![
                        Value::Integer(-1),
                        Value::None,
                        Value::Boolean(false),
                    ]));
                    return Ok(());
                }
                PollOutcome::Idle => {
                    return Err(RuntimeError::TaskDeadlock);
                }
            }
        }
    }

    // ============================================================
    //                     METHOD RESOLUTION
    // ============================================================

    /// Recherche une surcharge dans une collection de closures selon une
    /// seule règle d'arité. Une méthode d'instance ou d'enum possède un
    /// `self` implicite ; une méthode statique n'en possède pas.
    ///
    /// Retourne la surcharge exacte et, séparément, la première arité
    /// déclarée disponible pour construire un diagnostic d'arité.
    pub(crate) fn find_value_overload(
        overloads: &[Value],
        arg_count: usize,
        implicit_receiver_arity: usize,
    ) -> (Option<Value>, Option<usize>) {
        let mut declared_arity = None;

        for value in overloads {
            let Value::Object(handle) = value else {
                continue;
            };

            let object = handle.borrow();
            let Object::Closure(closure) = &*object else {
                continue;
            };

            let Some(visible_arity) = closure.function.arity.checked_sub(implicit_receiver_arity)
            else {
                continue;
            };

            declared_arity.get_or_insert(visible_arity);

            if visible_arity == arg_count {
                return (Some(value.clone()), declared_arity);
            }
        }

        (None, declared_arity)
    }

    pub(crate) fn find_class_method_from(
        class: Gc<Object>,
        name: &str,
        arg_count: usize,
    ) -> Option<Value> {
        let object = class.borrow();
        let Object::Class { methods, .. } = &*object else {
            return None;
        };

        let overloads = methods.get(name)?;
        Self::find_value_overload(overloads, arg_count, 1).0
    }

    pub(crate) fn class_method_arities(class: Gc<Object>, name: &str) -> Vec<usize> {
        let object = class.borrow();
        let Object::Class { methods, .. } = &*object else {
            return Vec::new();
        };

        let mut arities = methods
            .get(name)
            .into_iter()
            .flat_map(|overloads| overloads.iter())
            .filter_map(|method| match method {
                Value::Object(handle) => {
                    let object = handle.borrow();
                    match &*object {
                        Object::Closure(closure) => closure.function.arity.checked_sub(1),
                        _ => None,
                    }
                }
                _ => None,
            })
            .collect::<Vec<_>>();

        arities.sort_unstable();
        arities.dedup();
        arities
    }

    // ============================================================
    //                            RANGE
    // ============================================================

    /// Méthodes d'un `range(...)` : `size()`, `is_empty()`, `start()`,
    /// `stop()`, `step()`, `to_string()`. `None` si `name` n'en fait pas
    /// partie (la VM bascule alors sur les méthodes d'itérateur).
    fn range_method(
        name: &str,
        start: f64,
        stop: f64,
        step: f64,
        receiver: &Value,
        arg_count: usize,
    ) -> Result<Option<Value>, RuntimeError> {
        if !matches!(
            name,
            "size" | "is_empty" | "start" | "stop" | "step" | "to_string"
        ) {
            return Ok(None);
        }

        if arg_count != 0 {
            return Err(RuntimeError::WrongArgumentCount {
                expected: 0,
                found: arg_count,
            });
        }

        // `range()` n'accepte que des entiers et un pas non nul.
        let (start, stop, step) = (start as i128, stop as i128, step as i128);

        let size = if step > 0 && start < stop {
            (stop - start + step - 1) / step
        } else if step < 0 && start > stop {
            (start - stop + (-step) - 1) / (-step)
        } else {
            0
        };

        let value = match name {
            "size" => Value::Integer(size as i64),
            "is_empty" => Value::Boolean(size == 0),
            "start" => Value::Integer(start as i64),
            "stop" => Value::Integer(stop as i64),
            "step" => Value::Integer(step as i64),
            _ => Value::new_string(receiver.to_string()),
        };

        Ok(Some(value))
    }

    // ============================================================
    //                  VISIBILITÉ DES MEMBRES
    // ============================================================

    /// Classe du code en cours d'exécution (`None` hors d'une méthode).
    /// Les closures créées dans une méthode héritent de son propriétaire
    /// de classe afin de conserver les règles de visibilité.
    pub(crate) fn caller_owner_class(&self) -> Option<Gc<Object>> {
        let frame = self.frames.last()?;

        frame_closure(&frame.closure).owner_class.clone()
    }

    /// Il n'existe plus de sous-classes en Kastel. Le mot-clé `protected`,
    /// conservé pour compatibilité, est donc limité à la classe déclarante.
    fn is_same_class(caller: Option<Gc<Object>>, owner: &Gc<Object>) -> bool {
        caller
            .as_ref()
            .is_some_and(|current| Gc::ptr_eq(current, owner))
    }

    /// `new C(...)` : le constructeur est toujours celui de `C`. Il n'existe
    /// aucun constructeur hérité.
    pub(crate) fn ensure_constructor_access(&self, class: &Gc<Object>) -> Result<(), RuntimeError> {
        let (declares, is_private, is_protected, class_name) = {
            let object = class.borrow();

            match &*object {
                Object::Class {
                    name,
                    methods,
                    private_members,
                    protected_members,
                    ..
                } => (
                    methods.contains_key(CONSTRUCTOR_NAME),
                    private_members.contains(CONSTRUCTOR_NAME),
                    protected_members.contains(CONSTRUCTOR_NAME),
                    name.clone(),
                ),

                _ => return Ok(()),
            }
        };

        if !declares {
            return Ok(());
        }

        let caller = self.caller_owner_class();
        let allowed = if is_private || is_protected {
            Self::is_same_class(caller, class)
        } else {
            true
        };

        if allowed {
            return Ok(());
        }

        if is_protected {
            Err(RuntimeError::ProtectedMemberAccess {
                class_name,
                member: CONSTRUCTOR_NAME.to_string(),
            })
        } else {
            Err(RuntimeError::PrivateMemberAccess {
                class_name,
                member: CONSTRUCTOR_NAME.to_string(),
            })
        }
    }

    /// Refuse l'accès à `receiver.name` si `name` est un membre `private`
    /// déclaré par une classe de `receiver` et que le code appelant n'est
    /// PAS une méthode de cette classe.
    ///
    /// Sans effet sur les valeurs qui ne sont pas des instances : le typage
    /// reste dynamique, seule la visibilité déclarée est contrôlée.
    pub(crate) fn ensure_member_access(
        &self,
        receiver: &Value,
        name: &str,
    ) -> Result<(), RuntimeError> {
        let Value::Object(handle) = receiver else {
            return Ok(());
        };

        // `NomClasse.membre` : accès STATIQUE, directement sur la classe
        // (jamais hérité, donc pas de remontée de hiérarchie ici — voir
        // `ensure_static_member_access`).
        if matches!(&*handle.borrow(), Object::Class { .. }) {
            return self.ensure_static_member_access(handle, name);
        }

        let class = {
            let object = handle.borrow();

            match &*object {
                Object::Instance {
                    class: Some(class), ..
                } => class.clone(),

                _ => return Ok(()),
            }
        };

        let (is_private, is_protected, class_name) = {
            let object = class.borrow();

            match &*object {
                Object::Class {
                    name: class_name,
                    private_members,
                    protected_members,
                    ..
                } => (
                    private_members.contains(name),
                    protected_members.contains(name),
                    class_name.clone(),
                ),

                _ => return Ok(()),
            }
        };

        if !is_private && !is_protected {
            return Ok(());
        }

        let caller = self.caller_owner_class();
        let allowed = Self::is_same_class(caller, &class);

        if allowed {
            return Ok(());
        }

        if is_protected {
            return Err(RuntimeError::ProtectedMemberAccess {
                class_name,
                member: name.to_string(),
            });
        }

        Err(RuntimeError::PrivateMemberAccess {
            class_name,
            member: name.to_string(),
        })
    }

    /// Comme `ensure_member_access`, pour un accès STATIQUE
    /// (`NomClasse.membre`) : les membres statiques ne sont pas hérités, donc
    /// seule la classe désignée elle-même est consultée (pas sa hiérarchie).
    fn ensure_static_member_access(
        &self,
        class: &Gc<Object>,
        name: &str,
    ) -> Result<(), RuntimeError> {
        let (is_private, is_protected, class_name) = {
            let object = class.borrow();

            match &*object {
                Object::Class {
                    name: class_name,
                    private_members,
                    protected_members,
                    ..
                } => (
                    private_members.contains(name),
                    protected_members.contains(name),
                    class_name.clone(),
                ),

                _ => return Ok(()),
            }
        };

        if !is_private && !is_protected {
            return Ok(());
        }

        let caller = self.caller_owner_class();
        let allowed = Self::is_same_class(caller, class);

        if allowed {
            return Ok(());
        }

        if is_protected {
            Err(RuntimeError::ProtectedMemberAccess {
                class_name,
                member: name.to_string(),
            })
        } else {
            Err(RuntimeError::PrivateMemberAccess {
                class_name,
                member: name.to_string(),
            })
        }
    }

    // ============================================================
    //                     INVOKE METHOD
    // ============================================================

    // ============================================================
    //                    OPTION / RESULT
    // ============================================================

    fn invoke_option_method(
        &mut self,
        method: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        self.with_temp_roots(args, |vm| vm.invoke_option_method_inner(method, args))
    }

    fn invoke_option_method_inner(
        &mut self,
        method: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let value = match &args[0] {
            Value::None => None,
            Value::Object(handle) => {
                let object = handle.borrow();
                match &*object {
                    Object::Option(value) => value.clone(),
                    _ => {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method.to_string(),
                            suggestion: None,
                        });
                    }
                }
            }
            _ => {
                return Err(RuntimeError::ObjectFieldNotFound {
                    name: method.to_string(),
                    suggestion: None,
                });
            }
        };

        match method {
            "is_some" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(Value::Boolean(value.is_some()))
            }

            "is_none" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(Value::Boolean(value.is_none()))
            }

            "unwrap" | "expect" => {
                let message = if method == "expect" {
                    if args.len() != 2 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 1,
                            found: args.len() - 1,
                        });
                    }
                    Some(args[1].as_string_value().ok_or(RuntimeError::TypeError)?)
                } else {
                    if args.len() != 1 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 0,
                            found: args.len() - 1,
                        });
                    }
                    None
                };

                value.ok_or(RuntimeError::OptionUnwrap { message })
            }

            "unwrap_or" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }
                Ok(value.unwrap_or_else(|| args[1].clone()))
            }

            "map" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }

                match value {
                    Some(inner) => Ok(Value::new_some(
                        self.invoke_sync(args[1].clone(), &[inner])?,
                    )),
                    None => Ok(Value::None),
                }
            }

            "and_then" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }

                match value {
                    Some(inner) => {
                        let result = self.invoke_sync(args[1].clone(), &[inner])?;
                        if matches!(result, Value::None)
                            || matches!(
                                &result,
                                Value::Object(handle)
                                    if matches!(&*handle.borrow(), Object::Option(_))
                            )
                        {
                            Ok(result)
                        } else {
                            Err(RuntimeError::TypeError)
                        }
                    }
                    None => Ok(Value::None),
                }
            }

            "ok_or" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }

                match value {
                    Some(inner) => Ok(Value::new_ok(inner)),
                    None => Ok(Value::new_err(args[1].clone())),
                }
            }

            "to_string" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(Value::new_string(match value {
                    Some(value) => format!("Some({value})"),
                    None => "None".to_string(),
                }))
            }

            _ => Err(RuntimeError::ObjectFieldNotFound {
                name: method.to_string(),
                suggestion: None,
            }),
        }
    }

    fn invoke_result_method(
        &mut self,
        method: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        self.with_temp_roots(args, |vm| vm.invoke_result_method_inner(method, args))
    }

    fn invoke_result_method_inner(
        &mut self,
        method: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let (ok, value) = match &args[0] {
            Value::Object(handle) => {
                let object = handle.borrow();
                match &*object {
                    Object::Result { ok, value } => (*ok, value.clone()),
                    _ => {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method.to_string(),
                            suggestion: None,
                        });
                    }
                }
            }
            _ => {
                return Err(RuntimeError::ObjectFieldNotFound {
                    name: method.to_string(),
                    suggestion: None,
                });
            }
        };

        match method {
            "is_ok" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(Value::Boolean(ok))
            }

            "is_err" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(Value::Boolean(!ok))
            }

            "unwrap" | "expect" => {
                let message = if method == "expect" {
                    if args.len() != 2 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 1,
                            found: args.len() - 1,
                        });
                    }
                    Some(args[1].as_string_value().ok_or(RuntimeError::TypeError)?)
                } else {
                    if args.len() != 1 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 0,
                            found: args.len() - 1,
                        });
                    }
                    None
                };

                if ok {
                    Ok(value)
                } else {
                    Err(RuntimeError::ResultUnwrap {
                        message,
                        expected: "Ok",
                    })
                }
            }

            "unwrap_err" | "expect_err" => {
                let message = if method == "expect_err" {
                    if args.len() != 2 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 1,
                            found: args.len() - 1,
                        });
                    }
                    Some(args[1].as_string_value().ok_or(RuntimeError::TypeError)?)
                } else {
                    if args.len() != 1 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 0,
                            found: args.len() - 1,
                        });
                    }
                    None
                };

                if ok {
                    Err(RuntimeError::ResultUnwrap {
                        message,
                        expected: "Err",
                    })
                } else {
                    Ok(value)
                }
            }

            "unwrap_or" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }
                Ok(if ok { value } else { args[1].clone() })
            }

            "map" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }
                if ok {
                    Ok(Value::new_ok(self.invoke_sync(args[1].clone(), &[value])?))
                } else {
                    Ok(Value::new_err(value))
                }
            }

            "map_err" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }
                if ok {
                    Ok(Value::new_ok(value))
                } else {
                    Ok(Value::new_err(self.invoke_sync(args[1].clone(), &[value])?))
                }
            }

            "and_then" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 1,
                        found: args.len() - 1,
                    });
                }
                if ok {
                    let result = self.invoke_sync(args[1].clone(), &[value])?;
                    if matches!(
                        &result,
                        Value::Object(handle)
                            if matches!(&*handle.borrow(), Object::Result { .. })
                    ) {
                        Ok(result)
                    } else {
                        Err(RuntimeError::TypeError)
                    }
                } else {
                    Ok(Value::new_err(value))
                }
            }

            "ok" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(if ok {
                    Value::new_some(value)
                } else {
                    Value::None
                })
            }

            "err" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(if ok {
                    Value::None
                } else {
                    Value::new_some(value)
                })
            }

            "to_string" => {
                if args.len() != 1 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 0,
                        found: args.len() - 1,
                    });
                }
                Ok(Value::new_string(if ok {
                    format!("Ok({value})")
                } else {
                    format!("Err({value})")
                }))
            }

            _ => Err(RuntimeError::ObjectFieldNotFound {
                name: method.to_string(),
                suggestion: None,
            }),
        }
    }

    pub(crate) fn op_invoke_method(
        &mut self,
        method_constant: usize,
        arg_count: usize,
    ) -> Result<(), RuntimeError> {
        let method_constant = method_constant
            .try_into()
            .map_err(|_| RuntimeError::InvalidFunction)?;

        let method_value = self.read_constant(method_constant)?;

        let method_name = method_value
            .as_string_value()
            .ok_or(RuntimeError::TypeError)?;

        let required = arg_count
            .checked_add(1)
            .ok_or(RuntimeError::InvalidFunction)?;

        if self.stack.len() < required {
            return Err(RuntimeError::StackUnderflow);
        }

        let receiver_index = self.stack.len() - required;
        let receiver = self.stack[receiver_index].clone();
        let args = self.stack[receiver_index..].to_vec();

        self.stack.truncate(receiver_index);

        // `iter()` : convention unique pour obtenir un itérateur (la syntaxe
        // principale reste `for x in collection`).
        if method_name == "iter"
            && !matches!(&receiver, Value::Object(handle) if matches!(&*handle.borrow(), Object::Instance { .. }))
        {
            if arg_count != 0 {
                return Err(RuntimeError::WrongArgumentCount {
                    expected: 0,
                    found: arg_count,
                });
            }

            self.push(receiver.to_iterator()?);
            return Ok(());
        }

        // Ancien nom, supprimé au profit de `iter()`.
        if method_name == "to_iterator" {
            return Err(crate::stdlib::renamed_method_error("to_iterator", "iter()"));
        }

        let result = match &receiver {
            Value::None => self.invoke_option_method(&method_name, &args)?,

            Value::Range { start, stop, step } => {
                // API standard : size(), is_empty(), start(), stop(), step(),
                // to_string(). Le reste (map, filter, take...) passe par
                // l'itérateur.
                match Self::range_method(&method_name, *start, *stop, *step, &receiver, arg_count)?
                {
                    Some(result) => result,

                    None => {
                        let iterator = receiver.to_iterator()?;

                        let mut iterator_args = args.clone();
                        iterator_args[0] = iterator;

                        self.invoke_iterator_method(&method_name, &iterator_args)?
                    }
                }
            }

            Value::Object(handle) => {
                let object_kind = {
                    let object = handle.borrow();

                    match &*object {
                        Object::Instance { .. } => 0,
                        Object::Iterator(_) => 1,
                        Object::String(_) => 2,
                        Object::List(_) => 3,
                        Object::Dict(_) => 4,
                        Object::Tuple(_) => 6,
                        Object::Module(_) => 7,
                        Object::Set(_) => 8,
                        Object::Record(_) => 9,
                        Object::EnumVariant { .. } => 10,
                        Object::Class { .. } => 11,
                        Object::Option(_) => 12,
                        Object::Result { .. } => 13,
                        Object::Error { .. } => 14,
                        Object::Task(_) => 15,
                        Object::Channel(_) => 16,
                        Object::Mutex(_) => 17,
                        Object::WaitGroup(_) => 18,
                        Object::Semaphore(_) => 19,
                        Object::Barrier(_) => 20,
                        Object::RwLock(_) => 21,
                        Object::Event(_) => 22,
                        Object::Condvar(_) => 23,
                        Object::Network(_) => 24,
                        Object::File(_) => 25,
                        Object::OpenOptions(_) => 26,
                        Object::BufReader(_) => 27,
                        Object::BufWriter(_) => 28,
                        Object::Bytes(_) => 29,
                        _ => 5,
                    }
                };

                if object_kind == 14 {
                    if arg_count != 0 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 0,
                            found: arg_count,
                        });
                    }

                    let error = handle.borrow();
                    let Object::Error { kind, message } = &*error else {
                        return Err(RuntimeError::TypeError);
                    };

                    let result = match method_name.as_str() {
                        "kind" => Value::new_string(kind.clone()),
                        "message" => Value::new_string(message.clone()),
                        "to_string" => Value::new_string(format!("Err<{kind}>({message})")),
                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    };

                    self.push(result);
                    return Ok(());
                }

                if object_kind == 15 {
                    if arg_count != 0 {
                        return Err(RuntimeError::WrongArgumentCount {
                            expected: 0,
                            found: arg_count,
                        });
                    }

                    let task = {
                        let object = handle.borrow();
                        match &*object {
                            Object::Task(task) => task.clone(),
                            _ => return Err(RuntimeError::TypeError),
                        }
                    };

                    let scheduler = task.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                    let result = match method_name.as_str() {
                        "cancel" => {
                            Scheduler::cancel(&scheduler, task.id)?;
                            Value::None
                        }

                        "join" => {
                            // `join` fait tourner d'autres tâches, dont les
                            // collectes doivent voir la pile de CETTE VM
                            // (sinon ses tableaux/dicts seraient vidés).
                            let _pinned = self.pin_roots_with(&[Value::Object(handle.clone())]);

                            Scheduler::join(&scheduler, task.id)?
                        }
                        "status" => {
                            Value::new_string(Scheduler::status(&scheduler, task.id)?.to_string())
                        }
                        "is_done" => Value::Boolean(Scheduler::is_done(&scheduler, task.id)?),
                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    };

                    self.push(result);
                    return Ok(());
                }

                if object_kind == 16 {
                    match method_name.as_str() {
                        "send" => {
                            if arg_count != 1 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 1,
                                    found: arg_count,
                                });
                            }

                            let value = args[1].clone();
                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            if channel.borrow().is_closed() {
                                return Err(RuntimeError::ChannelClosed);
                            }

                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            if Scheduler::wake_one_channel(&scheduler, &channel, value.clone())? {
                                self.push(Value::None);
                            } else if !channel.borrow().is_full() {
                                channel.borrow_mut().send(value);
                                self.push(Value::None);
                            } else if self.task_id.is_some() {
                                self.wait_on_channel_send(
                                    channel,
                                    Value::Object(handle.clone()),
                                    value,
                                )?;
                            } else {
                                // La VM racine n'est pas une tâche et ne peut
                                // donc pas être enregistrée comme sender bloqué.
                                // Elle pompe le scheduler jusqu'à ce qu'une
                                // place se libère, comme `recv()` le fait déjà.
                                let _pinned = self.pin_roots_with(&[
                                    Value::Object(handle.clone()),
                                    value.clone(),
                                ]);

                                loop {
                                    if channel.borrow().is_closed() {
                                        return Err(RuntimeError::ChannelClosed);
                                    }

                                    if Scheduler::wake_one_channel(
                                        &scheduler,
                                        &channel,
                                        value.clone(),
                                    )? {
                                        self.push(Value::None);
                                        break;
                                    }

                                    if !channel.borrow().is_full() {
                                        channel.borrow_mut().send(value.clone());
                                        self.push(Value::None);
                                        break;
                                    }

                                    if !Scheduler::poll(&scheduler)? {
                                        return Err(RuntimeError::TaskDeadlock);
                                    }
                                }
                            }
                        }

                        "try_send" => {
                            if arg_count != 1 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 1,
                                    found: arg_count,
                                });
                            }

                            let value = args[1].clone();
                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            if channel.borrow().is_closed() {
                                self.push(Value::Boolean(false));
                            } else {
                                let scheduler =
                                    self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                                if Scheduler::wake_one_channel(&scheduler, &channel, value.clone())?
                                {
                                    self.push(Value::Boolean(true));
                                } else if channel.borrow().is_full() {
                                    self.push(Value::Boolean(false));
                                } else {
                                    channel.borrow_mut().send(value);
                                    self.push(Value::Boolean(true));
                                }
                            }
                        }

                        "recv" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let received = { channel.borrow_mut().try_recv() };
                            if let Some(value) = received {
                                self.push(value);
                                let scheduler =
                                    self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                                Scheduler::wake_one_channel_sender_for_public(&scheduler, &channel);
                            } else if channel.borrow().is_closed() {
                                return Err(RuntimeError::ChannelClosed);
                            } else if self.task_id.is_some() {
                                self.wait_on_channel(channel, Value::Object(handle.clone()))?;
                            } else {
                                let _pinned = self.pin_roots_with(&[Value::Object(handle.clone())]);

                                loop {
                                    let received = { channel.borrow_mut().try_recv() };
                                    if let Some(value) = received {
                                        self.push(value);
                                        let scheduler = self
                                            .scheduler
                                            .upgrade()
                                            .ok_or(RuntimeError::TaskNotFound)?;
                                        Scheduler::wake_one_channel_sender_for_public(
                                            &scheduler, &channel,
                                        );
                                        break;
                                    }

                                    if channel.borrow().is_closed() {
                                        return Err(RuntimeError::ChannelClosed);
                                    }

                                    let scheduler = self
                                        .scheduler
                                        .upgrade()
                                        .ok_or(RuntimeError::TaskNotFound)?;

                                    if !Scheduler::poll(&scheduler)? {
                                        return Err(RuntimeError::TaskDeadlock);
                                    }
                                }
                            }
                        }

                        "try_recv" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let value = { channel.borrow_mut().try_recv() };
                            if value.is_some() {
                                let scheduler =
                                    self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                                Scheduler::wake_one_channel_sender_for_public(&scheduler, &channel);
                            }
                            self.push(match value {
                                Some(value) => Value::new_some(value),
                                None => Value::None,
                            });
                        }

                        "capacity" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(match channel.borrow().capacity() {
                                Some(capacity) => Value::new_some(Value::Integer(capacity as i64)),
                                None => Value::None,
                            });
                        }

                        "is_full" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(channel.borrow().is_full()));
                        }

                        "size" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Integer(channel.borrow().size() as i64));
                        }

                        "is_empty" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(channel.borrow().is_empty()));
                        }

                        "close" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::close_channel(&scheduler, &channel)?;
                            self.push(Value::None);
                        }

                        "is_closed" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let channel = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Channel(channel) => channel.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(channel.borrow().is_closed()));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 17 {
                    match method_name.as_str() {
                        "lock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let mutex = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Mutex(mutex) => mutex.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.unwrap_or(MAIN_TASK_ID);
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            if task_id == MAIN_TASK_ID {
                                let _pinned = self.pin_roots_with(&[Value::Object(handle.clone())]);

                                loop {
                                    if Scheduler::try_lock_mutex(&scheduler, task_id, &mutex)? {
                                        self.push(Value::None);
                                        break;
                                    }

                                    if !Scheduler::poll(&scheduler)? {
                                        return Err(RuntimeError::TaskDeadlock);
                                    }
                                }
                            } else {
                                let acquired = Scheduler::lock_mutex(&scheduler, task_id, &mutex)?;

                                if acquired {
                                    self.push(Value::None);
                                } else {
                                    self.waiting_mutex = Some(Value::Object(handle.clone()));
                                    self.waiting_requested = true;
                                }
                            }
                        }

                        "try_lock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let mutex = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Mutex(mutex) => mutex.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.unwrap_or(MAIN_TASK_ID);
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            let acquired = Scheduler::try_lock_mutex(&scheduler, task_id, &mutex)?;
                            self.push(Value::Boolean(acquired));
                        }

                        "unlock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let mutex = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Mutex(mutex) => mutex.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.unwrap_or(MAIN_TASK_ID);
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            Scheduler::unlock_mutex(&scheduler, task_id, &mutex)?;
                            self.push(Value::None);
                        }

                        "is_locked" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let mutex = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Mutex(mutex) => mutex.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(mutex.borrow().is_locked()));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 18 {
                    match method_name.as_str() {
                        "add" => {
                            if arg_count != 1 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 1,
                                    found: arg_count,
                                });
                            }

                            let amount = match &args[1] {
                                Value::Integer(value) if *value >= 0 => *value as usize,
                                Value::Integer(_) => {
                                    return Err(RuntimeError::WaitGroupNegativeCount);
                                }
                                _ => return Err(RuntimeError::TypeError),
                            };

                            let wait_group = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::WaitGroup(wait_group) => wait_group.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            Scheduler::wait_group_add(&scheduler, &wait_group, amount)?;
                            self.push(Value::None);
                        }

                        "done" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let wait_group = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::WaitGroup(wait_group) => wait_group.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            Scheduler::wait_group_done(&scheduler, &wait_group)?;
                            self.push(Value::None);
                        }

                        "wait" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let wait_group = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::WaitGroup(wait_group) => wait_group.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            {
                                let state = wait_group.borrow();
                                if state.is_done() {
                                    self.push(Value::None);
                                    return Ok(());
                                }
                            }

                            if let Some(task_id) = self.task_id {
                                let scheduler =
                                    self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                                Scheduler::wait_on_wait_group(
                                    &scheduler,
                                    task_id,
                                    wait_group.clone(),
                                )?;
                                self.waiting_wait_group = Some(Value::Object(handle.clone()));
                                self.waiting_requested = true;
                            } else {
                                let _pinned = self.pin_roots_with(&[Value::Object(handle.clone())]);

                                loop {
                                    if wait_group.borrow().is_done() {
                                        self.push(Value::None);
                                        break;
                                    }

                                    let scheduler = self
                                        .scheduler
                                        .upgrade()
                                        .ok_or(RuntimeError::TaskNotFound)?;

                                    if !Scheduler::poll(&scheduler)? {
                                        return Err(RuntimeError::TaskDeadlock);
                                    }
                                }
                            }
                        }

                        "count" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let wait_group = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::WaitGroup(wait_group) => wait_group.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Integer(wait_group.borrow().count() as i64));
                        }

                        "is_done" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let wait_group = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::WaitGroup(wait_group) => wait_group.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(wait_group.borrow().is_done()));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 19 {
                    match method_name.as_str() {
                        "acquire" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let semaphore = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Semaphore(semaphore) => semaphore.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            let acquired =
                                Scheduler::acquire_semaphore(&scheduler, task_id, &semaphore)?;

                            if acquired {
                                self.push(Value::None);
                            } else {
                                self.waiting_semaphore = Some(Value::Object(handle.clone()));
                                self.waiting_requested = true;
                            }
                        }

                        "try_acquire" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let semaphore = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Semaphore(semaphore) => semaphore.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            let acquired =
                                Scheduler::try_acquire_semaphore(&scheduler, task_id, &semaphore)?;
                            self.push(Value::Boolean(acquired));
                        }

                        "release" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let semaphore = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Semaphore(semaphore) => semaphore.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            Scheduler::release_semaphore(&scheduler, task_id, &semaphore)?;
                            self.push(Value::None);
                        }

                        "available" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let semaphore = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Semaphore(semaphore) => semaphore.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Integer(semaphore.borrow().available() as i64));
                        }

                        "capacity" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let semaphore = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Semaphore(semaphore) => semaphore.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Integer(semaphore.borrow().capacity() as i64));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 20 {
                    match method_name.as_str() {
                        "wait" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let barrier = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Barrier(barrier) => barrier.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            let released =
                                Scheduler::wait_on_barrier(&scheduler, task_id, barrier)?;

                            if released {
                                self.push(Value::None);
                            } else {
                                self.waiting_barrier = Some(Value::Object(handle.clone()));
                                self.waiting_requested = true;
                            }
                        }

                        "parties" | "arrived" | "generation" | "is_broken" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let barrier = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Barrier(barrier) => barrier.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let value = match method_name.as_str() {
                                "parties" => Value::Integer(barrier.borrow().parties() as i64),
                                "arrived" => Value::Integer(barrier.borrow().arrived() as i64),
                                "generation" => {
                                    Value::Integer(barrier.borrow().generation() as i64)
                                }
                                "is_broken" => Value::Boolean(barrier.borrow().is_broken()),
                                _ => unreachable!(),
                            };
                            self.push(value);
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 22 {
                    match method_name.as_str() {
                        "wait" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let event = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Event(event) => event.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            if event.borrow().signaled {
                                self.push(Value::None);
                                return Ok(());
                            }

                            if let Some(task_id) = self.task_id {
                                let scheduler =
                                    self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                                let ready =
                                    Scheduler::wait_on_event(&scheduler, task_id, event.clone())?;

                                if ready {
                                    self.push(Value::None);
                                } else {
                                    self.waiting_event = Some(Value::Object(handle.clone()));
                                    self.waiting_requested = true;
                                }
                            } else {
                                let _pinned = self.pin_roots_with(&[Value::Object(handle.clone())]);
                                loop {
                                    if event.borrow().signaled {
                                        self.push(Value::None);
                                        break;
                                    }

                                    let scheduler = self
                                        .scheduler
                                        .upgrade()
                                        .ok_or(RuntimeError::TaskNotFound)?;
                                    if !Scheduler::poll(&scheduler)? {
                                        return Err(RuntimeError::TaskDeadlock);
                                    }
                                }
                            }
                        }

                        "set" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let event = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Event(event) => event.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::set_event(&scheduler, &event)?;
                            self.push(Value::None);
                        }

                        "reset" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let event = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Event(event) => event.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::reset_event(&scheduler, &event)?;
                            self.push(Value::None);
                        }

                        "is_set" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let event = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Event(event) => event.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };
                            self.push(Value::Boolean(event.borrow().signaled));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 21 {
                    match method_name.as_str() {
                        "read_lock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            let acquired =
                                Scheduler::lock_rwlock_read(&scheduler, task_id, &rwlock)?;

                            if acquired {
                                self.push(Value::None);
                            } else {
                                self.waiting_rwlock = Some(Value::Object(handle.clone()));
                                self.waiting_requested = true;
                            }
                        }

                        "try_read_lock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            let acquired =
                                Scheduler::try_lock_rwlock_read(&scheduler, task_id, &rwlock)?;
                            self.push(Value::Boolean(acquired));
                        }

                        "read_unlock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::read_unlock_rwlock(&scheduler, task_id, &rwlock)?;
                            self.push(Value::None);
                        }

                        "write_lock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            let acquired =
                                Scheduler::lock_rwlock_write(&scheduler, task_id, &rwlock)?;

                            if acquired {
                                self.push(Value::None);
                            } else {
                                self.waiting_rwlock = Some(Value::Object(handle.clone()));
                                self.waiting_requested = true;
                            }
                        }

                        "try_write_lock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            let acquired =
                                Scheduler::try_lock_rwlock_write(&scheduler, task_id, &rwlock)?;
                            self.push(Value::Boolean(acquired));
                        }

                        "write_unlock" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::write_unlock_rwlock(&scheduler, task_id, &rwlock)?;
                            self.push(Value::None);
                        }

                        "reader_count" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Integer(rwlock.borrow().reader_count() as i64));
                        }

                        "is_read_locked" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(rwlock.borrow().is_read_locked()));
                        }

                        "is_write_locked" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let rwlock = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::RwLock(rwlock) => rwlock.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Boolean(rwlock.borrow().is_write_locked()));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 23 {
                    match method_name.as_str() {
                        "wait" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let condvar = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Condvar(condvar) => condvar.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let task_id = self.task_id.ok_or(RuntimeError::TaskNotFound)?;
                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;

                            Scheduler::wait_on_condvar(&scheduler, task_id, condvar)?;
                            self.waiting_condvar = Some(Value::Object(handle.clone()));
                            self.waiting_requested = true;
                        }

                        "notify_one" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let condvar = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Condvar(condvar) => condvar.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::notify_one_condvar(&scheduler, &condvar)?;
                            self.push(Value::None);
                        }

                        "notify_all" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let condvar = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Condvar(condvar) => condvar.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            let scheduler =
                                self.scheduler.upgrade().ok_or(RuntimeError::TaskNotFound)?;
                            Scheduler::notify_all_condvar(&scheduler, &condvar)?;
                            self.push(Value::None);
                        }

                        "waiter_count" => {
                            if arg_count != 0 {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected: 0,
                                    found: arg_count,
                                });
                            }

                            let condvar = {
                                let object = handle.borrow();
                                match &*object {
                                    Object::Condvar(condvar) => condvar.clone(),
                                    _ => return Err(RuntimeError::TypeError),
                                }
                            };

                            self.push(Value::Integer(condvar.borrow().waiter_count() as i64));
                        }

                        _ => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    }

                    return Ok(());
                }

                if object_kind == 24 {
                    let result = crate::stdlib::net::dispatch_method(&method_name, &args)?;
                    let Some(result) = result else {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    };
                    self.push(result);
                    return Ok(());
                }

                if object_kind == 25 {
                    let result = crate::stdlib::file::dispatch_file_method(&method_name, &args)?;
                    let Some(result) = result else {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    };
                    self.push(result);
                    return Ok(());
                }

                if object_kind == 26 {
                    let result =
                        crate::stdlib::file::dispatch_open_options_method(&method_name, &args)?;
                    let Some(result) = result else {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    };
                    self.push(result);
                    return Ok(());
                }

                if object_kind == 27 {
                    let result = crate::stdlib::buffered_io::dispatch_buf_reader_method(
                        &method_name,
                        &args,
                    )?;
                    let Some(result) = result else {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    };
                    self.push(result);
                    return Ok(());
                }

                if object_kind == 28 {
                    let result = crate::stdlib::buffered_io::dispatch_buf_writer_method(
                        &method_name,
                        &args,
                    )?;
                    let Some(result) = result else {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    };
                    self.push(result);
                    return Ok(());
                }

                if object_kind == 29 {
                    let result = crate::stdlib::bytes::dispatch_method(&method_name, &args)?;
                    let Some(result) = result else {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    };
                    self.push(result);
                    return Ok(());
                }

                match object_kind {
                    0 => {
                        let class_handle = {
                            let object = handle.borrow();

                            match &*object {
                                Object::Instance { class, .. } => {
                                    class.clone().ok_or(RuntimeError::TypeError)?
                                }

                                _ => return Err(RuntimeError::TypeError),
                            }
                        };

                        // Méthode privée : appelable uniquement depuis la
                        // classe qui la déclare.
                        self.ensure_member_access(&receiver, &method_name)?;

                        let method = match Self::find_class_method_from(
                            class_handle.clone(),
                            &method_name,
                            arg_count,
                        ) {
                            Some(method) => method,

                            None => {
                                // `Iterator<T>` fournit les adapters par défaut
                                // (`map`, `filter`, `take`, `skip`, `collect`,
                                // `any`, `all`, ...). Une classe qui implémente
                                // le contrat ne doit pas recopier ces méthodes.
                                //
                                // Le TypeChecker garantit l'interface ; le
                                // runtime transforme ici l'instance en
                                // IteratorKind::User et réutilise le moteur
                                // paresseux existant.
                                if matches!(
                                    method_name.as_str(),
                                    "iter"
                                        | "peek"
                                        | "map"
                                        | "filter"
                                        | "take"
                                        | "skip"
                                        | "collect"
                                        | "to_list"
                                        | "count"
                                        | "any"
                                        | "all"
                                        | "next"
                                        | "has_next"
                                ) {
                                    let iterator = receiver.to_iterator()?;
                                    let mut iterator_args = args.clone();
                                    iterator_args[0] = iterator;

                                    let result =
                                        self.invoke_iterator_method(&method_name, &iterator_args)?;

                                    self.push(result);
                                    return Ok(());
                                }

                                // La méthode existe-t-elle sous une autre
                                // arité ? Alors c'est une erreur d'arité,
                                // pas un champ introuvable.
                                let declared =
                                    Self::class_method_arities(class_handle, &method_name);

                                if let Some(expected) = declared.first() {
                                    return Err(RuntimeError::WrongArgumentCount {
                                        expected: *expected,
                                        found: arg_count,
                                    });
                                }

                                return Err(RuntimeError::ObjectFieldNotFound {
                                    name: method_name,
                                    suggestion: None,
                                });
                            }
                        };

                        let method_handle = match method {
                            Value::Object(method_handle)
                                if matches!(&*method_handle.borrow(), Object::Closure(_)) =>
                            {
                                method_handle
                            }

                            _ => return Err(RuntimeError::NotCallable),
                        };

                        /*
                         * obj.method(a, b)
                         *
                         * devient :
                         *
                         * method(obj, a, b)
                         *
                         * La closure de méthode attend `this` comme premier paramètre.
                         */

                        self.push(Value::Object(method_handle));
                        self.push(receiver);

                        for argument in args.iter().skip(1) {
                            self.push(argument.clone());
                        }

                        self.execute_call(arg_count + 1)?;

                        return Ok(());
                    }
                    1 => self.invoke_iterator_method(&method_name, &args)?,

                    2 => match crate::stdlib::string::dispatch_method(&method_name, &args)? {
                        Some(result) => result,

                        None => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    },

                    3 => {
                        if let Some(result) = list::dispatch_method(&method_name, &args)? {
                            result
                        } else {
                            self.invoke_array_functional(&method_name, &args)?
                        }
                    }

                    4 => match dict::dispatch_method(&method_name, &args)? {
                        Some(result) => result,

                        None => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    },

                    6 => match crate::stdlib::tuple::dispatch_method(&method_name, &args)? {
                        Some(result) => result,

                        None => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    },

                    8 => match crate::stdlib::set::dispatch_method(&method_name, &args)? {
                        Some(result) => result,

                        None => {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        }
                    },

                    9 => {
                        // Champ contenant une fonction : `p.greet(...)` l'appelle
                        // (sans `this`, comme un export de module). Le CHAMP
                        // l'emporte sur les méthodes d'introspection.
                        let field = {
                            let object = handle.borrow();

                            match &*object {
                                Object::Record(fields) => fields
                                    .iter()
                                    .find(|(name, _)| name.as_str() == method_name.as_str())
                                    .map(|(_, value)| value.clone()),

                                _ => None,
                            }
                        };

                        if let Some(callable) = field {
                            self.push(callable);

                            for argument in args.iter().skip(1) {
                                self.push(argument.clone());
                            }

                            self.execute_call(arg_count)?;

                            return Ok(());
                        }

                        match crate::stdlib::record::dispatch_method(&method_name, &args)? {
                            Some(result) => result,

                            None => {
                                return Err(RuntimeError::ObjectFieldNotFound {
                                    name: method_name,
                                    suggestion: None,
                                });
                            }
                        }
                    }

                    7 => {
                        /*
                         * module.function(a, b)
                         *
                         * Un export de module n'a pas de `this` : contrairement à
                         * une méthode d'instance, on pousse directement la
                         * fonction exportée puis les arguments (sans le
                         * receveur, qui n'est que le module lui-même).
                         */
                        let exported = {
                            let object = handle.borrow();

                            match &*object {
                                Object::Module(module) => module.get_export(&method_name).cloned(),
                                _ => None,
                            }
                        };

                        let Some(exported) = exported else {
                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        };

                        self.push(exported);

                        for argument in args.iter().skip(1) {
                            self.push(argument.clone());
                        }

                        self.execute_call(arg_count)?;

                        return Ok(());
                    }

                    10 => {
                        let (method, expected) = {
                            let object = handle.borrow();

                            match &*object {
                                Object::EnumVariant { methods, .. } => methods
                                    .get(&method_name)
                                    .map(|overloads| {
                                        Self::find_value_overload(overloads, arg_count, 1)
                                    })
                                    .unwrap_or((None, None)),

                                _ => return Err(RuntimeError::TypeError),
                            }
                        };

                        let Some(Value::Object(method_handle)) = method else {
                            if let Some(expected) = expected {
                                return Err(RuntimeError::WrongArgumentCount {
                                    expected,
                                    found: arg_count,
                                });
                            }

                            return Err(RuntimeError::ObjectFieldNotFound {
                                name: method_name,
                                suggestion: None,
                            });
                        };

                        if !matches!(&*method_handle.borrow(), Object::Closure(_)) {
                            return Err(RuntimeError::NotCallable);
                        }

                        self.push(Value::Object(method_handle));
                        self.push(receiver);

                        for argument in args.iter().skip(1) {
                            self.push(argument.clone());
                        }

                        self.execute_call(arg_count + 1)?;

                        return Ok(());
                    }

                    12 => self.invoke_option_method(&method_name, &args)?,

                    13 => self.invoke_result_method(&method_name, &args)?,

                    11 => {
                        // `NomClasse.methode(a, b)` : méthode STATIQUE,
                        // jamais héritée. Contrairement à une méthode
                        // d'instance, il n'y a pas de `this` à pousser avant
                        // les arguments.
                        self.ensure_member_access(&receiver, &method_name)?;

                        let (method, declared_arity) = {
                            let object = handle.borrow();

                            match &*object {
                                Object::Class { static_methods, .. } => {
                                    let overloads = static_methods.get(&method_name);

                                    overloads
                                        .map(|values| {
                                            Self::find_value_overload(values, arg_count, 0)
                                        })
                                        .unwrap_or((None, None))
                                }

                                _ => return Err(RuntimeError::TypeError),
                            }
                        };

                        let method_handle = match method {
                            Some(Value::Object(method_handle))
                                if matches!(&*method_handle.borrow(), Object::Closure(_)) =>
                            {
                                method_handle
                            }

                            _ => {
                                // Pas de méthode statique de cette arité : soit
                                // elle existe sous une autre arité (erreur
                                // d'arité), soit un CHAMP statique porte ce
                                // nom et se trouve être appelable (comme un
                                // champ de Record), soit le nom est inconnu.
                                if let Some(expected) = declared_arity {
                                    return Err(RuntimeError::WrongArgumentCount {
                                        expected,
                                        found: arg_count,
                                    });
                                }

                                let field = {
                                    let object = handle.borrow();

                                    match &*object {
                                        Object::Class { statics, .. } => {
                                            statics.get(&method_name).cloned()
                                        }
                                        _ => None,
                                    }
                                };

                                let Some(callable) = field else {
                                    return Err(RuntimeError::ObjectFieldNotFound {
                                        name: method_name,
                                        suggestion: None,
                                    });
                                };

                                self.push(callable);

                                for argument in args.iter().skip(1) {
                                    self.push(argument.clone());
                                }

                                self.execute_call(arg_count)?;

                                return Ok(());
                            }
                        };

                        self.push(Value::Object(method_handle));

                        for argument in args.iter().skip(1) {
                            self.push(argument.clone());
                        }

                        self.execute_call(arg_count)?;

                        return Ok(());
                    }

                    _ => {
                        return Err(RuntimeError::ObjectFieldNotFound {
                            name: method_name,
                            suggestion: None,
                        });
                    }
                }
            }

            _ => return Err(RuntimeError::NotObject),
        };

        self.push(result);
        Ok(())
    }

    // ============================================================
    //                  ARRAY FUNCTIONAL METHODS
    // ============================================================

    /// `map`, `filter`, `reduce`, `any`, `all` : rappellent du code Kastel.
    ///
    /// Le receveur et les arguments (`args`) ont été retirés de la pile : ils
    /// ne sont plus tenus que par des variables Rust. On les enracine donc
    /// pendant tout l'appel, sinon un GC déclenché dans le rappel les
    /// viderait (`break_cycle`).
    fn invoke_array_functional(
        &mut self,
        method: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        self.with_temp_roots(args, |vm| vm.invoke_array_functional_inner(method, args))
    }

    fn invoke_array_functional_inner(
        &mut self,
        method: &str,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        match method {
            "map" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 2,
                        found: args.len(),
                    });
                }

                let elements = Self::array_snapshot(&args[0])?;

                // Le rappel peut modifier le tableau d'origine : on garde
                // les éléments du cliché vivants.
                self.temp_roots.extend(elements.iter().cloned());
                let callback = args[1].clone();

                let mut result = Vec::with_capacity(elements.len());

                for element in elements {
                    let value = self.invoke_sync(callback.clone(), &[element])?;

                    // Résultat intermédiaire : seulement tenu par `result`
                    // jusqu'à la construction du tableau final.
                    self.protect(&value);
                    result.push(value);
                }

                Ok(Value::new_array(result))
            }

            "filter" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 2,
                        found: args.len(),
                    });
                }

                let elements = Self::array_snapshot(&args[0])?;

                // Le rappel peut modifier le tableau d'origine : on garde
                // les éléments du cliché vivants.
                self.temp_roots.extend(elements.iter().cloned());
                let callback = args[1].clone();

                let mut result = Vec::new();

                for element in elements {
                    let keep =
                        self.invoke_sync(callback.clone(), std::slice::from_ref(&element))?;

                    if keep.is_truthy() {
                        result.push(element);
                    }
                }

                Ok(Value::new_array(result))
            }

            "reduce" => {
                if args.len() != 3 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 3,
                        found: args.len(),
                    });
                }

                let elements = Self::array_snapshot(&args[0])?;

                // Le rappel peut modifier le tableau d'origine : on garde
                // les éléments du cliché vivants.
                self.temp_roots.extend(elements.iter().cloned());
                let callback = args[1].clone();
                let mut accumulator = args[2].clone();

                for element in elements {
                    accumulator = self.invoke_sync(callback.clone(), &[accumulator, element])?;
                }

                Ok(accumulator)
            }

            "any" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 2,
                        found: args.len(),
                    });
                }

                let elements = Self::array_snapshot(&args[0])?;

                // Le rappel peut modifier le tableau d'origine : on garde
                // les éléments du cliché vivants.
                self.temp_roots.extend(elements.iter().cloned());
                let callback = args[1].clone();

                for element in elements {
                    let value = self.invoke_sync(callback.clone(), &[element])?;

                    if value.is_truthy() {
                        return Ok(Value::Boolean(true));
                    }
                }

                Ok(Value::Boolean(false))
            }

            "all" => {
                if args.len() != 2 {
                    return Err(RuntimeError::WrongArgumentCount {
                        expected: 2,
                        found: args.len(),
                    });
                }

                let elements = Self::array_snapshot(&args[0])?;

                // Le rappel peut modifier le tableau d'origine : on garde
                // les éléments du cliché vivants.
                self.temp_roots.extend(elements.iter().cloned());
                let callback = args[1].clone();

                for element in elements {
                    let value = self.invoke_sync(callback.clone(), &[element])?;

                    if !value.is_truthy() {
                        return Ok(Value::Boolean(false));
                    }
                }

                Ok(Value::Boolean(true))
            }

            _ => Err(RuntimeError::ObjectFieldNotFound {
                name: method.to_string(),
                suggestion: None,
            }),
        }
    }

    fn array_snapshot(value: &Value) -> Result<Vec<Value>, RuntimeError> {
        match value {
            Value::Object(handle) => {
                let object = handle.borrow();

                match &*object {
                    Object::List(array) => Ok(array.clone()),
                    _ => Err(RuntimeError::TypeError),
                }
            }

            _ => Err(RuntimeError::TypeError),
        }
    }
}
