use std::collections::{HashMap, HashSet};

use crate::error::compile_error::CompileError;
use crate::frontend::ast::*;

use super::{
    builtin_types,
    call_metadata::{
        CallSite, CallTarget, CallableTarget, ResolvedCall, ResolvedCallTable, ResolvedMember,
        ResolvedMemberTable,
    },
    call_resolution::{Callable, validate_arity},
    capability::Capability,
    compiler::MAX_EXPRESSION_DEPTH,
    module_types::{ImportedType, ModuleTypeInterface, ModuleTypeLoader},
    overloads::OverloadSet,
    types::{FunctionType, GenericConstraint, Type},
};

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

#[derive(Clone)]
pub struct TypeCheckContext {
    pub current_module: PathBuf,
    pub module_loader: Rc<ModuleTypeLoader>,
}

impl TypeCheckContext {
    pub fn new(current_module: PathBuf, module_loader: Rc<ModuleTypeLoader>) -> Self {
        Self {
            current_module,
            module_loader,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TypeCheckResult {
    pub(crate) resolved_calls: ResolvedCallTable,
    pub(crate) resolved_members: ResolvedMemberTable,
}

#[derive(Debug, Clone)]
struct Binding {
    ty: Type,
    _mutable: bool,
    native: bool,
}

#[derive(Debug, Clone)]
struct LocalTypeAlias {
    generic_params: Vec<GenericParam>,
    body: TypeExpr,
}

#[derive(Debug, Clone)]
pub(crate) struct TypeAliasInfo {
    pub(crate) generic_params: Vec<String>,
    /// Contraintes des paramètres génériques de l'alias. Elles sont conservées
    /// séparément du corps résolu, car l'expansion d'un alias peut faire
    /// disparaître son identité et donc son contrat propre.
    pub(crate) generic_constraints: Vec<(String, Vec<GenericConstraint>)>,
    pub(crate) ty: Type,
}

pub(crate) type ModuleAnalysis = (
    HashMap<String, Type>,
    HashMap<String, ClassInfo>,
    HashMap<String, TypeAliasInfo>,
);

struct FunctionCheck<'a> {
    name: &'a str,
    generic_params: &'a [GenericParam],
    params: &'a [String],
    param_types: &'a [Option<TypeExpr>],
    return_type: Option<&'a TypeExpr>,
    body: &'a [Statement],
    is_async: bool,
}

/// Ce que le vérificateur sait d'un type nominal (classe ou interface) :
/// interfaces implémentées/étendues, méthodes surchargées, champs typés et
/// visibilité des membres.
///
/// Exporté avec l'INTERFACE de types d'un module : une classe importée est
/// ainsi vérifiée comme une classe locale (arité des constructeurs,
/// surcharges, champs, visibilité `protected`/`private`).
#[derive(Debug, Clone)]
pub(crate) struct ClassInfo {
    generic_params: Vec<String>,
    generic_constraints: Vec<(String, Vec<GenericConstraint>)>,
    /// `true` pour une déclaration `interface`, `false` pour une classe/enum.
    /// Cela empêche une contrainte générique de cibler arbitrairement une
    /// classe concrète comme s'il s'agissait d'un contrat.
    is_interface: bool,
    interfaces: Vec<String>,
    interface_types: Vec<Type>,
    /// Une classe ou un enum peut surcharger une méthode par son arité.
    /// Deux signatures de même nom et de même arité restent interdites.
    methods: HashMap<String, OverloadSet<FunctionType>>,
    /// Champs déclarés par `let nom: type = ...;` dans le corps de la classe.
    fields: HashMap<String, Type>,
    /// `static func ...` : appelées sur la CLASSE (`NomClasse.membre`), pas
    /// sur une instance. Séparées de `methods` car elles n'ont pas `self` et
    /// ne sont pas héritées ; voir `find_static_methods`, consultée en
    /// complément de `find_methods_for_type` lorsqu'aucune méthode
    /// d'instance ne correspond.
    static_methods: HashMap<String, OverloadSet<FunctionType>>,
    /// `static let ...` : équivalent statique de `fields`.
    static_fields: HashMap<String, Type>,
    /// Membres (champs et méthodes, statiques ou non) déclarés `private`
    /// dans cette classe.
    private_members: HashSet<String>,
    /// Membres (champs et méthodes, statiques ou non) déclarés `protected`
    /// dans cette classe.
    protected_members: HashSet<String>,
    /// Variants nommés d'un enum. Vide pour les classes/interfaces.
    enum_variants: HashSet<String>,
}

/// Vérificateur statique graduel de Kastel.
///
/// Règle centrale : `Dynamic` ne bloque jamais un programme. Une erreur
/// n'est produite que lorsqu'une incompatibilité est certaine à la compilation.
pub struct TypeChecker {
    scopes: Vec<HashMap<String, Binding>>,
    functions: HashMap<String, FunctionType>,
    classes: HashMap<String, ClassInfo>,
    nominal_parents: HashMap<String, Vec<String>>,
    current_return_type: Option<Type>,
    return_types: Vec<Type>,
    current_class: Option<String>,
    /// Type concret de `Self` dans une classe ; `None` signifie que `Self`
    /// doit rester abstrait dans une interface.
    current_self_type: Option<Type>,
    current_interface: bool,
    context: Option<TypeCheckContext>,
    /// Les symboles `__kastel_*` sont privés à la bibliothèque standard.
    internal_natives_visible: bool,

    /// Décisions sémantiques des call-sites collectées pendant la vérification.
    /// Le compilateur les consomme ensuite sans refaire la résolution des
    /// natives/intrinsèques par leur nom.
    resolved_calls: ResolvedCallTable,

    /// Décisions sémantiques des accès membres collectées pendant la vérification.
    resolved_members: ResolvedMemberTable,

    /// Profondeur d'expression courante (voir `MAX_EXPRESSION_DEPTH`).
    expression_depth: usize,

    /// Alias de type du fichier (`type Person = { ... };`), développés par
    /// `resolve_type`. Toujours en `TypeExpr` brut : ils peuvent référencer
    /// d'autres alias LOCAUX déclarés plus loin dans le même fichier.
    aliases: HashMap<String, LocalTypeAlias>,

    /// Interfaces connues avant la collecte des signatures. Cette pré-passe
    /// rend `T: Foo` indépendant de l'ordre des déclarations du fichier.
    known_interfaces: HashSet<String>,

    /// Alias de type IMPORTÉS d'un autre module (`from m import Person;`,
    /// `import m.Person;`), déjà résolus par le module qui les exporte (voir
    /// `ModuleTypeInterface::type_aliases`) : autonomes, sans référence aux
    /// noms locaux de ce module-ci.
    imported_type_aliases: HashMap<String, TypeAliasInfo>,

    /// Alias de noms de classes importées (`from m import Box as B`).
    class_aliases: HashMap<String, String>,

    /// Paramètres génériques actifs pendant le contrôle d'un corps.
    generic_params: Vec<String>,

    /// Contraintes d'interface des paramètres génériques actifs.
    generic_constraints: HashMap<String, Vec<GenericConstraint>>,

    /// Signatures de chaque fonction GLOBALE, par nom : plusieurs entrées =
    /// surcharge par arité. Les appels directs (`add(1, 2)`) choisissent la
    /// signature comme pour les méthodes ; le nom lui-même, pris comme valeur,
    /// reste dynamique.
    function_overloads: HashMap<String, OverloadSet<FunctionType>>,

    /// Comme `function_overloads`, pour les fonctions LOCALES : une entrée
    /// par portée (parallèle à `scopes`, l'indice 0 — le global — restant
    /// vide car il utilise `function_overloads`).
    local_functions: Vec<HashMap<String, OverloadSet<FunctionType>>>,
}

// Résultat de la recherche d'une méthode d'opérateur (`+`, `==`, `<`...)
// sur un opérande, via `TypeChecker::resolve_operator_method`.
#[allow(dead_code)]
enum OperatorMethodLookup {
    /// Aucune méthode d'arité 1 sous ce nom sur cet opérande : essayer
    /// autre chose (repli réfléchi, ou sémantique par défaut du langage).
    NotFound,
    /// Une méthode existe mais aucune surcharge n'accepte `other_type` :
    /// erreur ferme (l'opérande a clairement voulu surcharger l'opérateur,
    /// l'argument fourni ne convient juste pas).
    ArgumentMismatch,
    /// Une méthode compatible a été trouvée ; type de retour déclaré.
    Resolved(Type),
}

/// Canonicalise un chemin source qui peut être synthétique pendant les tests.
/// Les modules réels existent et sont canonicalisés intégralement ; pour un
/// fichier temporaire absent, on canonicalise son parent existant afin que les
/// chemins du répertoire `std` restent comparables (notamment sous Windows).
fn canonicalize_path_with_missing_leaf(path: &Path) -> Option<PathBuf> {
    if let Ok(canonical) = path.canonicalize() {
        return Some(canonical);
    }

    let file_name = path.file_name()?;
    let parent = path.parent()?.canonicalize().ok()?;
    Some(parent.join(file_name))
}

impl TypeChecker {
    pub fn check(statements: &[Statement]) -> Result<(), CompileError> {
        Self::check_for_compiler(statements, None).map(|_| ())
    }

    pub fn check_with_context(
        statements: &[Statement],
        context: TypeCheckContext,
    ) -> Result<(), CompileError> {
        Self::check_for_compiler(statements, Some(context)).map(|_| ())
    }

    /// Vérifie un module et conserve les décisions sémantiques des call-sites
    /// pour le compilateur. Cette API est volontairement séparée des fonctions
    /// publiques historiques qui ne renvoient qu'un `Result<(), CompileError>`.
    pub(crate) fn check_for_compiler(
        statements: &[Statement],
        context: Option<TypeCheckContext>,
    ) -> Result<TypeCheckResult, CompileError> {
        let mut checker = match context {
            Some(context) => Self::new_with_context(context),
            None => Self::new(),
        };
        checker.collect_top_level(statements)?;
        checker.check_statements(statements)?;

        Ok(TypeCheckResult {
            resolved_calls: checker.resolved_calls,
            resolved_members: checker.resolved_members,
        })
    }

    /// Analyse un module sans l'exécuter : exports (valeurs), classes en
    /// détail, et alias de type exportés par `export type X = ...;` (résolus
    /// en `Type` autonome, sans référence aux noms locaux du module source —
    /// voir `resolve_type`).
    pub(crate) fn analyze_module(
        statements: &[Statement],
        context: TypeCheckContext,
    ) -> Result<ModuleAnalysis, CompileError> {
        let mut checker = Self::new_with_context(context);
        checker.collect_top_level(statements)?;
        checker.check_statements(statements)?;

        let mut exports = HashMap::new();
        let mut type_aliases = HashMap::new();
        let mut function_exports: HashSet<String> = HashSet::new();

        for statement in statements {
            let Statement::Export { statement } = Self::strip_position(statement) else {
                continue;
            };
            let inner = Self::strip_position(statement);

            // `export type Person = { ... };` : n'entre PAS dans `exports`
            // (aucune valeur à l'exécution), mais dans sa propre table.
            if let Statement::TypeAlias {
                name,
                generic_params,
                type_expr,
            } = inner
            {
                let generic_names = generic_params
                    .iter()
                    .map(|p| p.name.clone())
                    .collect::<Vec<_>>();
                let alias_environment = generic_params
                    .iter()
                    .map(|parameter| {
                        (
                            parameter.name.clone(),
                            Type::TypeParam(parameter.name.clone()),
                        )
                    })
                    .collect::<HashMap<_, _>>();
                let generic_constraints = checker
                    .generic_constraints_in_environment(generic_params, &alias_environment)?;
                let generic_constraints = generic_params
                    .iter()
                    .map(|parameter| {
                        (
                            parameter.name.clone(),
                            generic_constraints
                                .get(&parameter.name)
                                .cloned()
                                .unwrap_or_default(),
                        )
                    })
                    .collect::<Vec<_>>();
                let resolved = checker.resolve_type_with_generic_names(type_expr, &generic_names);

                if type_aliases
                    .insert(
                        name.clone(),
                        TypeAliasInfo {
                            generic_params: generic_names,
                            generic_constraints,
                            ty: resolved,
                        },
                    )
                    .is_some()
                {
                    return Err(CompileError::DuplicateExport(name.clone()));
                }

                continue;
            }

            let (name, ty) = checker.export_type(inner)?;

            // Une fonction exportée plusieurs fois (surcharge par arité) ne
            // forme qu'UN export, de type dynamique côté importateur.
            let is_function = matches!(inner, Statement::Function { .. });

            if exports.insert(name.clone(), ty).is_some() {
                // Deuxième `export func` de même nom : `export_type` a déjà
                // rendu l'ensemble COMPLET des signatures (surcharge), que
                // l'insertion vient de mettre en place. Tout autre doublon
                // est une erreur.
                if !(is_function && function_exports.contains(&name)) {
                    return Err(CompileError::DuplicateExport(name));
                }
            }

            if is_function {
                function_exports.insert(name);
            }
        }

        Ok((exports, checker.classes, type_aliases))
    }

    fn new() -> Self {
        Self::new_with_native_visibility(false)
    }

    fn new_with_native_visibility(include_internal_natives: bool) -> Self {
        let mut globals = HashMap::new();
        let native_types = if include_internal_natives {
            builtin_types::all()
        } else {
            builtin_types::public_all()
        };
        for (name, ty) in native_types {
            globals.insert(
                name,
                Binding {
                    ty,
                    _mutable: false,
                    native: true,
                },
            );
        }

        Self {
            scopes: vec![globals],
            functions: HashMap::new(),
            classes: HashMap::new(),
            nominal_parents: HashMap::new(),
            current_return_type: None,
            return_types: Vec::new(),
            current_class: None,
            current_self_type: None,
            current_interface: false,
            expression_depth: 0,
            aliases: HashMap::new(),
            known_interfaces: HashSet::from(["Iterator".to_string(), "Iterable".to_string()]),
            imported_type_aliases: HashMap::new(),
            class_aliases: HashMap::new(),
            generic_params: Vec::new(),
            generic_constraints: HashMap::new(),
            function_overloads: HashMap::new(),
            local_functions: vec![HashMap::new()],
            context: None,
            internal_natives_visible: include_internal_natives,
            resolved_calls: ResolvedCallTable::default(),
            resolved_members: ResolvedMemberTable::default(),
        }
    }

    fn new_with_context(context: TypeCheckContext) -> Self {
        // Les symboles `__kastel_*` sont accessibles uniquement pendant
        // l'analyse des fichiers de la bibliothèque standard. Le runtime les
        // conserve pour ses wrappers, mais un module applicatif ne peut pas
        // les appeler directement en contournant `std.thread` / `std.sync`.
        let std_root_path = context.module_loader.resolver().std_root();
        let current_module = canonicalize_path_with_missing_leaf(&context.current_module)
            .unwrap_or_else(|| context.current_module.clone());
        let std_root = canonicalize_path_with_missing_leaf(std_root_path)
            .unwrap_or_else(|| std_root_path.to_path_buf());
        let include_internal_natives = current_module.starts_with(&std_root);

        let mut checker = Self::new_with_native_visibility(include_internal_natives);
        checker.context = Some(context);
        checker
    }

    fn record_resolved_call(&mut self, line: usize, column: usize, resolved: ResolvedCall) {
        self.resolved_calls
            .insert(CallSite::new(line, column), resolved);
    }

    fn record_resolved_member(&mut self, line: usize, column: usize, resolved: ResolvedMember) {
        self.resolved_members
            .insert(CallSite::new(line, column), resolved);
    }

    /// Point d'entrée de la collecte : enregistre D'ABORD tous les alias de
    /// type (un alias peut être utilisé avant sa déclaration, dans la
    /// signature d'une fonction par exemple), puis les autres déclarations.
    fn collect_top_level(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        self.register_aliases(statements)?;
        self.register_interfaces(statements);
        self.register_imported_types(statements)?;
        self.collect_declarations(statements)?;
        self.validate_alias_constraints_in_statements(statements)?;
        self.validate_declared_type_constraints()?;
        self.validate_interface_implementations()
    }

    fn register_aliases(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        for statement in statements {
            // `export type X = ...;` doit être reconnu au même titre qu'un
            // alias non exporté : l'export ne change que sa visibilité pour
            // les AUTRES modules, pas sa disponibilité dans CE fichier. Sans
            // ce déballage, une signature de fonction du même fichier qui
            // utilise un alias EXPORTÉ (même déclaré plus haut) le voyait
            // comme un type nommé non résolu au lieu de sa forme réelle.
            if let Statement::TypeAlias {
                name,
                generic_params,
                type_expr,
            } = Self::strip_position_and_export(statement)
            {
                if self.aliases.contains_key(name) {
                    return Err(CompileError::VariableAlreadyDeclared(name.clone()));
                }

                self.aliases.insert(
                    name.clone(),
                    LocalTypeAlias {
                        generic_params: generic_params.clone(),
                        body: type_expr.clone(),
                    },
                );
            }
        }

        Ok(())
    }

    fn register_interfaces(&mut self, statements: &[Statement]) {
        for statement in statements {
            let inner = Self::strip_position_and_export(statement);
            if let Statement::Interface { name, .. } = inner {
                self.known_interfaces.insert(name.clone());
            }
        }
    }

    fn register_imported_types(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        let Some(context) = self.context.as_ref() else {
            return Ok(());
        };
        let current_module = context.current_module.clone();
        let module_loader = Rc::clone(&context.module_loader);

        for statement in statements {
            match Self::strip_position(statement) {
                Statement::Import { path } => {
                    match module_loader.resolve_import(&current_module, path)? {
                        ImportedType::Export {
                            ty,
                            name,
                            interface,
                        } => {
                            self.import_type_dependencies(&interface, &ty);
                            self.import_class_info(&interface, &name);
                        }

                        // Les alias de type n'ont aucune valeur runtime,
                        // mais doivent être enregistrés AVANT
                        // `collect_declarations` : une fonction, une classe
                        // ou une interface peut référencer l'alias dans sa
                        // signature avant que `check_from_import`/`check_import`
                        // ne soit exécuté.
                        ImportedType::TypeAlias {
                            resolved,
                            interface,
                        } => {
                            self.import_type_dependencies(&interface, &resolved.ty);
                            for (_, constraints) in &resolved.generic_constraints {
                                for constraint in constraints {
                                    let GenericConstraint::Interface(interface_type) = constraint;
                                    self.import_type_dependencies(&interface, interface_type);
                                }
                            }
                            if let Some(binding_name) = path.last() {
                                self.imported_type_aliases
                                    .insert(binding_name.clone(), resolved);
                            }
                        }

                        ImportedType::Module(_) => {}
                    }
                }

                Statement::FromImport { module, items } => {
                    let module_path = module_loader
                        .resolver()
                        .resolve(&current_module, &module.parts)?;
                    let interface = module_loader.interface(&module_path)?;

                    if items.len() == 1 && items[0].name == "*" {
                        let exports = interface.exports.values().cloned().collect::<Vec<_>>();
                        for ty in exports {
                            self.import_type_dependencies(&interface, &ty);
                        }

                        let names = interface.classes.keys().cloned().collect::<Vec<_>>();
                        for name in names {
                            self.import_class_info(&interface, &name);
                        }

                        // Même règle que dans `check_from_import` : `*`
                        // rend aussi les alias de type disponibles pendant
                        // la collecte des signatures.
                        for (name, resolved) in &interface.type_aliases {
                            self.import_type_dependencies(&interface, &resolved.ty);
                            for (_, constraints) in &resolved.generic_constraints {
                                for constraint in constraints {
                                    let GenericConstraint::Interface(interface_type) = constraint;
                                    self.import_type_dependencies(&interface, interface_type);
                                }
                            }
                            self.imported_type_aliases
                                .insert(name.clone(), resolved.clone());
                        }
                    } else {
                        for item in items {
                            if let Some(ty) = interface.exports.get(&item.name).cloned() {
                                self.import_type_dependencies(&interface, &ty);
                            }

                            if let Some(info) = interface.classes.get(&item.name).cloned() {
                                let canonical_name = item.name.clone();
                                self.import_class_info(&interface, &canonical_name);
                                if let Some(alias) = item
                                    .alias
                                    .as_deref()
                                    .filter(|alias| *alias != item.name.as_str())
                                {
                                    self.class_aliases
                                        .insert(alias.to_string(), canonical_name.clone());
                                }
                                if info.is_interface {
                                    self.known_interfaces.insert(canonical_name);
                                }
                            }

                            // Alias de type importé : respecte l'alias local
                            // (`from box import Box as Wrapper`) et devient
                            // disponible avant la collecte des déclarations.
                            if let Some(resolved) = interface.type_aliases.get(&item.name) {
                                self.import_type_dependencies(&interface, &resolved.ty);
                                for (_, constraints) in &resolved.generic_constraints {
                                    for constraint in constraints {
                                        let GenericConstraint::Interface(interface_type) =
                                            constraint;
                                        self.import_type_dependencies(&interface, interface_type);
                                    }
                                }
                                let binding_name = item.alias.as_deref().unwrap_or(&item.name);
                                self.imported_type_aliases
                                    .insert(binding_name.to_string(), resolved.clone());
                            }
                        }
                    }
                }

                _ => {}
            }
        }

        Ok(())
    }

    /// Comme `strip_position`, en retirant aussi UN `Export` enveloppant.
    fn strip_position_and_export(statement: &Statement) -> &Statement {
        let statement = Self::strip_position(statement);

        match statement {
            Statement::Export { statement } => Self::strip_position(statement),
            other => other,
        }
    }

    /// Convertit une annotation en type sémantique en développant les ALIAS
    /// (`Person` -> `{ name: str, age: int }`), y compris dans les arguments
    /// génériques, les unions et les champs de records.
    fn active_generic_environment(&self) -> HashMap<String, Type> {
        self.generic_params
            .iter()
            .cloned()
            .map(|name| (name.clone(), Type::TypeParam(name)))
            .collect()
    }

    fn resolve_type(&self, expr: &TypeExpr) -> Type {
        let environment = self.active_generic_environment();
        self.resolve_type_in_environment(expr, &environment, 0)
    }

    fn resolve_type_with_generic_names(&self, expr: &TypeExpr, names: &[String]) -> Type {
        let environment = names
            .iter()
            .cloned()
            .map(|name| (name.clone(), Type::TypeParam(name)))
            .collect::<HashMap<_, _>>();
        self.resolve_type_in_environment(expr, &environment, 0)
    }

    fn resolve_type_in_environment(
        &self,
        expr: &TypeExpr,
        environment: &HashMap<String, Type>,
        depth: usize,
    ) -> Type {
        if depth > 32 {
            return Type::Dynamic;
        }

        match expr {
            TypeExpr::Named(name) => {
                if name == "Self" {
                    if self.current_interface {
                        return Type::SelfType;
                    }
                    if let Some(current) = &self.current_self_type {
                        return current.clone();
                    }
                }

                if let Some(ty) = environment.get(name) {
                    return ty.clone();
                }

                if let Some(target) = self.class_aliases.get(name) {
                    return Type::Named(target.clone());
                }

                if let Some(alias) = self.aliases.get(name)
                    && alias.generic_params.is_empty()
                {
                    return self.resolve_type_in_environment(&alias.body, environment, depth + 1);
                }

                if let Some(alias) = self.imported_type_aliases.get(name)
                    && alias.generic_params.is_empty()
                {
                    return alias.ty.clone();
                }

                Type::from_type_expr(expr)
            }

            TypeExpr::Generic { name, arguments } => {
                let resolved_arguments = arguments
                    .iter()
                    .map(|argument| {
                        self.resolve_type_in_environment(argument, environment, depth + 1)
                    })
                    .collect::<Vec<_>>();

                if let Some(target) = self.class_aliases.get(name) {
                    return Type::Generic {
                        name: target.clone(),
                        arguments: resolved_arguments,
                    };
                }

                if let Some(alias) = self.aliases.get(name)
                    && alias.generic_params.len() == resolved_arguments.len()
                {
                    let alias_environment = alias
                        .generic_params
                        .iter()
                        .map(|parameter| {
                            let ty = Type::TypeParam(parameter.name.clone());
                            (parameter.name.clone(), ty)
                        })
                        .collect::<HashMap<_, _>>();
                    let resolved = self.resolve_type_in_environment(
                        &alias.body,
                        &alias_environment,
                        depth + 1,
                    );
                    let substitutions = alias
                        .generic_params
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .zip(resolved_arguments.iter().cloned())
                        .collect::<HashMap<_, _>>();
                    return Self::substitute_type(&resolved, &substitutions);
                }

                if let Some(alias) = self.imported_type_aliases.get(name)
                    && alias.generic_params.len() == resolved_arguments.len()
                {
                    let substitutions = alias
                        .generic_params
                        .iter()
                        .cloned()
                        .zip(resolved_arguments.iter().cloned())
                        .collect::<HashMap<_, _>>();
                    return Self::substitute_type(&alias.ty, &substitutions);
                }

                Type::build_generic(name, resolved_arguments)
            }

            TypeExpr::Union(members) => Type::union_of(
                members
                    .iter()
                    .map(|member| self.resolve_type_in_environment(member, environment, depth + 1))
                    .collect(),
            ),

            TypeExpr::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|(name, field)| {
                        (
                            name.clone(),
                            self.resolve_type_in_environment(field, environment, depth + 1),
                        )
                    })
                    .collect(),
            ),

            TypeExpr::Tuple(elements) => Type::Tuple(
                elements
                    .iter()
                    .map(|element| {
                        self.resolve_type_in_environment(element, environment, depth + 1)
                    })
                    .collect(),
            ),

            TypeExpr::Function {
                params,
                return_type,
            } => Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: params
                    .iter()
                    .map(|param| self.resolve_type_in_environment(param, environment, depth + 1))
                    .collect(),
                return_type: Box::new(self.resolve_type_in_environment(
                    return_type,
                    environment,
                    depth + 1,
                )),
            }),
        }
    }

    fn substitute_type(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
        match ty {
            Type::TypeParam(name) => substitutions
                .get(name)
                .cloned()
                .unwrap_or_else(|| ty.clone()),
            Type::List(element) => {
                Type::List(Box::new(Self::substitute_type(element, substitutions)))
            }
            Type::Dict(key, value) => Type::Dict(
                Box::new(Self::substitute_type(key, substitutions)),
                Box::new(Self::substitute_type(value, substitutions)),
            ),
            Type::Tuple(elements) => Type::Tuple(
                elements
                    .iter()
                    .map(|element| Self::substitute_type(element, substitutions))
                    .collect(),
            ),
            Type::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|(name, field)| {
                        (name.clone(), Self::substitute_type(field, substitutions))
                    })
                    .collect(),
            ),
            Type::Union(members) => Type::union_of(
                members
                    .iter()
                    .map(|member| Self::substitute_type(member, substitutions))
                    .collect(),
            ),
            Type::Function(function) => Type::Function(FunctionType {
                generic_params: function.generic_params.clone(),
                is_async: function.is_async,
                generic_constraints: function.generic_constraints.clone(),
                params: function
                    .params
                    .iter()
                    .map(|param| Self::substitute_type(param, substitutions))
                    .collect(),
                return_type: Box::new(Self::substitute_type(&function.return_type, substitutions)),
            }),
            Type::Overloads(overloads) => Type::Overloads(
                overloads
                    .iter()
                    .map(|signature| FunctionType {
                        generic_params: signature.generic_params.clone(),
                        is_async: signature.is_async,
                        generic_constraints: signature.generic_constraints.clone(),
                        params: signature
                            .params
                            .iter()
                            .map(|param| Self::substitute_type(param, substitutions))
                            .collect(),
                        return_type: Box::new(Self::substitute_type(
                            &signature.return_type,
                            substitutions,
                        )),
                    })
                    .collect(),
            ),
            Type::Set(element) => {
                Type::Set(Box::new(Self::substitute_type(element, substitutions)))
            }
            Type::Generic { name, arguments } => Type::Generic {
                name: name.clone(),
                arguments: arguments
                    .iter()
                    .map(|argument| Self::substitute_type(argument, substitutions))
                    .collect(),
            },
            other => other.clone(),
        }
    }

    fn validate_generic_declaration(params: &[GenericParam]) -> Result<Vec<String>, CompileError> {
        let mut names = Vec::with_capacity(params.len());
        for parameter in params {
            if names.contains(&parameter.name) {
                return Err(CompileError::VariableAlreadyDeclared(
                    parameter.name.clone(),
                ));
            }
            names.push(parameter.name.clone());
        }
        Ok(names)
    }

    fn generic_constraints(
        &self,
        params: &[GenericParam],
    ) -> Result<Vec<(String, Vec<GenericConstraint>)>, CompileError> {
        let mut result = Vec::with_capacity(params.len());

        for parameter in params {
            let mut constraints = Vec::with_capacity(parameter.bounds.len());
            let self_type = Type::TypeParam(parameter.name.clone());

            for bound in &parameter.bounds {
                let interface =
                    self.normalize_intrinsic_interface(self.resolve_type(bound), &self_type);

                if !self.is_interface_type(&interface) {
                    return Err(CompileError::InvalidGenericConstraint {
                        parameter: parameter.name.clone(),
                        constraint: format!("{bound:?}"),
                    });
                }

                let constraint = GenericConstraint::Interface(Box::new(interface));

                if !constraints.contains(&constraint) {
                    constraints.push(constraint);
                }
            }

            result.push((parameter.name.clone(), constraints));
        }

        Ok(result)
    }

    /// Une interface opérateur intrinsèque écrite sous forme courte (`Add`)
    /// devient une interface générique instanciée sur le type courant :
    /// `Add<T,T>`, `Eq<T>` ou `Ord<T>`. Une forme déjà générique est conservée.
    fn normalize_intrinsic_interface(&self, ty: Type, self_type: &Type) -> Type {
        match &ty {
            Type::Named(name) => Capability::from_name(name)
                .map(|capability| capability.default_interface_type(self_type))
                .unwrap_or(ty),
            Type::Generic { name, .. } if Capability::from_name(name).is_some() => ty,
            _ => ty,
        }
    }

    fn is_interface_type(&self, ty: &Type) -> bool {
        let (Type::Named(name) | Type::Generic { name, .. }) = ty else {
            return false;
        };

        Capability::from_name(name).is_some()
            || matches!(name.as_str(), "Iterator" | "Iterable")
            || self.known_interfaces.contains(name)
            || self.classes.get(name).is_some_and(|info| info.is_interface)
    }

    fn builtin_iterator_interface_requirements(
        interface_type: &Type,
    ) -> Option<Vec<(String, FunctionType)>> {
        let (name, arguments): (&str, &[Type]) = match interface_type {
            Type::Generic { name, arguments } => (name.as_str(), arguments.as_slice()),
            Type::Named(name) if name == "Iterator" || name == "Iterable" => (name.as_str(), &[]),
            _ => return None,
        };

        let element = arguments.first().cloned().unwrap_or(Type::Dynamic);

        match name {
            "Iterator" if arguments.len() <= 1 => Some(vec![
                (
                    "next".to_string(),
                    FunctionType {
                        generic_params: Vec::new(),
                        is_async: false,
                        generic_constraints: Vec::new(),
                        params: Vec::new(),
                        return_type: Box::new(element.clone()),
                    },
                ),
                (
                    "has_next".to_string(),
                    FunctionType {
                        generic_params: Vec::new(),
                        is_async: false,
                        generic_constraints: Vec::new(),
                        params: Vec::new(),
                        return_type: Box::new(Type::Bool),
                    },
                ),
            ]),
            "Iterable" if arguments.len() <= 1 => Some(vec![(
                "iter".to_string(),
                FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: Vec::new(),
                    return_type: Box::new(Type::Generic {
                        name: "Iterator".to_string(),
                        arguments: vec![element.clone()],
                    }),
                },
            )]),
            _ => None,
        }
    }

    fn interface_instance_for(&self, object_type: &Type, target_name: &str) -> Option<Type> {
        let mut visited = HashSet::new();
        self.interface_instance_for_inner(object_type, target_name, &mut visited)
    }

    fn interface_instance_for_inner(
        &self,
        object_type: &Type,
        target_name: &str,
        visited: &mut HashSet<String>,
    ) -> Option<Type> {
        let key = object_type.to_string();
        if !visited.insert(key) {
            return None;
        }

        let Some(name) = Self::type_name(object_type) else {
            if let Type::TypeParam(parameter) = object_type
                && let Some(constraints) = self.generic_constraints.get(parameter)
            {
                for constraint in constraints {
                    let GenericConstraint::Interface(interface) = constraint;
                    if let Some(found) =
                        self.interface_instance_for_inner(interface, target_name, visited)
                    {
                        return Some(found);
                    }
                }
            }
            return None;
        };

        if name == target_name {
            return Some(object_type.clone());
        }

        let info = self.classes.get(&name)?;

        let substitutions = info
            .generic_params
            .iter()
            .cloned()
            .zip(Self::type_arguments(object_type))
            .collect::<HashMap<_, _>>();

        for interface in &info.interface_types {
            let instantiated = Self::substitute_type(interface, &substitutions);
            if let Some(found) =
                self.interface_instance_for_inner(&instantiated, target_name, visited)
            {
                return Some(found);
            }
        }

        None
    }

    fn interface_element_type(&self, object_type: &Type, interface_name: &str) -> Option<Type> {
        let interface = self.interface_instance_for(object_type, interface_name)?;

        let Type::Generic { arguments, .. } = interface else {
            return None;
        };

        (arguments.len() == 1).then(|| arguments[0].clone())
    }

    fn iterator_element_type(&self, object_type: &Type) -> Option<Type> {
        self.interface_element_type(object_type, "Iterator")
    }

    fn iterable_element_type(&self, object_type: &Type) -> Option<Type> {
        self.interface_element_type(object_type, "Iterable")
    }

    fn iterator_member_type(&self, element: &Type, name: &str) -> Option<Type> {
        let method = |params: Vec<Type>, result: Type| {
            Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params,
                return_type: Box::new(result),
            })
        };

        let iterator_type = |item: Type| Type::Generic {
            name: "Iterator".to_string(),
            arguments: vec![item],
        };

        match name {
            "next" | "peek" => Some(method(Vec::new(), element.clone())),
            "has_next" => Some(method(Vec::new(), Type::Bool)),
            "iter" => Some(method(Vec::new(), iterator_type(element.clone()))),
            "take" | "skip" => Some(method(vec![Type::Int], iterator_type(element.clone()))),
            "collect" | "to_list" => {
                Some(method(Vec::new(), Type::List(Box::new(element.clone()))))
            }
            "count" => Some(method(Vec::new(), Type::Int)),
            "any" | "all" => Some(method(
                vec![Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![element.clone()],
                    return_type: Box::new(Type::Bool),
                })],
                Type::Bool,
            )),

            // `map<U>` transforme les éléments de `Iterator<T>` en `U`.
            // Le callback est contextuellement typé en `func(T) -> U`, puis U
            // est déduit de son type de retour concret.
            "map" => Some(Type::Function(FunctionType {
                generic_params: vec!["U".to_string()],
                is_async: false,
                generic_constraints: Vec::new(),
                params: vec![Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![element.clone()],
                    return_type: Box::new(Type::TypeParam("U".to_string())),
                })],
                return_type: Box::new(iterator_type(Type::TypeParam("U".to_string()))),
            })),

            // `filter` conserve le type d'élément.
            "filter" => Some(method(
                vec![Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![element.clone()],
                    return_type: Box::new(Type::Bool),
                })],
                iterator_type(element.clone()),
            )),

            _ => None,
        }
    }

    fn iteration_element_type(&self, iterable_type: &Type) -> Result<Type, CompileError> {
        if iterable_type.is_dynamic() {
            return Ok(Type::Dynamic);
        }

        if iterable_type.is_standard_collection() {
            return Ok(iterable_type.iterator_element_type());
        }

        if let Some(element) = self.iterator_element_type(iterable_type) {
            return Ok(element);
        }

        if let Some(element) = self.iterable_element_type(iterable_type) {
            return Ok(element);
        }

        Err(CompileError::InvalidIterable {
            found: iterable_type.to_string(),
        })
    }

    fn generic_constraints_map(
        &self,
        params: &[GenericParam],
    ) -> Result<HashMap<String, Vec<GenericConstraint>>, CompileError> {
        Ok(self.generic_constraints(params)?.into_iter().collect())
    }

    fn constraints_imply(&self, active: &GenericConstraint, required: &GenericConstraint) -> bool {
        match (active, required) {
            (GenericConstraint::Interface(active), GenericConstraint::Interface(required)) => {
                self.are_assignable(active, required)
            }
        }
    }

    fn type_implements_interface(&self, ty: &Type, interface: &Type) -> bool {
        if ty.is_dynamic() {
            return true;
        }

        if let Type::Named(name) | Type::Generic { name, .. } = interface
            && let Some(capability) = Capability::from_name(name)
        {
            let normalized = match interface {
                Type::Named(_) => capability.default_interface_type(ty),
                _ => interface.clone(),
            };

            if self
                .intrinsic_interface_result(&capability, ty, &normalized)
                .is_some()
            {
                return true;
            }
        }

        match ty {
            Type::TypeParam(name) => {
                self.generic_constraints
                    .get(name)
                    .is_some_and(|constraints| {
                        constraints.iter().any(|constraint| match constraint {
                            GenericConstraint::Interface(active) => {
                                self.are_assignable(active, interface)
                            }
                        })
                    })
            }
            Type::Union(members) => members
                .iter()
                .all(|member| self.type_implements_interface(member, interface)),
            _ => self.are_assignable(ty, interface),
        }
    }

    fn intrinsic_interface_result(
        &self,
        capability: &Capability,
        left: &Type,
        interface: &Type,
    ) -> Option<Type> {
        let signature = capability.signature_for_interface(interface)?;
        let rhs = signature.params.first()?;
        let intrinsic_result = capability.intrinsic_result(left, rhs)?;

        let expected_output = signature.return_type.as_ref();
        if capability.generic_arity() == 2 && &intrinsic_result != expected_output {
            return None;
        }

        Some(intrinsic_result)
    }

    fn operator_contract_candidates(
        &self,
        operand_type: &Type,
        capability: Capability,
    ) -> Vec<FunctionType> {
        let method_name = capability.operator_method_name();

        match operand_type {
            Type::TypeParam(parameter) => self
                .generic_constraints
                .get(parameter)
                .into_iter()
                .flat_map(|constraints| constraints.iter())
                .map(|GenericConstraint::Interface(interface)| interface.as_ref())
                .flat_map(|interface| self.interface_requirements(interface))
                .filter(|(name, _)| name == method_name)
                .map(|(_, signature)| Self::substitute_self_in_function(&signature, operand_type))
                .collect(),

            Type::Named(name) | Type::Generic { name, .. } => {
                if Capability::from_name(name).is_some() {
                    return self
                        .interface_requirements(operand_type)
                        .into_iter()
                        .filter(|(name, _)| name == method_name)
                        .map(|(_, signature)| signature)
                        .collect();
                }

                let Some(class) = self.classes.get(name) else {
                    return Vec::new();
                };

                class
                    .interface_types
                    .iter()
                    .flat_map(|interface| self.interface_requirements(interface))
                    .filter(|(name, _)| name == method_name)
                    .map(|(_, signature)| {
                        Self::substitute_self_in_function(&signature, operand_type)
                    })
                    .collect()
            }

            _ => Vec::new(),
        }
    }

    fn resolve_operator_contract_result(
        &self,
        operand_type: &Type,
        other_type: &Type,
        capability: Capability,
    ) -> Option<Type> {
        self.operator_contract_candidates(operand_type, capability)
            .into_iter()
            .filter(|signature| signature.params.len() == 1)
            .find(|signature| self.are_assignable(other_type, &signature.params[0]))
            .map(|signature| signature.return_type.as_ref().clone())
    }

    /// Signatures candidates portant `method_name` sur un type concret ou
    /// sur une contrainte d'interface. Les capabilities ne constituent pas
    /// une seconde famille de contraintes génériques : elles désignent des
    /// interfaces intrinsèques.
    #[allow(dead_code)]
    fn find_operator_candidates(
        &self,
        operand_type: &Type,
        method_name: &str,
    ) -> Vec<FunctionType> {
        match operand_type {
            Type::Named(_) | Type::Generic { .. } => {
                self.find_methods_for_type(operand_type, method_name)
            }

            Type::TypeParam(parameter) => self
                .generic_constraints
                .get(parameter)
                .map(|constraints| {
                    constraints
                        .iter()
                        .map(|GenericConstraint::Interface(interface)| interface.as_ref())
                        .flat_map(|interface| self.find_methods_for_type(interface, method_name))
                        .collect()
                })
                .unwrap_or_default(),

            _ => Vec::new(),
        }
    }

    /// Résultat de la recherche d'une méthode d'opérateur sur un opérande.
    #[allow(dead_code)]
    fn resolve_operator_method(
        &self,
        operand_type: &Type,
        other_type: &Type,
        method_name: &str,
    ) -> Result<OperatorMethodLookup, CompileError> {
        let candidates: Vec<_> = self
            .find_operator_candidates(operand_type, method_name)
            .into_iter()
            .filter(|signature| signature.params.len() == 1)
            .collect();

        if candidates.is_empty() {
            return Ok(OperatorMethodLookup::NotFound);
        }

        if let Some(class_name) = Self::type_name(operand_type) {
            self.check_member_visibility(&class_name, method_name)?;
        }

        Ok(candidates
            .iter()
            .find(|signature| self.are_assignable(other_type, &signature.params[0]))
            .map(|signature| OperatorMethodLookup::Resolved(signature.return_type.as_ref().clone()))
            .unwrap_or(OperatorMethodLookup::ArgumentMismatch))
    }

    fn type_satisfies_constraint(&self, ty: &Type, constraint: &GenericConstraint) -> bool {
        match ty {
            Type::Dynamic => true,
            Type::TypeParam(name) => {
                self.generic_constraints
                    .get(name)
                    .is_some_and(|constraints| {
                        constraints
                            .iter()
                            .any(|active| self.constraints_imply(active, constraint))
                    })
            }
            Type::Union(members) => members
                .iter()
                .all(|member| self.type_satisfies_constraint(member, constraint)),
            _ => match constraint {
                GenericConstraint::Interface(interface) => {
                    self.type_implements_interface(ty, interface)
                }
            },
        }
    }

    fn validate_constraint_set(
        &self,
        constraints: &[(String, Vec<GenericConstraint>)],
        substitutions: &HashMap<String, Type>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        for (parameter, constraints) in constraints {
            let Some(actual) = substitutions.get(parameter) else {
                continue;
            };

            for constraint in constraints {
                let instantiated = Self::substitute_generic_constraint(constraint, substitutions);

                if !self.type_satisfies_constraint(actual, &instantiated) {
                    return Err(CompileError::GenericConstraintNotSatisfied {
                        parameter: parameter.clone(),
                        constraint: instantiated.name(),
                        found: actual.to_string(),
                        function: subject_name.to_string(),
                    });
                }
            }
        }

        Ok(())
    }

    fn validate_generic_constraints(
        &self,
        signature: &FunctionType,
        substitutions: &HashMap<String, Type>,
        function_name: &str,
    ) -> Result<(), CompileError> {
        self.validate_constraint_set(&signature.generic_constraints, substitutions, function_name)
    }

    fn validate_nested_generic_declaration(
        outer: &[String],
        params: &[GenericParam],
    ) -> Result<Vec<String>, CompileError> {
        let names = Self::validate_generic_declaration(params)?;
        if let Some(name) = names
            .iter()
            .find(|name| outer.iter().any(|outer_name| outer_name == *name))
        {
            return Err(CompileError::VariableAlreadyDeclared(name.clone()));
        }
        Ok(names)
    }

    fn generic_constraints_in_environment(
        &self,
        params: &[GenericParam],
        environment: &HashMap<String, Type>,
    ) -> Result<HashMap<String, Vec<GenericConstraint>>, CompileError> {
        let mut result = HashMap::with_capacity(params.len());

        for parameter in params {
            let self_type = Type::TypeParam(parameter.name.clone());
            let mut constraints = Vec::with_capacity(parameter.bounds.len());

            for bound in &parameter.bounds {
                let interface = self.normalize_intrinsic_interface(
                    self.resolve_type_in_environment(bound, environment, 0),
                    &self_type,
                );

                if !self.is_interface_type(&interface) {
                    return Err(CompileError::InvalidGenericConstraint {
                        parameter: parameter.name.clone(),
                        constraint: format!("{bound:?}"),
                    });
                }

                let constraint = GenericConstraint::Interface(Box::new(interface));
                if !constraints.contains(&constraint) {
                    constraints.push(constraint);
                }
            }

            result.insert(parameter.name.clone(), constraints);
        }

        Ok(result)
    }

    fn extend_generic_environment(
        outer: &HashMap<String, Type>,
        params: &[GenericParam],
    ) -> HashMap<String, Type> {
        let mut environment = outer.clone();
        for parameter in params {
            environment.insert(
                parameter.name.clone(),
                Type::TypeParam(parameter.name.clone()),
            );
        }
        environment
    }

    /// Vérifie le contrat propre des alias génériques au moment où ils sont
    /// réellement utilisés. Une expansion comme `Alias<Bad> -> List<Bad>`
    /// fait disparaître le nom de l'alias ; il faut donc contrôler ici ses
    /// propres contraintes avant cette expansion.
    fn validate_alias_constraints_in_type_expr(
        &self,
        expr: &TypeExpr,
        environment: &HashMap<String, Type>,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        match expr {
            TypeExpr::Named(_) => Ok(()),
            TypeExpr::Union(members) => {
                for member in members {
                    self.validate_alias_constraints_in_type_expr(
                        member,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            TypeExpr::Record(fields) => {
                for (_, field_type) in fields {
                    self.validate_alias_constraints_in_type_expr(
                        field_type,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            TypeExpr::Tuple(elements) => {
                for element in elements {
                    self.validate_alias_constraints_in_type_expr(
                        element,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            TypeExpr::Function {
                params,
                return_type,
            } => {
                for parameter in params {
                    self.validate_alias_constraints_in_type_expr(
                        parameter,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                self.validate_alias_constraints_in_type_expr(
                    return_type,
                    environment,
                    active_constraints,
                    subject_name,
                )
            }
            TypeExpr::Generic { name, arguments } => {
                for argument in arguments {
                    self.validate_alias_constraints_in_type_expr(
                        argument,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }

                let resolved_arguments = arguments
                    .iter()
                    .map(|argument| self.resolve_type_in_environment(argument, environment, 0))
                    .collect::<Vec<_>>();

                if let Some(alias) = self.aliases.get(name) {
                    if alias.generic_params.len() != resolved_arguments.len() {
                        return Err(CompileError::InvalidGenericArity {
                            name: name.clone(),
                            expected: alias.generic_params.len(),
                            found: resolved_arguments.len(),
                        });
                    }

                    let alias_environment = alias
                        .generic_params
                        .iter()
                        .map(|parameter| {
                            (
                                parameter.name.clone(),
                                Type::TypeParam(parameter.name.clone()),
                            )
                        })
                        .collect::<HashMap<_, _>>();
                    let alias_constraints = self.generic_constraints_in_environment(
                        &alias.generic_params,
                        &alias_environment,
                    )?;
                    let substitutions = alias
                        .generic_params
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .zip(resolved_arguments.iter().cloned())
                        .collect::<HashMap<_, _>>();

                    self.validate_constraint_set_with_context(
                        &alias_constraints
                            .iter()
                            .map(|(parameter, constraints)| {
                                (parameter.clone(), constraints.clone())
                            })
                            .collect::<Vec<_>>(),
                        &substitutions,
                        active_constraints,
                        subject_name,
                    )?;
                } else if let Some(alias) = self.imported_type_aliases.get(name) {
                    if alias.generic_params.len() != resolved_arguments.len() {
                        return Err(CompileError::InvalidGenericArity {
                            name: name.clone(),
                            expected: alias.generic_params.len(),
                            found: resolved_arguments.len(),
                        });
                    }

                    let substitutions = alias
                        .generic_params
                        .iter()
                        .cloned()
                        .zip(resolved_arguments)
                        .collect::<HashMap<_, _>>();
                    self.validate_constraint_set_with_context(
                        &alias.generic_constraints,
                        &substitutions,
                        active_constraints,
                        subject_name,
                    )?;
                }

                Ok(())
            }
        }
    }

    fn validate_alias_constraints_in_expression(
        &self,
        expression: &Expression,
        environment: &HashMap<String, Type>,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        match expression {
            Expression::Unary { right, .. } => self.validate_alias_constraints_in_expression(
                right,
                environment,
                active_constraints,
                subject_name,
            ),
            Expression::Binary { left, right, .. } => {
                self.validate_alias_constraints_in_expression(
                    left,
                    environment,
                    active_constraints,
                    subject_name,
                )?;
                self.validate_alias_constraints_in_expression(
                    right,
                    environment,
                    active_constraints,
                    subject_name,
                )
            }
            Expression::Function { body, .. } => self
                .validate_alias_constraints_in_statements_with_context(
                    body,
                    environment,
                    active_constraints,
                ),
            Expression::Call {
                callee,
                generic_args,
                arguments,
                ..
            } => {
                self.validate_alias_constraints_in_expression(
                    callee,
                    environment,
                    active_constraints,
                    subject_name,
                )?;
                for generic_arg in generic_args {
                    self.validate_alias_constraints_in_type_expr(
                        generic_arg,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                for argument in arguments {
                    self.validate_alias_constraints_in_expression(
                        argument,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            Expression::Member { object, .. } => self.validate_alias_constraints_in_expression(
                object,
                environment,
                active_constraints,
                subject_name,
            ),
            Expression::Index { object, index, .. } => {
                self.validate_alias_constraints_in_expression(
                    object,
                    environment,
                    active_constraints,
                    subject_name,
                )?;
                self.validate_alias_constraints_in_expression(
                    index,
                    environment,
                    active_constraints,
                    subject_name,
                )
            }
            Expression::New {
                generic_args,
                arguments,
                ..
            } => {
                for generic_arg in generic_args {
                    self.validate_alias_constraints_in_type_expr(
                        generic_arg,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                for argument in arguments {
                    self.validate_alias_constraints_in_expression(
                        argument,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            Expression::List(elements) | Expression::Tuple(elements) => {
                for element in elements {
                    self.validate_alias_constraints_in_expression(
                        element,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            Expression::Dict(entries) | Expression::Record(entries) => {
                for (_, value) in entries {
                    self.validate_alias_constraints_in_expression(
                        value,
                        environment,
                        active_constraints,
                        subject_name,
                    )?;
                }
                Ok(())
            }
            Expression::Try(inner) | Expression::Await(inner) => self
                .validate_alias_constraints_in_expression(
                    inner,
                    environment,
                    active_constraints,
                    subject_name,
                ),
            Expression::Ternary {
                condition,
                then_expr,
                else_expr,
            } => {
                self.validate_alias_constraints_in_expression(
                    condition,
                    environment,
                    active_constraints,
                    subject_name,
                )?;
                self.validate_alias_constraints_in_expression(
                    then_expr,
                    environment,
                    active_constraints,
                    subject_name,
                )?;
                self.validate_alias_constraints_in_expression(
                    else_expr,
                    environment,
                    active_constraints,
                    subject_name,
                )
            }
            Expression::Literal(_) | Expression::Variable(_) | Expression::SelfValue => Ok(()),
        }
    }

    fn validate_alias_constraints_in_statements(
        &self,
        statements: &[Statement],
    ) -> Result<(), CompileError> {
        self.validate_alias_constraints_in_statements_with_context(
            statements,
            &HashMap::new(),
            &HashMap::new(),
        )
    }

    fn validate_alias_constraints_in_statements_with_context(
        &self,
        statements: &[Statement],
        environment: &HashMap<String, Type>,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
    ) -> Result<(), CompileError> {
        for statement in statements {
            let statement = Self::strip_position(statement);
            match statement {
                Statement::Positioned { statement, .. } | Statement::Export { statement } => {
                    self.validate_alias_constraints_in_statements_with_context(
                        std::slice::from_ref(statement),
                        environment,
                        active_constraints,
                    )?;
                }
                Statement::Let {
                    name,
                    value,
                    type_annotation,
                    ..
                } => {
                    if let Some(annotation) = type_annotation {
                        self.validate_alias_constraints_in_type_expr(
                            annotation,
                            environment,
                            active_constraints,
                            name,
                        )?;
                    }
                    self.validate_alias_constraints_in_expression(
                        value,
                        environment,
                        active_constraints,
                        name,
                    )?;
                }
                Statement::Assignment { target, value } => {
                    self.validate_alias_constraints_in_expression(
                        value,
                        environment,
                        active_constraints,
                        "assignment",
                    )?;
                    match target {
                        AssignmentTarget::Variable(_) => {}
                        AssignmentTarget::Index { object, index } => {
                            self.validate_alias_constraints_in_expression(
                                object,
                                environment,
                                active_constraints,
                                "assignment",
                            )?;
                            self.validate_alias_constraints_in_expression(
                                index,
                                environment,
                                active_constraints,
                                "assignment",
                            )?;
                        }
                        AssignmentTarget::Member { object, .. } => {
                            self.validate_alias_constraints_in_expression(
                                object,
                                environment,
                                active_constraints,
                                "assignment",
                            )?;
                        }
                    }
                }
                Statement::Expression { expression } => {
                    self.validate_alias_constraints_in_expression(
                        expression,
                        environment,
                        active_constraints,
                        "expression",
                    )?;
                }
                Statement::Block(body) => {
                    self.validate_alias_constraints_in_statements_with_context(
                        body,
                        environment,
                        active_constraints,
                    )?;
                }
                Statement::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    self.validate_alias_constraints_in_expression(
                        condition,
                        environment,
                        active_constraints,
                        "if",
                    )?;
                    self.validate_alias_constraints_in_statements_with_context(
                        then_branch,
                        environment,
                        active_constraints,
                    )?;
                    if let Some(else_branch) = else_branch {
                        self.validate_alias_constraints_in_statements_with_context(
                            else_branch,
                            environment,
                            active_constraints,
                        )?;
                    }
                }
                Statement::While { condition, body } => {
                    self.validate_alias_constraints_in_expression(
                        condition,
                        environment,
                        active_constraints,
                        "while",
                    )?;
                    self.validate_alias_constraints_in_statements_with_context(
                        body,
                        environment,
                        active_constraints,
                    )?;
                }
                Statement::ForIn { iterable, body, .. } => {
                    self.validate_alias_constraints_in_expression(
                        iterable,
                        environment,
                        active_constraints,
                        "for",
                    )?;
                    self.validate_alias_constraints_in_statements_with_context(
                        body,
                        environment,
                        active_constraints,
                    )?;
                }
                Statement::Match { value, arms } => {
                    self.validate_alias_constraints_in_expression(
                        value,
                        environment,
                        active_constraints,
                        "match",
                    )?;
                    for arm in arms {
                        if let Some(guard) = &arm.guard {
                            self.validate_alias_constraints_in_expression(
                                guard,
                                environment,
                                active_constraints,
                                "match",
                            )?;
                        }
                        self.validate_alias_constraints_in_statements_with_context(
                            &arm.body,
                            environment,
                            active_constraints,
                        )?;
                    }
                }
                Statement::Try {
                    try_body,
                    catch_type,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    self.validate_alias_constraints_in_statements_with_context(
                        try_body,
                        environment,
                        active_constraints,
                    )?;
                    if let Some(catch_type) = catch_type {
                        self.validate_alias_constraints_in_type_expr(
                            catch_type,
                            environment,
                            active_constraints,
                            "catch",
                        )?;
                    }
                    if let Some(catch_body) = catch_body {
                        self.validate_alias_constraints_in_statements_with_context(
                            catch_body,
                            environment,
                            active_constraints,
                        )?;
                    }
                    if let Some(finally_body) = finally_body {
                        self.validate_alias_constraints_in_statements_with_context(
                            finally_body,
                            environment,
                            active_constraints,
                        )?;
                    }
                }
                Statement::Function {
                    name,
                    generic_params,
                    param_types,
                    return_type,
                    body,
                    ..
                } => {
                    let function_environment =
                        Self::extend_generic_environment(environment, generic_params);
                    let function_constraints = self.generic_constraints_in_environment(
                        generic_params,
                        &function_environment,
                    )?;
                    let merged =
                        Self::merge_constraint_maps(active_constraints, &function_constraints);
                    self.validate_generic_param_bounds(
                        generic_params,
                        environment,
                        &merged,
                        &format!("function '{name}'"),
                    )?;
                    for annotation in param_types.iter().flatten() {
                        self.validate_alias_constraints_in_type_expr(
                            annotation,
                            &function_environment,
                            &merged,
                            name,
                        )?;
                    }
                    if let Some(annotation) = return_type {
                        self.validate_alias_constraints_in_type_expr(
                            annotation,
                            &function_environment,
                            &merged,
                            name,
                        )?;
                    }
                    self.validate_alias_constraints_in_statements_with_context(
                        body,
                        &function_environment,
                        &merged,
                    )?;
                }
                Statement::Return { value: Some(value) } | Statement::Throw { value } => {
                    self.validate_alias_constraints_in_expression(
                        value,
                        environment,
                        active_constraints,
                        "return",
                    )?;
                }
                Statement::Return { value: None }
                | Statement::Break
                | Statement::Continue
                | Statement::Import { .. }
                | Statement::FromImport { .. } => {}
                Statement::TypeAlias {
                    name,
                    generic_params,
                    type_expr,
                } => {
                    let alias_environment =
                        Self::extend_generic_environment(environment, generic_params);
                    let alias_constraints = self
                        .generic_constraints_in_environment(generic_params, &alias_environment)?;
                    self.validate_generic_param_bounds(
                        generic_params,
                        environment,
                        &alias_constraints,
                        &format!("type alias '{name}'"),
                    )?;
                    self.validate_alias_constraints_in_type_expr(
                        type_expr,
                        &alias_environment,
                        &alias_constraints,
                        &format!("type alias '{name}'"),
                    )?;
                }
                Statement::Class {
                    name,
                    generic_params,
                    bases,
                    fields,
                    methods,
                } => {
                    let class_environment =
                        Self::extend_generic_environment(environment, generic_params);
                    let class_constraints = self
                        .generic_constraints_in_environment(generic_params, &class_environment)?;
                    let merged =
                        Self::merge_constraint_maps(active_constraints, &class_constraints);
                    self.validate_generic_param_bounds(
                        generic_params,
                        environment,
                        &merged,
                        &format!("class '{name}'"),
                    )?;
                    for base in bases {
                        self.validate_alias_constraints_in_type_expr(
                            base,
                            &class_environment,
                            &merged,
                            name,
                        )?;
                    }
                    for field in fields {
                        if let Some(annotation) = &field.type_annotation {
                            self.validate_alias_constraints_in_type_expr(
                                annotation,
                                &class_environment,
                                &merged,
                                name,
                            )?;
                        }
                    }
                    for method in methods {
                        self.validate_method_alias_constraints(
                            method,
                            &class_environment,
                            &merged,
                            name,
                        )?;
                    }
                }
                Statement::Enum {
                    name,
                    generic_params,
                    methods,
                    ..
                } => {
                    let enum_environment =
                        Self::extend_generic_environment(environment, generic_params);
                    let enum_constraints =
                        self.generic_constraints_in_environment(generic_params, &enum_environment)?;
                    let merged = Self::merge_constraint_maps(active_constraints, &enum_constraints);
                    self.validate_generic_param_bounds(
                        generic_params,
                        environment,
                        &merged,
                        &format!("enum '{name}'"),
                    )?;
                    for method in methods {
                        self.validate_method_alias_constraints(
                            method,
                            &enum_environment,
                            &merged,
                            name,
                        )?;
                    }
                }
                Statement::Interface {
                    name,
                    generic_params,
                    bases,
                    methods,
                } => {
                    let interface_environment =
                        Self::extend_generic_environment(environment, generic_params);
                    let interface_constraints = self.generic_constraints_in_environment(
                        generic_params,
                        &interface_environment,
                    )?;
                    let merged =
                        Self::merge_constraint_maps(active_constraints, &interface_constraints);
                    self.validate_generic_param_bounds(
                        generic_params,
                        environment,
                        &merged,
                        &format!("interface '{name}'"),
                    )?;
                    for base in bases {
                        self.validate_alias_constraints_in_type_expr(
                            base,
                            &interface_environment,
                            &merged,
                            name,
                        )?;
                    }
                    for method in methods {
                        self.validate_method_alias_constraints(
                            &FunctionMethod {
                                name: method.name.clone(),
                                generic_params: method.generic_params.clone(),
                                visibility: Visibility::Public,
                                is_static: false,
                                params: method.params.clone(),
                                param_types: method.param_types.clone(),
                                return_type: method.return_type.clone(),
                                body: Vec::new(),
                            },
                            &interface_environment,
                            &merged,
                            name,
                        )?;
                    }
                }
            }
        }

        Ok(())
    }

    fn validate_method_alias_constraints(
        &self,
        method: &FunctionMethod,
        outer_environment: &HashMap<String, Type>,
        outer_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        let method_environment =
            Self::extend_generic_environment(outer_environment, &method.generic_params);
        let method_constraints =
            self.generic_constraints_in_environment(&method.generic_params, &method_environment)?;
        let merged = Self::merge_constraint_maps(outer_constraints, &method_constraints);
        self.validate_generic_param_bounds(
            &method.generic_params,
            outer_environment,
            &merged,
            subject_name,
        )?;
        for annotation in method.param_types.iter().flatten() {
            self.validate_alias_constraints_in_type_expr(
                annotation,
                &method_environment,
                &merged,
                subject_name,
            )?;
        }
        if let Some(annotation) = &method.return_type {
            self.validate_alias_constraints_in_type_expr(
                annotation,
                &method_environment,
                &merged,
                subject_name,
            )?;
        }
        self.validate_alias_constraints_in_statements_with_context(
            &method.body,
            &method_environment,
            &merged,
        )
    }

    fn validate_generic_param_bounds(
        &self,
        params: &[GenericParam],
        outer_environment: &HashMap<String, Type>,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        let environment = Self::extend_generic_environment(outer_environment, params);
        for parameter in params {
            for bound in &parameter.bounds {
                self.validate_alias_constraints_in_type_expr(
                    bound,
                    &environment,
                    active_constraints,
                    subject_name,
                )?;
            }
        }
        Ok(())
    }

    fn merge_constraint_maps(
        outer: &HashMap<String, Vec<GenericConstraint>>,
        inner: &HashMap<String, Vec<GenericConstraint>>,
    ) -> HashMap<String, Vec<GenericConstraint>> {
        let mut merged = outer.clone();
        for (name, constraints) in inner {
            merged.insert(name.clone(), constraints.clone());
        }
        merged
    }

    /// Vérifie les contraintes des classes/interfaces génériques partout où
    /// un type concret peut apparaître dans un contrat déjà collecté.
    ///
    /// Exemple : `Box<T>` exige `T: Base`. Cette règle doit être vraie dans
    /// une annotation (`Box<int>`), une signature, un champ ou un type
    /// imbriqué (`List<Box<int>>`). Les `TypeParam` sont vérifiés contre les
    /// contraintes actives du contexte générique.
    fn validate_declared_type_constraints(&self) -> Result<(), CompileError> {
        for (name, signature) in &self.functions {
            self.validate_function_signature_constraints(signature, name)?;
        }

        // Une fonction surchargée est retirée de `self.functions` dès qu'une
        // seconde arité apparaît. Il faut donc valider aussi toutes les
        // signatures conservées dans `function_overloads`.
        for (name, overloads) in &self.function_overloads {
            // Les fonctions non surchargées sont déjà présentes dans
            // `self.functions`; la table d'overloads est nécessaire ici pour
            // les fonctions dont le nom est réellement surchargé.
            if self.functions.contains_key(name) {
                continue;
            }

            for signature in overloads {
                self.validate_function_signature_constraints(signature, name)?;
            }
        }

        for (class_name, class) in &self.classes {
            let active_constraints = class
                .generic_constraints
                .iter()
                .cloned()
                .collect::<HashMap<_, _>>();

            for signatures in class.methods.values() {
                for signature in signatures {
                    let method_constraints =
                        Self::merge_generic_constraint_maps(&active_constraints, signature);
                    let subject = format!("{class_name}.method");
                    self.validate_function_signature_constraints_in_context(
                        signature,
                        &method_constraints,
                        &subject,
                    )?;
                }
            }

            for signatures in class.static_methods.values() {
                for signature in signatures {
                    let method_constraints =
                        Self::merge_generic_constraint_maps(&active_constraints, signature);
                    let subject = format!("{class_name}.static method");
                    self.validate_function_signature_constraints_in_context(
                        signature,
                        &method_constraints,
                        &subject,
                    )?;
                }
            }

            for field_type in class.fields.values() {
                self.validate_type_constraints_in_context(
                    field_type,
                    &active_constraints,
                    class_name,
                )?;
            }
            for field_type in class.static_fields.values() {
                self.validate_type_constraints_in_context(
                    field_type,
                    &active_constraints,
                    class_name,
                )?;
            }

            for interface_type in &class.interface_types {
                self.validate_type_constraints_in_context(
                    interface_type,
                    &active_constraints,
                    class_name,
                )?;
            }
        }

        Ok(())
    }

    fn merge_generic_constraint_maps(
        outer: &HashMap<String, Vec<GenericConstraint>>,
        signature: &FunctionType,
    ) -> HashMap<String, Vec<GenericConstraint>> {
        let mut merged = outer.clone();
        for (parameter, constraints) in &signature.generic_constraints {
            merged.insert(parameter.clone(), constraints.clone());
        }
        merged
    }

    fn validate_function_signature_constraints(
        &self,
        signature: &FunctionType,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        let active_constraints = signature
            .generic_constraints
            .iter()
            .cloned()
            .collect::<HashMap<_, _>>();
        self.validate_function_signature_constraints_in_context(
            signature,
            &active_constraints,
            subject_name,
        )
    }

    fn validate_function_signature_constraints_in_context(
        &self,
        signature: &FunctionType,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        for parameter in &signature.params {
            self.validate_type_constraints_in_context(parameter, active_constraints, subject_name)?;
        }
        self.validate_type_constraints_in_context(
            &signature.return_type,
            active_constraints,
            subject_name,
        )
    }

    fn validate_type_constraints_in_context(
        &self,
        ty: &Type,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        match ty {
            Type::Generic { name, arguments } => {
                if let Some(info) = self.classes.get(name) {
                    if arguments.len() != info.generic_params.len() {
                        return Err(CompileError::InvalidGenericArity {
                            name: name.clone(),
                            expected: info.generic_params.len(),
                            found: arguments.len(),
                        });
                    }

                    let substitutions = info
                        .generic_params
                        .iter()
                        .cloned()
                        .zip(arguments.iter().cloned())
                        .collect::<HashMap<_, _>>();
                    self.validate_constraint_set_with_context(
                        &info.generic_constraints,
                        &substitutions,
                        active_constraints,
                        subject_name,
                    )?;
                }

                for argument in arguments {
                    self.validate_type_constraints_in_context(
                        argument,
                        active_constraints,
                        subject_name,
                    )?;
                }
            }
            Type::List(element) | Type::Set(element) => {
                self.validate_type_constraints_in_context(
                    element,
                    active_constraints,
                    subject_name,
                )?;
            }
            Type::Dict(key, value) => {
                self.validate_type_constraints_in_context(key, active_constraints, subject_name)?;
                self.validate_type_constraints_in_context(value, active_constraints, subject_name)?;
            }
            Type::Tuple(elements) | Type::Union(elements) => {
                for element in elements {
                    self.validate_type_constraints_in_context(
                        element,
                        active_constraints,
                        subject_name,
                    )?;
                }
            }
            Type::Record(fields) => {
                for (_, field_type) in fields {
                    self.validate_type_constraints_in_context(
                        field_type,
                        active_constraints,
                        subject_name,
                    )?;
                }
            }
            Type::Function(signature) => {
                let nested_constraints =
                    Self::merge_generic_constraint_maps(active_constraints, signature);
                self.validate_function_signature_constraints_in_context(
                    signature,
                    &nested_constraints,
                    subject_name,
                )?;
            }
            Type::Overloads(signatures) => {
                for signature in signatures {
                    let nested_constraints =
                        Self::merge_generic_constraint_maps(active_constraints, signature);
                    self.validate_function_signature_constraints_in_context(
                        signature,
                        &nested_constraints,
                        subject_name,
                    )?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn validate_constraint_set_with_context(
        &self,
        constraints: &[(String, Vec<GenericConstraint>)],
        substitutions: &HashMap<String, Type>,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
        subject_name: &str,
    ) -> Result<(), CompileError> {
        for (parameter, constraints) in constraints {
            let Some(actual) = substitutions.get(parameter) else {
                continue;
            };

            for constraint in constraints {
                let instantiated = Self::substitute_generic_constraint(constraint, substitutions);
                if !self.type_satisfies_constraint_with_context(
                    actual,
                    &instantiated,
                    active_constraints,
                ) {
                    return Err(CompileError::GenericConstraintNotSatisfied {
                        parameter: parameter.clone(),
                        constraint: instantiated.name(),
                        found: actual.to_string(),
                        function: subject_name.to_string(),
                    });
                }
            }
        }

        Ok(())
    }

    fn type_satisfies_constraint_with_context(
        &self,
        ty: &Type,
        constraint: &GenericConstraint,
        active_constraints: &HashMap<String, Vec<GenericConstraint>>,
    ) -> bool {
        match ty {
            Type::Dynamic => true,
            Type::TypeParam(name) => active_constraints.get(name).is_some_and(|constraints| {
                constraints
                    .iter()
                    .any(|active| self.constraints_imply(active, constraint))
            }),
            Type::Union(members) => members.iter().all(|member| {
                self.type_satisfies_constraint_with_context(member, constraint, active_constraints)
            }),
            _ => match constraint {
                GenericConstraint::Interface(interface) => {
                    self.type_implements_interface(ty, interface)
                }
            },
        }
    }

    fn validate_interface_implementations(&self) -> Result<(), CompileError> {
        for (class_name, class) in &self.classes {
            if class.is_interface || !class.enum_variants.is_empty() {
                continue;
            }

            for base in &class.interface_types {
                if self.is_interface_type(base) {
                    self.validate_interface_implementation(class_name, base)?;
                }
            }
        }

        Ok(())
    }

    fn validate_interface_implementation(
        &self,
        class_name: &str,
        interface_type: &Type,
    ) -> Result<(), CompileError> {
        let interface_name =
            Self::type_name(interface_type).unwrap_or_else(|| interface_type.to_string());
        let requirements = self.interface_requirements(interface_type);
        let class_type = self
            .classes
            .get(class_name)
            .map(|class| {
                if class.generic_params.is_empty() {
                    Type::Named(class_name.to_string())
                } else {
                    Type::Generic {
                        name: class_name.to_string(),
                        arguments: class
                            .generic_params
                            .iter()
                            .cloned()
                            .map(Type::TypeParam)
                            .collect(),
                    }
                }
            })
            .unwrap_or_else(|| Type::Named(class_name.to_string()));

        for (method_name, required) in requirements {
            let required = Self::substitute_self_in_function(&required, &class_type);
            let implemented = self.concrete_methods_for_type(&class_type, &method_name);

            let matches = implemented.iter().any(|candidate| {
                self.function_signature_implements_interface(candidate, &required)
            });

            if !matches {
                return Err(CompileError::MissingInterfaceMethod {
                    class_name: class_name.to_string(),
                    interface: interface_name.clone(),
                    method: method_name,
                    arity: required.params.len(),
                });
            }
        }

        Ok(())
    }

    fn function_signature_implements_interface(
        &self,
        candidate: &FunctionType,
        required: &FunctionType,
    ) -> bool {
        candidate.generic_params.len() == required.generic_params.len()
            && candidate.generic_constraints == required.generic_constraints
            && candidate.params.len() == required.params.len()
            && candidate
                .params
                .iter()
                .zip(&required.params)
                .all(|(actual, expected)| actual == expected)
            && candidate.return_type.as_ref() == required.return_type.as_ref()
    }

    fn interface_requirements(&self, interface_type: &Type) -> Vec<(String, FunctionType)> {
        let mut pending = vec![interface_type.clone()];
        let mut visited = HashSet::new();
        let mut seen_methods = HashSet::new();
        let mut result = Vec::new();

        while let Some(current) = pending.pop() {
            let Some(name) = Self::type_name(&current) else {
                continue;
            };
            let key = current.to_string();
            if !visited.insert(key) {
                continue;
            }

            if let Some(builtin) = Self::builtin_iterator_interface_requirements(&current) {
                for (method_name, signature) in builtin {
                    let key = format!("{method_name}/{}", signature.params.len());
                    if seen_methods.insert(key) {
                        result.push((method_name, signature));
                    }
                }
                continue;
            }

            if let Some(capability) = Capability::from_name(&name) {
                if let Some(signature) = capability.signature_for_interface(&current) {
                    let method_name = capability.operator_method_name();
                    let method_key = format!("{method_name}/{}", signature.params.len());
                    if seen_methods.insert(method_key) {
                        result.push((method_name.to_string(), signature));
                    }
                }
                continue;
            }

            let Some(interface) = self.classes.get(&name) else {
                continue;
            };
            if !interface.is_interface {
                continue;
            }

            let substitutions = interface
                .generic_params
                .iter()
                .cloned()
                .zip(Self::type_arguments(&current))
                .collect::<HashMap<_, _>>();

            for (method_name, overloads) in &interface.methods {
                for signature in overloads {
                    let instantiated =
                        Self::substitute_function_signature(signature, &substitutions);
                    let key = format!("{method_name}/{}", instantiated.params.len());
                    if seen_methods.insert(key) {
                        result.push((method_name.clone(), instantiated));
                    }
                }
            }

            for base in &interface.interface_types {
                pending.push(Self::substitute_type(base, &substitutions));
            }
        }

        result
    }

    fn concrete_methods_for_type(
        &self,
        object_type: &Type,
        method_name: &str,
    ) -> Vec<FunctionType> {
        let mut pending = vec![object_type.clone()];
        let mut visited = HashSet::new();
        let mut seen_arities = HashSet::new();
        let mut result = Vec::new();

        while let Some(current) = pending.pop() {
            let Some(name) = Self::type_name(&current) else {
                continue;
            };
            let key = current.to_string();
            if !visited.insert(key) {
                continue;
            }

            let Some(class) = self.classes.get(&name) else {
                continue;
            };
            if class.is_interface {
                continue;
            }

            let substitutions = class
                .generic_params
                .iter()
                .cloned()
                .zip(Self::type_arguments(&current))
                .collect::<HashMap<_, _>>();

            if let Some(overloads) = class.methods.get(method_name) {
                for signature in overloads {
                    if seen_arities.insert(signature.params.len()) {
                        result.push(Self::substitute_function_signature(
                            signature,
                            &substitutions,
                        ));
                    }
                }
            }
        }

        result
    }

    fn collect_declarations(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        for statement in statements {
            match statement {
                Statement::Positioned { statement, .. } => {
                    self.collect_declarations(std::slice::from_ref(statement))?;
                }

                Statement::Export { statement } => {
                    self.collect_declarations(std::slice::from_ref(statement))?;
                }

                Statement::Function {
                    name,
                    generic_params,
                    params,
                    param_types,
                    return_type,
                    is_async,
                    ..
                } => {
                    let generic_names = Self::validate_generic_declaration(generic_params)?;
                    let previous_generics =
                        std::mem::replace(&mut self.generic_params, generic_names.clone());

                    let parameters = params
                        .iter()
                        .enumerate()
                        .map(|(index, _)| {
                            param_types
                                .get(index)
                                .and_then(|annotation| annotation.as_ref())
                                .map_or(Type::Dynamic, |annotation| self.resolve_type(annotation))
                        })
                        .collect::<Vec<_>>();

                    let return_type = return_type
                        .as_ref()
                        .map(|annotation| self.resolve_type(annotation))
                        .unwrap_or(Type::Dynamic);
                    let return_type = if *is_async {
                        Type::Generic {
                            name: "Task".into(),
                            arguments: vec![return_type],
                        }
                    } else {
                        return_type
                    };

                    let generic_constraints = self.generic_constraints(generic_params)?;
                    self.generic_params = previous_generics;

                    let signature = FunctionType {
                        generic_params: generic_names,
                        is_async: *is_async,
                        generic_constraints,
                        params: parameters,
                        return_type: Box::new(return_type),
                    };

                    if let Some(overloads) = self.function_overloads.get_mut(name) {
                        if overloads.insert_unique(signature.clone()).is_err() {
                            return Err(CompileError::DuplicateFunction {
                                name: name.clone(),
                                arity: signature.params.len(),
                            });
                        }

                        if let Some(binding) = self.scopes[0].get_mut(name) {
                            binding.ty = Type::Dynamic;
                        }

                        self.functions.remove(name);
                    } else {
                        self.function_overloads
                            .insert(name.clone(), OverloadSet::from_one(signature.clone()));
                        self.declare_global_declaration(name, Type::Function(signature.clone()))?;
                        self.functions.insert(name.clone(), signature);
                    }
                }

                Statement::Class {
                    name,
                    generic_params,
                    bases,
                    fields,
                    methods,
                } => {
                    let class_generic_names = Self::validate_generic_declaration(generic_params)?;
                    let previous_generics =
                        std::mem::replace(&mut self.generic_params, class_generic_names.clone());
                    let class_generic_constraints = self.generic_constraints(generic_params)?;
                    let previous_self_type =
                        self.current_self_type
                            .replace(if class_generic_names.is_empty() {
                                Type::Named(name.clone())
                            } else {
                                Type::Generic {
                                    name: name.clone(),
                                    arguments: class_generic_names
                                        .iter()
                                        .cloned()
                                        .map(Type::TypeParam)
                                        .collect(),
                                }
                            });
                    let previous_interface_context = self.current_interface;
                    self.current_interface = false;

                    let class_self_type = self
                        .current_self_type
                        .clone()
                        .expect("le type Self de la classe est toujours défini");
                    let interface_types = bases
                        .iter()
                        .map(|base| {
                            self.normalize_intrinsic_interface(
                                self.resolve_type(base),
                                &class_self_type,
                            )
                        })
                        .collect::<Vec<_>>();
                    let interface_names = interface_types
                        .iter()
                        .filter_map(Self::type_name)
                        .collect::<Vec<_>>();

                    for interface_type in &interface_types {
                        if !self.is_interface_type(interface_type) {
                            return Err(CompileError::InvalidInheritanceTarget {
                                owner: name.clone(),
                                target: interface_type.to_string(),
                            });
                        }
                    }

                    let mut method_map: HashMap<String, OverloadSet<FunctionType>> = HashMap::new();
                    let mut field_map: HashMap<String, Type> = HashMap::new();
                    let mut static_method_map: HashMap<String, OverloadSet<FunctionType>> =
                        HashMap::new();
                    let mut static_field_map: HashMap<String, Type> = HashMap::new();
                    let mut private_members: HashSet<String> = HashSet::new();
                    let mut protected_members: HashSet<String> = HashSet::new();

                    for field in fields.iter() {
                        let resolved = field
                            .type_annotation
                            .as_ref()
                            .map(|annotation| self.resolve_type(annotation))
                            .unwrap_or(Type::Dynamic);

                        if field.is_static {
                            static_field_map.insert(field.name.clone(), resolved);
                        } else {
                            field_map.insert(field.name.clone(), resolved);
                        }

                        match field.visibility {
                            Visibility::Private => {
                                private_members.insert(field.name.clone());
                            }
                            Visibility::Protected => {
                                protected_members.insert(field.name.clone());
                            }
                            Visibility::Public => {}
                        }
                    }

                    for method in methods.iter() {
                        let method_generic_names = Self::validate_nested_generic_declaration(
                            &class_generic_names,
                            &method.generic_params,
                        )?;
                        let mut method_environment_names = class_generic_names.clone();
                        method_environment_names.extend(method_generic_names.iter().cloned());
                        let previous =
                            std::mem::replace(&mut self.generic_params, method_environment_names);

                        let params = method
                            .params
                            .iter()
                            .enumerate()
                            .map(|(index, _)| {
                                method
                                    .param_types
                                    .get(index)
                                    .and_then(|annotation| annotation.as_ref())
                                    .map_or(Type::Dynamic, |annotation| {
                                        self.resolve_type(annotation)
                                    })
                            })
                            .collect::<Vec<_>>();

                        let return_type = method
                            .return_type
                            .as_ref()
                            .map(|annotation| self.resolve_type(annotation))
                            .unwrap_or(Type::Dynamic);

                        let generic_constraints =
                            self.generic_constraints(&method.generic_params)?;
                        self.generic_params = previous;

                        let signature = FunctionType {
                            generic_params: method_generic_names,
                            is_async: false,
                            generic_constraints,
                            params,
                            return_type: Box::new(return_type),
                        };

                        // Statique et instance occupent des espaces de noms
                        // SÉPARÉS (comme en TypeScript/PHP) : `foo` peut donc
                        // être à la fois une méthode d'instance et une
                        // méthode statique sans collision d'arité entre elles.
                        let overloads = if method.is_static {
                            static_method_map.entry(method.name.clone()).or_default()
                        } else {
                            method_map.entry(method.name.clone()).or_default()
                        };

                        let arity = signature.params.len();
                        if overloads.insert_unique(signature).is_err() {
                            return Err(CompileError::DuplicateMethod {
                                class_name: name.clone(),
                                method_name: method.name.clone(),
                                arity,
                            });
                        }

                        match method.visibility {
                            Visibility::Private => {
                                private_members.insert(method.name.clone());
                            }
                            Visibility::Protected => {
                                protected_members.insert(method.name.clone());
                            }
                            Visibility::Public => {}
                        }
                    }

                    self.generic_params = previous_generics;
                    self.current_self_type = previous_self_type;
                    self.current_interface = previous_interface_context;
                    self.nominal_parents
                        .insert(name.clone(), interface_names.clone());
                    self.classes.insert(
                        name.clone(),
                        ClassInfo {
                            generic_params: class_generic_names,
                            generic_constraints: class_generic_constraints,
                            is_interface: false,
                            interfaces: interface_names,
                            interface_types,
                            methods: method_map,
                            fields: field_map,
                            static_methods: static_method_map,
                            static_fields: static_field_map,
                            private_members,
                            protected_members,
                            enum_variants: HashSet::new(),
                        },
                    );
                    self.declare_global_declaration(name, Type::Named(name.clone()))?;
                }

                Statement::Enum {
                    name,
                    generic_params,
                    variants,
                    methods,
                } => {
                    let enum_generic_names = Self::validate_generic_declaration(generic_params)?;
                    let previous_generics =
                        std::mem::replace(&mut self.generic_params, enum_generic_names.clone());
                    let enum_generic_constraints = self.generic_constraints(generic_params)?;
                    let mut method_map: HashMap<String, OverloadSet<FunctionType>> = HashMap::new();

                    for method in methods {
                        let method_generic_names = Self::validate_nested_generic_declaration(
                            &enum_generic_names,
                            &method.generic_params,
                        )?;
                        let mut method_environment_names = enum_generic_names.clone();
                        method_environment_names.extend(method_generic_names.iter().cloned());
                        let previous =
                            std::mem::replace(&mut self.generic_params, method_environment_names);

                        let params = method
                            .params
                            .iter()
                            .enumerate()
                            .map(|(index, _)| {
                                method
                                    .param_types
                                    .get(index)
                                    .and_then(|annotation| annotation.as_ref())
                                    .map_or(Type::Dynamic, |annotation| {
                                        self.resolve_type(annotation)
                                    })
                            })
                            .collect::<Vec<_>>();

                        let return_type = method
                            .return_type
                            .as_ref()
                            .map(|annotation| self.resolve_type(annotation))
                            .unwrap_or(Type::Dynamic);

                        let generic_constraints =
                            self.generic_constraints(&method.generic_params)?;
                        self.generic_params = previous;

                        let signature = FunctionType {
                            generic_params: method_generic_names,
                            is_async: false,
                            generic_constraints,
                            params,
                            return_type: Box::new(return_type),
                        };

                        let overloads = method_map.entry(method.name.clone()).or_default();
                        let arity = signature.params.len();

                        if overloads.insert_unique(signature).is_err() {
                            return Err(CompileError::DuplicateMethod {
                                class_name: name.clone(),
                                method_name: method.name.clone(),
                                arity,
                            });
                        }
                    }

                    self.generic_params = previous_generics;
                    let enum_variants = variants.iter().cloned().collect::<HashSet<_>>();

                    self.nominal_parents.insert(name.clone(), Vec::new());
                    self.classes.insert(
                        name.clone(),
                        ClassInfo {
                            generic_params: enum_generic_names,
                            generic_constraints: enum_generic_constraints,
                            is_interface: false,
                            interfaces: Vec::new(),
                            interface_types: Vec::new(),
                            methods: method_map,
                            fields: HashMap::new(),
                            static_methods: HashMap::new(),
                            static_fields: HashMap::new(),
                            private_members: HashSet::new(),
                            protected_members: HashSet::new(),
                            enum_variants,
                        },
                    );
                    self.declare_global_declaration(name, Type::Named(name.clone()))?;
                }

                Statement::Interface {
                    name,
                    generic_params,
                    bases,
                    methods,
                } => {
                    let interface_generic_names =
                        Self::validate_generic_declaration(generic_params)?;
                    let previous_generics = std::mem::replace(
                        &mut self.generic_params,
                        interface_generic_names.clone(),
                    );
                    let previous_self_type = self.current_self_type.take();
                    let previous_interface_context = self.current_interface;
                    self.current_interface = true;
                    let interface_generic_constraints = self.generic_constraints(generic_params)?;
                    let interface_types = bases
                        .iter()
                        .map(|base| {
                            self.normalize_intrinsic_interface(
                                self.resolve_type(base),
                                &Type::SelfType,
                            )
                        })
                        .collect::<Vec<_>>();
                    let interface_names = interface_types
                        .iter()
                        .filter_map(Self::type_name)
                        .collect::<Vec<_>>();
                    for interface_type in &interface_types {
                        if !self.is_interface_type(interface_type) {
                            return Err(CompileError::InvalidInheritanceTarget {
                                owner: name.clone(),
                                target: interface_type.to_string(),
                            });
                        }
                    }
                    let mut method_map: HashMap<String, OverloadSet<FunctionType>> = HashMap::new();

                    for method in methods {
                        let method_generic_names = Self::validate_nested_generic_declaration(
                            &interface_generic_names,
                            &method.generic_params,
                        )?;
                        let mut method_environment_names = interface_generic_names.clone();
                        method_environment_names.extend(method_generic_names.iter().cloned());
                        let previous =
                            std::mem::replace(&mut self.generic_params, method_environment_names);

                        let params = (0..method.arity)
                            .map(|index| {
                                method
                                    .param_types
                                    .get(index)
                                    .and_then(|annotation| annotation.as_ref())
                                    .map_or(Type::Dynamic, |annotation| {
                                        self.resolve_type(annotation)
                                    })
                            })
                            .collect::<Vec<_>>();

                        let return_type = method
                            .return_type
                            .as_ref()
                            .map(|annotation| self.resolve_type(annotation))
                            .unwrap_or(Type::Dynamic);

                        let generic_constraints =
                            self.generic_constraints(&method.generic_params)?;
                        self.generic_params = previous;

                        let signature = FunctionType {
                            generic_params: method_generic_names,
                            is_async: false,
                            generic_constraints,
                            params,
                            return_type: Box::new(return_type),
                        };

                        let overloads = method_map.entry(method.name.clone()).or_default();
                        let arity = signature.params.len();

                        if overloads.insert_unique(signature).is_err() {
                            return Err(CompileError::DuplicateMethod {
                                class_name: name.clone(),
                                method_name: method.name.clone(),
                                arity,
                            });
                        }
                    }

                    self.generic_params = previous_generics;
                    self.current_self_type = previous_self_type;
                    self.current_interface = previous_interface_context;
                    self.nominal_parents
                        .insert(name.clone(), interface_names.clone());
                    self.classes.insert(
                        name.clone(),
                        ClassInfo {
                            generic_params: interface_generic_names,
                            generic_constraints: interface_generic_constraints,
                            is_interface: true,
                            interfaces: interface_names,
                            interface_types,
                            methods: method_map,
                            fields: HashMap::new(),
                            static_methods: HashMap::new(),
                            static_fields: HashMap::new(),
                            private_members: HashSet::new(),
                            protected_members: HashSet::new(),
                            enum_variants: HashSet::new(),
                        },
                    );
                    self.declare_global_declaration(name, Type::Named(name.clone()))?;
                }

                _ => {}
            }
        }

        Ok(())
    }

    fn strip_position(mut statement: &Statement) -> &Statement {
        while let Statement::Positioned {
            statement: inner, ..
        } = statement
        {
            statement = &**inner;
        }
        statement
    }

    fn declare_global_declaration(&mut self, name: &str, ty: Type) -> Result<(), CompileError> {
        let existing_native = self
            .scopes
            .first()
            .and_then(|scope| scope.get(name))
            .is_some_and(|binding| binding.native);

        if let Some(existing) = self.scopes.first().and_then(|scope| scope.get(name))
            && (!existing.native || !existing_native)
        {
            return Err(CompileError::VariableAlreadyDeclared(name.to_string()));
        }

        self.scopes[0].insert(
            name.to_string(),
            Binding {
                ty,
                _mutable: true,
                native: false,
            },
        );
        Ok(())
    }

    fn check_statements(&mut self, statements: &[Statement]) -> Result<(), CompileError> {
        for statement in statements {
            self.check_statement(statement)?;
        }
        Ok(())
    }

    fn check_statement(&mut self, statement: &Statement) -> Result<(), CompileError> {
        match statement {
            Statement::Positioned {
                line,
                column,
                statement,
            } => self.with_location(*line, *column, |checker| checker.check_statement(statement)),

            Statement::Let {
                name,
                value,
                mutable,
                type_annotation,
            } => {
                let declared = type_annotation
                    .as_ref()
                    .map(|annotation| self.resolve_type(annotation));

                let actual = match (&declared, value) {
                    // Un dictionnaire vide n'a aucune information permettant
                    // d'inférer K et V depuis ses éléments.
                    //
                    // Dans :
                    //     let groups: Dict<K, List<T>> = {};
                    //
                    // le type déclaré constitue donc directement le type statique
                    // du dictionnaire vide.
                    (Some(expected), Expression::Dict(fields)) if fields.is_empty() => {
                        expected.clone()
                    }

                    _ => self.check_expression(value)?,
                };

                let declared = declared.unwrap_or_else(|| actual.clone());

                self.validate_type_constraints_in_context(
                    &declared,
                    &self.generic_constraints,
                    name,
                )?;

                self.ensure_assignable(&actual, &declared)?;

                self.declare(
                    name,
                    Binding {
                        ty: declared,
                        _mutable: *mutable,
                        native: false,
                    },
                )
            }

            Statement::Assignment { target, value } => {
                let actual = self.check_expression(value)?;
                self.check_assignment_target(target, &actual)
            }

            Statement::Expression { expression } => {
                self.check_expression(expression)?;
                Ok(())
            }

            Statement::Block(statements) => {
                self.push_scope();
                let result = self.check_statements(statements);
                self.pop_scope();
                result
            }

            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.check_expression(condition)?;
                self.push_scope();
                self.check_statements(then_branch)?;
                self.pop_scope();

                if let Some(else_branch) = else_branch {
                    self.push_scope();
                    self.check_statements(else_branch)?;
                    self.pop_scope();
                }

                Ok(())
            }

            Statement::While { condition, body } => {
                self.check_expression(condition)?;
                self.push_scope();
                let result = self.check_statements(body);
                self.pop_scope();
                result
            }

            Statement::ForIn {
                pattern,
                iterable,
                body,
            } => {
                let iterable_type = self.check_expression(iterable)?;
                let element_type = self.iteration_element_type(&iterable_type)?;
                let bindings = self.check_pattern(pattern, &element_type)?;
                self.ensure_irrefutable_for_pattern(pattern)?;

                self.push_scope();
                for (name, ty) in bindings {
                    self.declare(
                        &name,
                        Binding {
                            ty,
                            _mutable: true,
                            native: false,
                        },
                    )?;
                }
                let result = self.check_statements(body);
                self.pop_scope();
                result
            }

            Statement::Match { value, arms } => {
                let value_type = self.check_expression(value)?;

                self.check_match_exhaustiveness(&value_type, arms)?;

                for arm in arms {
                    self.push_scope();

                    let bindings = self.check_pattern(&arm.pattern, &value_type)?;
                    for (name, ty) in bindings {
                        self.declare(
                            &name,
                            Binding {
                                ty,
                                _mutable: true,
                                native: false,
                            },
                        )?;
                    }

                    if let Some(guard) = &arm.guard {
                        let guard_type = self.check_expression(guard)?;
                        self.ensure_assignable(&guard_type, &Type::Bool)?;
                    }

                    self.check_statements(&arm.body)?;
                    self.pop_scope();
                }

                Ok(())
            }

            Statement::Throw { value } => {
                self.check_expression(value)?;
                Ok(())
            }

            Statement::Try {
                try_body,
                catch_name,
                catch_type,
                catch_body,
                finally_body,
            } => {
                self.push_scope();
                self.check_statements(try_body)?;
                self.pop_scope();

                if let Some(catch_body) = catch_body {
                    if let Some(catch_type) = catch_type {
                        match catch_type {
                            TypeExpr::Named(name) if name.eq_ignore_ascii_case("Err") => {}
                            TypeExpr::Named(name) => {
                                return Err(CompileError::InvalidPattern(format!(
                                    "Type de catch inconnu ou non supporté: '{name}'. Utilisez `Err`."
                                )));
                            }
                            _ => {
                                return Err(CompileError::InvalidPattern(
                                    "Le type d'un catch doit être un type nommé, par exemple `Err`."
                                        .to_string(),
                                ));
                            }
                        }
                    }

                    self.push_scope();
                    if let Some(name) = catch_name {
                        self.declare(
                            name,
                            Binding {
                                ty: Type::Dynamic,
                                _mutable: true,
                                native: false,
                            },
                        )?;
                    }
                    self.check_statements(catch_body)?;
                    self.pop_scope();
                }

                if let Some(finally_body) = finally_body {
                    self.push_scope();
                    self.check_statements(finally_body)?;
                    self.pop_scope();
                }

                Ok(())
            }

            Statement::Function {
                name,
                generic_params,
                params,
                param_types,
                return_type,
                body,
                is_async,
            } => self.check_function(FunctionCheck {
                name,
                generic_params,
                params,
                param_types,
                return_type: return_type.as_ref(),
                body,
                is_async: *is_async,
            }),

            Statement::Return { value } => {
                let actual = value
                    .as_ref()
                    .map(|expression| self.check_expression(expression))
                    .transpose()?
                    .unwrap_or(Type::None);

                if let Some(expected) = &self.current_return_type {
                    self.ensure_assignable(&actual, expected)?;
                }

                self.return_types.push(actual);
                Ok(())
            }

            Statement::Import { path } => self.check_import(path),

            Statement::FromImport { module, items } => self.check_from_import(module, items),

            Statement::Export { statement } => self.check_statement(statement),

            Statement::Class { name, methods, .. } => self.check_class(name, methods),

            Statement::Enum { name, methods, .. } => self.check_class(name, methods),

            Statement::Interface { .. } => Ok(()),

            // Enregistré par `register_aliases` pour les alias de premier
            // niveau ; un alias déclaré dans un bloc s'enregistre ici.
            Statement::TypeAlias {
                name,
                generic_params,
                type_expr,
            } => {
                self.aliases
                    .entry(name.clone())
                    .or_insert_with(|| LocalTypeAlias {
                        generic_params: generic_params.clone(),
                        body: type_expr.clone(),
                    });

                Ok(())
            }

            Statement::Break | Statement::Continue => Ok(()),
        }
    }

    fn check_import(&mut self, path: &[String]) -> Result<(), CompileError> {
        let imported = self.resolve_import(path)?;
        let binding_name = path.last().ok_or(CompileError::InvalidImport)?;

        self.declare_import_binding(binding_name, imported)
    }

    fn check_from_import(
        &mut self,
        module: &ModulePath,
        items: &[ImportItem],
    ) -> Result<(), CompileError> {
        let context = self.context.as_ref().ok_or(CompileError::InvalidImport)?;
        let module_path = context
            .module_loader
            .resolver()
            .resolve(&context.current_module, &module.parts)?;
        let interface = context.module_loader.interface(&module_path)?;

        if items.len() == 1 && items[0].name == "*" {
            for (name, ty) in &interface.exports {
                self.declare_import_binding(
                    name,
                    ImportedType::Export {
                        ty: ty.clone(),
                        name: name.clone(),
                        interface: Rc::clone(&interface),
                    },
                )?;
            }

            // Les alias de type exportés entrent aussi dans le `*`.
            for (name, resolved) in &interface.type_aliases {
                self.declare_import_binding(
                    name,
                    ImportedType::TypeAlias {
                        resolved: resolved.clone(),
                        interface: Rc::clone(&interface),
                    },
                )?;
            }

            return Ok(());
        }

        for item in items {
            if item.name == "*" {
                return Err(CompileError::InvalidImport);
            }

            let binding_name = item.alias.as_deref().unwrap_or(&item.name);

            if let Some(ty) = interface.exports.get(&item.name).cloned() {
                self.declare_import_binding(
                    binding_name,
                    ImportedType::Export {
                        ty,
                        name: item.name.clone(),
                        interface: Rc::clone(&interface),
                    },
                )?;
                continue;
            }

            // `from m import Person;` : Person n'est qu'un alias de type,
            // sans valeur à l'exécution (voir `declare_import_binding`).
            if let Some(resolved) = interface.type_aliases.get(&item.name).cloned() {
                self.declare_import_binding(
                    binding_name,
                    ImportedType::TypeAlias {
                        resolved,
                        interface: Rc::clone(&interface),
                    },
                )?;
                continue;
            }

            return Err(CompileError::ExportNotFound {
                module: module.parts.join("."),
                name: item.name.clone(),
            });
        }

        Ok(())
    }

    fn resolve_import(&self, path: &[String]) -> Result<ImportedType, CompileError> {
        let context = self.context.as_ref().ok_or(CompileError::InvalidImport)?;
        context
            .module_loader
            .resolve_import(&context.current_module, path)
    }

    /// Importe les métadonnées de tous les types utilisés par un contrat
    /// exporté : paramètres/retours de fonctions, contraintes génériques,
    /// arguments de types et membres de classes/interfaces. Le module
    /// consommateur doit disposer des mêmes métadonnées nominales que le
    /// module exporteur pour vérifier les appels et les accès membres.
    fn import_type_dependencies(&mut self, interface: &ModuleTypeInterface, ty: &Type) {
        let mut visited = HashSet::new();
        self.import_type_dependencies_inner(interface, ty, &mut visited);
    }

    fn import_type_dependencies_inner(
        &mut self,
        interface: &ModuleTypeInterface,
        ty: &Type,
        visited: &mut HashSet<String>,
    ) {
        match ty {
            Type::Named(name) => {
                self.import_class_info_inner(interface, name, visited);
            }
            Type::Generic { name, arguments } => {
                self.import_class_info_inner(interface, name, visited);
                for argument in arguments {
                    self.import_type_dependencies_inner(interface, argument, visited);
                }
            }
            Type::List(element) | Type::Set(element) => {
                self.import_type_dependencies_inner(interface, element, visited);
            }
            Type::Dict(key, value) => {
                self.import_type_dependencies_inner(interface, key, visited);
                self.import_type_dependencies_inner(interface, value, visited);
            }
            Type::Tuple(elements) | Type::Union(elements) => {
                for element in elements {
                    self.import_type_dependencies_inner(interface, element, visited);
                }
            }
            Type::Record(fields) => {
                for (_, field_type) in fields {
                    self.import_type_dependencies_inner(interface, field_type, visited);
                }
            }
            Type::Function(signature) => {
                self.import_function_dependencies(interface, signature, visited);
            }
            Type::Overloads(signatures) => {
                for signature in signatures {
                    self.import_function_dependencies(interface, signature, visited);
                }
            }
            _ => {}
        }
    }

    fn import_function_dependencies(
        &mut self,
        interface: &ModuleTypeInterface,
        signature: &FunctionType,
        visited: &mut HashSet<String>,
    ) {
        for parameter in &signature.params {
            self.import_type_dependencies_inner(interface, parameter, visited);
        }
        self.import_type_dependencies_inner(interface, &signature.return_type, visited);

        for (_, constraints) in &signature.generic_constraints {
            for constraint in constraints {
                let GenericConstraint::Interface(interface_type) = constraint;
                self.import_type_dependencies_inner(interface, interface_type, visited);
            }
        }
    }

    /// Enregistre le type nominal `exported_name` d'un module importé, et ses
    /// interfaces parentes/implémentées (transitivement), ainsi que les types
    /// nominaux référencés dans ses contrats. Un type déjà connu localement
    /// sous ce nom n'est pas remplacé.
    fn import_class_info(&mut self, interface: &ModuleTypeInterface, exported_name: &str) {
        let mut visited = HashSet::new();
        self.import_class_info_inner(interface, exported_name, &mut visited);
    }

    fn import_class_info_inner(
        &mut self,
        interface: &ModuleTypeInterface,
        name: &str,
        visited: &mut HashSet<String>,
    ) {
        if !visited.insert(name.to_string()) {
            return;
        }

        let Some(info) = interface.classes.get(name).cloned() else {
            return;
        };

        self.classes
            .entry(name.to_string())
            .or_insert_with(|| info.clone());
        self.nominal_parents
            .entry(name.to_string())
            .or_insert_with(|| info.interfaces.clone());

        if info.is_interface {
            self.known_interfaces.insert(name.to_string());
        }

        for parent in &info.interfaces {
            self.import_class_info_inner(interface, parent, visited);
        }

        for (_, constraints) in &info.generic_constraints {
            for constraint in constraints {
                let GenericConstraint::Interface(interface_type) = constraint;
                self.import_type_dependencies_inner(interface, interface_type, visited);
            }
        }

        for field_type in info.fields.values() {
            self.import_type_dependencies_inner(interface, field_type, visited);
        }
        for field_type in info.static_fields.values() {
            self.import_type_dependencies_inner(interface, field_type, visited);
        }
        for signatures in info.methods.values() {
            for signature in signatures {
                self.import_function_dependencies(interface, signature, visited);
            }
        }
        for signatures in info.static_methods.values() {
            for signature in signatures {
                self.import_function_dependencies(interface, signature, visited);
            }
        }
    }

    /// Nom de la classe désignée par `name`, en suivant un alias d'import
    /// (`from m import Personne as P`).
    fn canonical_class_name(&self, name: &str) -> String {
        self.class_aliases
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
    }

    fn declare_import_binding(
        &mut self,
        binding_name: &str,
        imported: ImportedType,
    ) -> Result<(), CompileError> {
        // Un alias de type n'a AUCUNE existence à l'exécution : pas de
        // liaison-valeur à déclarer, juste le type rendu disponible sous
        // `binding_name` (voir `resolve_type_at`).
        if let ImportedType::TypeAlias {
            resolved,
            interface,
        } = imported
        {
            self.import_type_dependencies(&interface, &resolved.ty);
            for (_, constraints) in &resolved.generic_constraints {
                for constraint in constraints {
                    let GenericConstraint::Interface(interface_type) = constraint;
                    self.import_type_dependencies(&interface, interface_type);
                }
            }
            self.imported_type_aliases
                .insert(binding_name.to_string(), resolved);

            return Ok(());
        }

        let ty = match imported {
            ImportedType::Module(path) => Type::Module(path.to_string_lossy().into_owned()),

            ImportedType::TypeAlias { .. } => unreachable!("traité ci-dessus"),

            ImportedType::Export {
                ty,
                name,
                interface,
            } => {
                // Le binding doit transporter tout le contrat de l'export :
                // types nominaux des signatures, contraintes génériques et
                // métadonnées des classes nécessaires aux accès membres.
                self.import_type_dependencies(&interface, &ty);

                if interface.classes.contains_key(&name) {
                    self.import_class_info(&interface, &name);

                    // `from m import Personne as P` : `P` désigne `Personne`.
                    if binding_name != name {
                        self.class_aliases
                            .insert(binding_name.to_string(), name.clone());
                    }
                }

                ty
            }
        };

        let is_global_scope = self.scopes.len() == 1;
        let native_collision = self
            .scopes
            .last()
            .and_then(|scope| scope.get(binding_name))
            .is_some_and(|binding| binding.native);

        if is_global_scope && native_collision {
            let scope = self
                .scopes
                .last_mut()
                .expect("TypeChecker scope is never empty");
            scope.insert(
                binding_name.to_string(),
                Binding {
                    ty,
                    _mutable: false,
                    native: false,
                },
            );
            return Ok(());
        }

        self.declare(
            binding_name,
            Binding {
                ty,
                _mutable: false,
                native: false,
            },
        )
    }

    fn export_type(&self, statement: &Statement) -> Result<(String, Type), CompileError> {
        match statement {
            Statement::Let { name, .. } => self
                .lookup(name)
                .map(|binding| (name.clone(), binding.ty))
                .ok_or_else(|| CompileError::UndefinedVariable {
                    name: name.clone(),
                    suggestion: None,
                }),

            // Fonction surchargée : UN export, typé par l'ensemble de ses
            // signatures (l'importateur choisit par arité et par type).
            Statement::Function { name, .. }
                if self
                    .function_overloads
                    .get(name)
                    .is_some_and(|overloads| overloads.len() > 1) =>
            {
                let signatures = self
                    .function_overloads
                    .get(name)
                    .cloned()
                    .unwrap_or_default();

                Ok((name.clone(), Type::Overloads(signatures.into_vec())))
            }

            Statement::Function { name, .. } => self
                .functions
                .get(name)
                .cloned()
                .map(|signature| (name.clone(), Type::Function(signature)))
                .ok_or_else(|| CompileError::UndefinedVariable {
                    name: name.clone(),
                    suggestion: None,
                }),

            Statement::Class { name, .. }
            | Statement::Interface { name, .. }
            | Statement::Enum { name, .. } => Ok((name.clone(), Type::Named(name.clone()))),

            _ => Err(CompileError::InvalidExport),
        }
    }

    fn check_function(&mut self, function: FunctionCheck<'_>) -> Result<(), CompileError> {
        let FunctionCheck {
            name,
            generic_params,
            params,
            param_types,
            return_type,
            body,
            is_async,
        } = function;
        let previous_return = self.current_return_type.take();
        let previous_returns = std::mem::take(&mut self.return_types);
        let previous_generics = std::mem::replace(
            &mut self.generic_params,
            generic_params.iter().map(|p| p.name.clone()).collect(),
        );
        let active_generic_constraints = self.generic_constraints_map(generic_params)?;
        let previous_constraints =
            std::mem::replace(&mut self.generic_constraints, active_generic_constraints);

        let function_return_type = return_type
            .map(|annotation| self.resolve_type(annotation))
            .unwrap_or(Type::Dynamic);
        let exposed_return_type = if is_async {
            Type::Generic {
                name: "Task".into(),
                arguments: vec![function_return_type.clone()],
            }
        } else {
            function_return_type.clone()
        };

        let declared_signature = FunctionType {
            generic_params: generic_params.iter().map(|p| p.name.clone()).collect(),
            is_async,
            generic_constraints: self.generic_constraints(generic_params)?,
            params: params
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    param_types
                        .get(index)
                        .and_then(|annotation| annotation.as_ref())
                        .map_or(Type::Dynamic, |annotation| self.resolve_type(annotation))
                })
                .collect(),
            return_type: Box::new(exposed_return_type),
        };

        for parameter in &declared_signature.params {
            self.validate_type_constraints_in_context(parameter, &self.generic_constraints, name)?;
        }
        self.validate_type_constraints_in_context(
            &declared_signature.return_type,
            &self.generic_constraints,
            name,
        )?;

        let nested = self.scopes.len() > 1;
        let parent_scope_index = self.scopes.len() - 1;
        if nested {
            // Surcharge locale : une fonction du même nom est déjà déclarée
            // dans CETTE portée (même arité = erreur).
            if let Some(overloads) = self.local_functions[parent_scope_index].get_mut(name) {
                if overloads.insert_unique(declared_signature.clone()).is_err() {
                    return Err(CompileError::DuplicateFunction {
                        name: name.to_string(),
                        arity: declared_signature.params.len(),
                    });
                }

                if let Some(binding) = self.scopes[parent_scope_index].get_mut(name) {
                    binding.ty = Type::Dynamic;
                }
            } else {
                self.declare(
                    name,
                    Binding {
                        ty: Type::Function(declared_signature.clone()),
                        _mutable: true,
                        native: false,
                    },
                )?;

                self.local_functions[parent_scope_index].insert(
                    name.to_string(),
                    OverloadSet::from_one(declared_signature.clone()),
                );
            }
        }

        self.push_scope();

        for (index, parameter) in params.iter().enumerate() {
            let ty = param_types
                .get(index)
                .and_then(|annotation| annotation.as_ref())
                .map_or(Type::Dynamic, |annotation| self.resolve_type(annotation));

            self.declare(
                parameter,
                Binding {
                    ty,
                    _mutable: true,
                    native: false,
                },
            )?;
        }

        self.current_return_type = return_type.map(|_| function_return_type.clone());
        self.check_statements(body)?;

        let inferred_return = self.infer_return_type();
        // Une fonction annotée `-> None` peut naturellement tomber en fin
        // de corps sans `return`. L'absence de valeur est précisément son
        // résultat normal. Les autres retours annotés restent obligatoires
        // lorsqu'aucun `return` n'est présent, afin de conserver la vérification
        // statique existante.
        let missing_annotated_return = self
            .current_return_type
            .clone()
            .filter(|expected| *expected != Type::None && self.return_types.is_empty());

        if let Some(expected) = missing_annotated_return
            && self.return_types.is_empty()
        {
            self.pop_scope();
            self.current_return_type = previous_return;
            self.return_types = previous_returns;
            self.generic_params = previous_generics;
            self.generic_constraints = previous_constraints;

            return Err(CompileError::TypeMismatch {
                expected: expected.to_string(),
                found: Type::None.to_string(),
            });
        }

        if return_type.is_none() {
            let inferred_exposed_return = if is_async {
                Type::Generic {
                    name: "Task".into(),
                    arguments: vec![inferred_return.clone()],
                }
            } else {
                inferred_return.clone()
            };

            if let Some(function) = self.functions.get_mut(name) {
                *function.return_type = inferred_exposed_return.clone();
            }

            // Fonction locale surchargée : signature de MÊME arité.
            if nested
                && let Some(overloads) = self.local_functions[parent_scope_index].get_mut(name)
                && let Some(signature) = overloads
                    .iter_mut()
                    .find(|signature| signature.params.len() == params.len())
            {
                *signature.return_type = inferred_exposed_return.clone();
            }

            // Fonction surchargée : on met à jour la signature de MÊME arité.
            if !nested
                && let Some(overloads) = self.function_overloads.get_mut(name)
                && let Some(signature) = overloads
                    .iter_mut()
                    .find(|signature| signature.params.len() == params.len())
            {
                *signature.return_type = inferred_exposed_return.clone();
            }

            if nested
                && let Some(binding) = self.scopes[parent_scope_index].get_mut(name)
                && let Type::Function(signature) = &mut binding.ty
            {
                *signature.return_type = inferred_exposed_return;
            }
        }

        self.pop_scope();
        self.current_return_type = previous_return;
        self.return_types = previous_returns;
        self.generic_params = previous_generics;
        self.generic_constraints = previous_constraints;

        Ok(())
    }

    fn check_class(
        &mut self,
        class_name: &str,
        methods: &[FunctionMethod],
    ) -> Result<(), CompileError> {
        let previous_class = self.current_class.take();
        self.current_class = Some(class_name.to_string());

        for method in methods {
            self.check_method(class_name, method)?;
        }

        self.current_class = previous_class;
        Ok(())
    }

    fn check_method(
        &mut self,
        class_name: &str,
        method: &FunctionMethod,
    ) -> Result<(), CompileError> {
        let previous_return = self.current_return_type.take();
        let previous_returns = std::mem::take(&mut self.return_types);
        let class_generics = self
            .classes
            .get(class_name)
            .map(|info| info.generic_params.clone())
            .unwrap_or_default();
        let class_constraints = self
            .classes
            .get(class_name)
            .map(|info| info.generic_constraints.clone())
            .unwrap_or_default();
        let mut active_generics = class_generics;
        active_generics.extend(method.generic_params.iter().map(|p| p.name.clone()));
        let previous_generics = std::mem::replace(&mut self.generic_params, active_generics);

        let mut active_generic_constraints: HashMap<String, Vec<GenericConstraint>> =
            class_constraints.into_iter().collect();
        for (name, constraints) in self.generic_constraints(&method.generic_params)? {
            active_generic_constraints.insert(name, constraints);
        }

        let previous_constraints =
            std::mem::replace(&mut self.generic_constraints, active_generic_constraints);

        let previous_self_type = self.current_self_type.take();
        let previous_interface = self.current_interface;
        self.current_interface = false;
        self.current_self_type = Some(
            if self
                .classes
                .get(class_name)
                .is_some_and(|info| !info.generic_params.is_empty())
            {
                Type::Generic {
                    name: class_name.to_string(),
                    arguments: self
                        .classes
                        .get(class_name)
                        .map(|info| {
                            info.generic_params
                                .iter()
                                .cloned()
                                .map(Type::TypeParam)
                                .collect()
                        })
                        .unwrap_or_default(),
                }
            } else {
                Type::Named(class_name.to_string())
            },
        );

        self.push_scope();

        // Une méthode `static` n'a pas de `self` (elle n'est pas appelée sur
        // une instance) : on ne le déclare donc pas dans la portée vérifiée.
        // Une utilisation de `self` dans son corps échouera alors comme une
        // variable non déclarée — cohérent avec le vrai comportement du
        // compilateur (`compile_static_method` ne réserve pas ce slot).
        if !method.is_static {
            let this_type = self
                .classes
                .get(class_name)
                .filter(|info| !info.generic_params.is_empty())
                .map(|info| Type::Generic {
                    name: class_name.to_string(),
                    arguments: info
                        .generic_params
                        .iter()
                        .cloned()
                        .map(Type::TypeParam)
                        .collect(),
                })
                .unwrap_or_else(|| Type::Named(class_name.to_string()));
            self.declare(
                "self",
                Binding {
                    ty: this_type,
                    _mutable: true,
                    native: false,
                },
            )?;
        }

        for (index, parameter) in method.params.iter().enumerate() {
            let ty = method
                .param_types
                .get(index)
                .and_then(|annotation| annotation.as_ref())
                .map_or(Type::Dynamic, |annotation| self.resolve_type(annotation));

            self.declare(
                parameter,
                Binding {
                    ty,
                    _mutable: true,
                    native: false,
                },
            )?;
        }

        self.current_return_type = method
            .return_type
            .as_ref()
            .map(|annotation| self.resolve_type(annotation));
        self.check_statements(&method.body)?;

        let inferred_return = self.infer_return_type();
        // Une fonction annotée `-> None` peut naturellement tomber en fin
        // de corps sans `return`. L'absence de valeur est précisément son
        // résultat normal. Les autres retours annotés restent obligatoires
        // lorsqu'aucun `return` n'est présent, afin de conserver la vérification
        // statique existante.
        let missing_annotated_return = self
            .current_return_type
            .clone()
            .filter(|expected| *expected != Type::None && self.return_types.is_empty());

        if let Some(expected) = missing_annotated_return
            && self.return_types.is_empty()
        {
            self.pop_scope();
            self.current_return_type = previous_return;
            self.return_types = previous_returns;
            self.generic_params = previous_generics;
            self.generic_constraints = previous_constraints;
            self.current_self_type = previous_self_type;
            self.current_interface = previous_interface;

            return Err(CompileError::TypeMismatch {
                expected: expected.to_string(),
                found: Type::None.to_string(),
            });
        }

        if let Some(class) = self.classes.get_mut(class_name) {
            let overloads = if method.is_static {
                class.static_methods.get_mut(&method.name)
            } else {
                class.methods.get_mut(&method.name)
            };

            if let Some(signature) =
                overloads.and_then(|set| set.get_by_arity_mut(method.params.len()))
                && method.return_type.is_none()
            {
                *signature.return_type = inferred_return;
            }
        }

        self.pop_scope();
        self.current_return_type = previous_return;
        self.return_types = previous_returns;
        self.generic_params = previous_generics;
        self.generic_constraints = previous_constraints;
        self.current_self_type = previous_self_type;
        self.current_interface = previous_interface;

        Ok(())
    }

    fn infer_return_type(&self) -> Type {
        self.return_types
            .iter()
            .cloned()
            .reduce(|left, right| left.merge(&right))
            .unwrap_or(Type::None)
    }

    fn check_assignment_target(
        &mut self,
        target: &AssignmentTarget,
        actual: &Type,
    ) -> Result<(), CompileError> {
        match target {
            AssignmentTarget::Variable(name) => {
                if let Some(binding) = self.lookup(name) {
                    let expected = binding.ty.clone();
                    self.ensure_assignable(actual, &expected)
                } else {
                    Ok(())
                }
            }

            AssignmentTarget::Index { object, index } => {
                let object_type = self.check_expression(object)?;
                let index_type = self.check_expression(index)?;

                match object_type {
                    Type::List(_) | Type::ListDynamic | Type::Tuple(_) | Type::TupleDynamic => {
                        if !matches!(index_type, Type::Int | Type::Float | Type::Dynamic) {
                            return Err(CompileError::TypeMismatch {
                                expected: "int".to_string(),
                                found: index_type.to_string(),
                            });
                        }

                        let expected = object_type.element_type();
                        self.ensure_assignable(actual, &expected)
                    }

                    Type::Dict(key, value) => {
                        self.ensure_assignable(&index_type, &key)?;
                        self.ensure_assignable(actual, &value)
                    }

                    Type::DictDynamic => Ok(()),
                    Type::Dynamic => Ok(()),
                    _ => Ok(()),
                }
            }

            AssignmentTarget::Member { object, name } => {
                let object_type = self.check_expression(object)?;

                if let Some(class_name) = Self::type_name(&object_type) {
                    self.check_member_visibility(&class_name, name)?;

                    // `self.age = valeur` : la valeur doit respecter le type
                    // déclaré du champ (`let age: int`), y compris après
                    // substitution d'un paramètre générique de classe.
                    if let Some(expected) = self.find_field_for_type(&object_type, name) {
                        self.ensure_assignable(actual, &expected)?;
                    }
                }

                // Record : on ne modifie qu'un champ EXISTANT, avec un type
                // compatible.
                if let Type::Record(fields) = &object_type {
                    match fields.iter().find(|(field, _)| field == name) {
                        Some((_, expected)) => self.ensure_assignable(actual, expected)?,

                        None => {
                            return Err(CompileError::InvalidMemberAccess {
                                name: name.to_string(),
                            });
                        }
                    }
                }

                Ok(())
            }
        }
    }

    fn check_expression(&mut self, expression: &Expression) -> Result<Type, CompileError> {
        if self.expression_depth >= MAX_EXPRESSION_DEPTH {
            return Err(CompileError::ExpressionTooDeep {
                limit: MAX_EXPRESSION_DEPTH,
            });
        }

        self.expression_depth += 1;
        let result = self.check_expression_inner(expression);
        self.expression_depth -= 1;

        result
    }

    fn check_expression_inner(&mut self, expression: &Expression) -> Result<Type, CompileError> {
        match expression {
            Expression::Literal(literal) => Ok(match literal {
                Literal::Integer(_) => Type::Int,
                Literal::Float(_) => Type::Float,
                Literal::String(_) => Type::Str,
                Literal::Bool(_) => Type::Bool,
                Literal::None => Type::None,
            }),

            Expression::Variable(name) => {
                let binding = self.lookup(name);
                let function = self.functions.get(name).cloned().map(Type::Function);
                let is_user_defined = binding.is_some() || function.is_some();
                let is_internal_native = builtin_types::spec(name)
                    .is_some_and(|spec| spec.name.starts_with("__kastel_"));
                let is_hidden_concurrency_global = matches!(
                    name.as_str(),
                    "spawn"
                        | "sleep"
                        | "select"
                        | "channel"
                        | "mutex"
                        | "semaphore"
                        | "wait_group"
                        | "barrier"
                        | "rwlock"
                        | "event"
                        | "condvar"
                );

                if !self.internal_natives_visible
                    && !is_user_defined
                    && (is_internal_native || is_hidden_concurrency_global)
                {
                    return Err(CompileError::UndefinedVariable {
                        name: name.clone(),
                        suggestion: None,
                    });
                }

                Ok(binding
                    .map(|binding| binding.ty)
                    .or(function)
                    .unwrap_or(Type::Dynamic))
            }

            Expression::Unary {
                operator, right, ..
            } => {
                let right_type = self.check_expression(right)?;

                match operator {
                    UnaryOp::Not => Ok(Type::Bool),
                    UnaryOp::Negate => {
                        // `-x` avec `x: int | float` : chaque membre doit être
                        // numérique.
                        if let Type::Union(members) = &right_type
                            && members.iter().all(|member| member.numeric_kind().is_some())
                        {
                            Ok(right_type.clone())
                        } else if right_type.is_dynamic() {
                            Ok(Type::Dynamic)
                        } else if right_type.numeric_kind().is_some() {
                            Ok(right_type)
                        } else {
                            Err(CompileError::InvalidUnaryOperation {
                                operator: "-".to_string(),
                                found: right_type.to_string(),
                            })
                        }
                    }
                    UnaryOp::BitNot => {
                        if right_type.is_dynamic() || right_type == Type::Int {
                            Ok(Type::Int)
                        } else {
                            Err(CompileError::InvalidUnaryOperation {
                                operator: "~".to_string(),
                                found: right_type.to_string(),
                            })
                        }
                    }
                }
            }

            Expression::Binary {
                left,
                operator,
                right,
                ..
            } => self.check_binary(left, operator, right),

            Expression::Function { params, body } => {
                let previous_return = self.current_return_type.take();
                let previous_returns = std::mem::take(&mut self.return_types);

                self.push_scope();
                for parameter in params {
                    self.declare(
                        parameter,
                        Binding {
                            ty: Type::Dynamic,
                            _mutable: true,
                            native: false,
                        },
                    )?;
                }

                self.current_return_type = None;
                self.check_statements(body)?;
                let return_type = self.infer_return_type();
                self.pop_scope();

                self.current_return_type = previous_return;
                self.return_types = previous_returns;

                Ok(Type::Function(FunctionType {
                    generic_params: Vec::new(),
                    is_async: false,
                    generic_constraints: Vec::new(),
                    params: vec![Type::Dynamic; params.len()],
                    return_type: Box::new(return_type),
                }))
            }

            Expression::Await(inner) => {
                let awaited = self.check_expression(inner)?;
                match awaited {
                    Type::Generic { name, arguments }
                        if name.eq_ignore_ascii_case("Task") && arguments.len() == 1 =>
                    {
                        Ok(arguments[0].clone())
                    }
                    Type::Dynamic => Ok(Type::Dynamic),
                    other => Err(CompileError::WrongArgumentType {
                        function: "await".into(),
                        index: 0,
                        expected: "Task<T>".into(),
                        found: other.to_string(),
                    }),
                }
            }

            Expression::Call {
                callee,
                generic_args,
                arguments,
                line,
                column,
            } => {
                // Toutes les formes d'appels membres passent par un seul point
                // de décision avant la résolution des callee non-membres.
                let resolved = if let Expression::Member { object, name, .. } = callee.as_ref()
                    && let Some(resolved) =
                        self.check_member_call(object, name, generic_args, arguments)?
                {
                    resolved
                } else {
                    self.resolve_call(callee, generic_args, arguments)?
                };

                let return_type = resolved.return_type.clone();
                self.record_resolved_call(*line, *column, resolved);
                Ok(return_type)
            }

            Expression::List(elements) => {
                if elements.is_empty() {
                    return Ok(Type::List(Box::new(Type::Dynamic)));
                }

                let mut element_type = self.check_expression(&elements[0])?;
                for element in &elements[1..] {
                    let next = self.check_expression(element)?;
                    element_type = element_type.merge(&next);
                }
                Ok(Type::List(Box::new(element_type)))
            }

            Expression::Tuple(elements) => {
                let mut types = Vec::with_capacity(elements.len());
                for element in elements {
                    types.push(self.check_expression(element)?);
                }
                Ok(Type::Tuple(types))
            }

            // Record `{ name: "Bruno", age: 25 }` : type structurel, un champ
            // par clé.
            Expression::Record(fields) => {
                let mut typed_fields = Vec::with_capacity(fields.len());

                for (name, value) in fields {
                    typed_fields.push((name.clone(), self.check_expression(value)?));
                }

                Ok(Type::Record(typed_fields))
            }

            Expression::Dict(fields) => {
                if fields.is_empty() {
                    return Ok(Type::Dict(Box::new(Type::Str), Box::new(Type::Dynamic)));
                }

                let mut value_type = self.check_expression(&fields[0].1)?;
                for (_, value) in &fields[1..] {
                    value_type = value_type.merge(&self.check_expression(value)?);
                }

                Ok(Type::Dict(Box::new(Type::Str), Box::new(value_type)))
            }

            Expression::Index { object, index, .. } => {
                let object_type = self.check_expression(object)?;
                let index_type = self.check_expression(index)?;

                match object_type {
                    Type::List(_) | Type::ListDynamic | Type::Tuple(_) | Type::TupleDynamic => {
                        if !matches!(index_type, Type::Int | Type::Float | Type::Dynamic) {
                            return Err(CompileError::TypeMismatch {
                                expected: "int".to_string(),
                                found: index_type.to_string(),
                            });
                        }
                        // `t[0]` sur un `Tuple<int, str>` : type EXACT de
                        // l'élément quand l'index est un littéral entier.
                        if let (
                            Type::Tuple(elements),
                            Expression::Literal(Literal::Integer(position)),
                        ) = (&object_type, index.as_ref())
                            && let Ok(position) = usize::try_from(*position)
                            && let Some(element) = elements.get(position)
                        {
                            return Ok(element.clone());
                        }

                        Ok(object_type.element_type())
                    }
                    Type::Dict(key, value) => {
                        self.ensure_assignable(&index_type, &key)?;
                        Ok(*value)
                    }
                    Type::DictDynamic | Type::Dynamic => Ok(Type::Dynamic),
                    _ => Ok(Type::Dynamic),
                }
            }

            Expression::Member {
                object,
                name,
                line,
                column,
            } => {
                let object_type = self.check_expression(object)?;
                let member_type = self.member_type(&object_type, name)?;
                let resolved = if matches!(member_type, Type::Dynamic) {
                    ResolvedMember::Dynamic { name: name.clone() }
                } else {
                    ResolvedMember::Property { name: name.clone() }
                };
                self.record_resolved_member(*line, *column, resolved);
                Ok(member_type)
            }

            Expression::New {
                class_name,
                generic_args,
                arguments,
                line,
                column,
            } => {
                let resolved =
                    self.resolve_constructor_call(class_name, generic_args, arguments)?;
                let Some((resolved_class_name, _callable)) = resolved.constructor_details() else {
                    unreachable!("constructor resolution must produce a constructor target");
                };

                debug_assert_eq!(
                    resolved_class_name,
                    self.canonical_class_name(class_name.as_str()),
                    "constructor target must preserve the resolved class name"
                );

                let return_type = resolved.return_type.clone();
                self.record_resolved_call(*line, *column, resolved);
                Ok(return_type)
            }

            Expression::SelfValue => {
                // `self` (valeur) n'a de sens que dans une méthode de classe
                // ou d'enum (`check_class` pose `current_class`). Ailleurs
                // -- fonction libre, record, script -- il n'est lié à rien et
                // échouait à l'exécution (variable globale `self` inconnue).
                // `Self`, le TYPE des interfaces, n'est pas concerné : c'est
                // un `Type::SelfType`, pas cette expression.
                let Some(class_name) = self.current_class.as_ref() else {
                    return Err(CompileError::SelfOutsideClass);
                };

                let Some(class_info) = self.classes.get(class_name) else {
                    return Ok(Type::Named(class_name.clone()));
                };

                if class_info.generic_params.is_empty() {
                    Ok(Type::Named(class_name.clone()))
                } else {
                    Ok(Type::Generic {
                        name: class_name.clone(),
                        arguments: class_info
                            .generic_params
                            .iter()
                            .cloned()
                            .map(Type::TypeParam)
                            .collect(),
                    })
                }
            }

            Expression::Try(inner) => {
                let operand_type = self.check_expression(inner)?;
                let Some(expected_return) = self.current_return_type.clone() else {
                    return Err(CompileError::TypeMismatch {
                        expected: "Option<T> ou Result<T, E>".to_string(),
                        found: "fonction sans type de retour".to_string(),
                    });
                };

                if expected_return.is_dynamic() {
                    return match operand_type {
                        Type::None => Ok(Type::Dynamic),
                        Type::Generic { name, arguments }
                            if name.eq_ignore_ascii_case("Option") && arguments.len() == 1 =>
                        {
                            Ok(arguments[0].clone())
                        }
                        Type::Named(name) if name.eq_ignore_ascii_case("Option") => {
                            Ok(Type::Dynamic)
                        }
                        Type::Generic { name, arguments }
                            if name.eq_ignore_ascii_case("Result") && arguments.len() == 2 =>
                        {
                            Ok(arguments[0].clone())
                        }
                        Type::Named(name) if name.eq_ignore_ascii_case("Result") => {
                            Ok(Type::Dynamic)
                        }
                        Type::Dynamic => Ok(Type::Dynamic),
                        other => Err(CompileError::TypeMismatch {
                            expected: "Option<T> ou Result<T, E>".to_string(),
                            found: other.to_string(),
                        }),
                    };
                }

                match operand_type {
                    Type::None => {
                        if matches!(
                            &expected_return,
                            Type::Generic { name, .. } if name.eq_ignore_ascii_case("Option")
                        ) || matches!(
                            &expected_return,
                            Type::Named(name) if name.eq_ignore_ascii_case("Option")
                        ) {
                            Ok(Type::Dynamic)
                        } else {
                            Err(CompileError::TypeMismatch {
                                expected: "Option<T>".to_string(),
                                found: expected_return.to_string(),
                            })
                        }
                    }

                    Type::Generic { name, arguments }
                        if name.eq_ignore_ascii_case("Option") && arguments.len() == 1 =>
                    {
                        let valid_return = matches!(
                            &expected_return,
                            Type::Generic { name, .. } if name.eq_ignore_ascii_case("Option")
                        ) || matches!(
                            &expected_return,
                            Type::Named(name) if name.eq_ignore_ascii_case("Option")
                        );

                        if !valid_return {
                            return Err(CompileError::TypeMismatch {
                                expected: "Option<T>".to_string(),
                                found: expected_return.to_string(),
                            });
                        }

                        Ok(arguments[0].clone())
                    }

                    Type::Named(name) if name.eq_ignore_ascii_case("Option") => {
                        let valid_return = matches!(
                            &expected_return,
                            Type::Generic { name, .. } if name.eq_ignore_ascii_case("Option")
                        ) || matches!(
                            &expected_return,
                            Type::Named(name) if name.eq_ignore_ascii_case("Option")
                        );

                        if valid_return {
                            Ok(Type::Dynamic)
                        } else {
                            Err(CompileError::TypeMismatch {
                                expected: "Option<T>".to_string(),
                                found: expected_return.to_string(),
                            })
                        }
                    }

                    Type::Generic { name, arguments }
                        if name.eq_ignore_ascii_case("Result") && arguments.len() == 2 =>
                    {
                        match &expected_return {
                            Type::Generic {
                                name,
                                arguments: expected_arguments,
                            } if name.eq_ignore_ascii_case("Result")
                                && expected_arguments.len() == 2 =>
                            {
                                self.ensure_assignable(&arguments[1], &expected_arguments[1])?;
                            }
                            Type::Named(name) if name.eq_ignore_ascii_case("Result") => {}
                            _ => {
                                return Err(CompileError::TypeMismatch {
                                    expected: "Result<T, E>".to_string(),
                                    found: expected_return.to_string(),
                                });
                            }
                        }

                        Ok(arguments[0].clone())
                    }

                    Type::Named(name) if name.eq_ignore_ascii_case("Result") => {
                        let valid_return = matches!(
                            &expected_return,
                            Type::Generic { name, .. } if name.eq_ignore_ascii_case("Result")
                        ) || matches!(
                            &expected_return,
                            Type::Named(name) if name.eq_ignore_ascii_case("Result")
                        );

                        if valid_return {
                            Ok(Type::Dynamic)
                        } else {
                            Err(CompileError::TypeMismatch {
                                expected: "Result<T, E>".to_string(),
                                found: expected_return.to_string(),
                            })
                        }
                    }

                    Type::Dynamic => Err(CompileError::TypeMismatch {
                        expected: "Option<T> ou Result<T, E>".to_string(),
                        found: "Dynamic".to_string(),
                    }),

                    other => Err(CompileError::TypeMismatch {
                        expected: "Option<T> ou Result<T, E>".to_string(),
                        found: other.to_string(),
                    }),
                }
            }

            Expression::Ternary {
                condition,
                then_expr,
                else_expr,
            } => {
                self.check_expression(condition)?;
                let then_type = self.check_expression(then_expr)?;
                let else_type = self.check_expression(else_expr)?;
                Ok(then_type.merge(&else_type))
            }
        }
    }

    fn check_binary(
        &mut self,
        left: &Expression,
        operator: &BinaryOp,
        right: &Expression,
    ) -> Result<Type, CompileError> {
        let left_type = self.check_expression(left)?;
        let right_type = self.check_expression(right)?;

        self.binary_type(operator, left_type, right_type)
    }

    fn is_enum_type(&self, ty: &Type) -> bool {
        let Some(name) = Self::type_name(ty) else {
            return false;
        };

        self.classes
            .get(&name)
            .is_some_and(|info| !info.enum_variants.is_empty())
    }

    /// Type du résultat de `left operator right`. Un opérande UNION
    /// (`int | float`) est typé pour chaque combinaison de ses membres ; les
    /// résultats sont fusionnés (`Number + int` -> `int | float`).
    fn binary_type(
        &self,
        operator: &BinaryOp,
        left_type: Type,
        right_type: Type,
    ) -> Result<Type, CompileError> {
        if matches!(left_type, Type::Union(_)) || matches!(right_type, Type::Union(_)) {
            // `==` / `!=` sur une union : comparer `int | str` à `1` est
            // légitime (c'est le test qui distingue les membres). Une paire de
            // membres incompatible vaut simplement « faux » à l'exécution ;
            // l'expression n'est une erreur que si AUCUNE paire n'est valide.
            let is_equality = matches!(operator, BinaryOp::Equal | BinaryOp::NotEqual);
            let mut results = Vec::new();
            let mut first_error = None;
            for left_member in left_type.members() {
                for right_member in right_type.members() {
                    match self.binary_type(operator, left_member.clone(), right_member) {
                        Ok(result) => results.push(result),
                        Err(error) if is_equality => {
                            first_error.get_or_insert(error);
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
            if results.is_empty()
                && let Some(error) = first_error
            {
                return Err(error);
            }
            return Ok(Type::union_of(results));
        }

        if matches!(operator, BinaryOp::And | BinaryOp::Or) {
            return Ok(left_type.merge(&right_type));
        }

        if let Some(capability) = Capability::from_operator(operator) {
            if left_type.is_dynamic() || right_type.is_dynamic() {
                return Ok(match capability {
                    Capability::Eq | Capability::Ord => Type::Bool,
                    Capability::Div => Type::Float,
                    Capability::BitAnd
                    | Capability::BitOr
                    | Capability::BitXor
                    | Capability::ShiftLeft
                    | Capability::ShiftRight => Type::Int,
                    Capability::Add => {
                        if left_type == Type::Str || right_type == Type::Str {
                            Type::Str
                        } else if left_type.numeric_kind().is_some() {
                            left_type.clone()
                        } else if right_type.numeric_kind().is_some() {
                            right_type.clone()
                        } else {
                            Type::Dynamic
                        }
                    }
                    _ => {
                        if left_type.numeric_kind().is_some() {
                            left_type.clone()
                        } else if right_type.numeric_kind().is_some() {
                            right_type.clone()
                        } else {
                            Type::Dynamic
                        }
                    }
                });
            }

            if capability == Capability::Eq
                && left_type == right_type
                && self.is_enum_type(&left_type)
            {
                return Ok(Type::Bool);
            }

            if let Some(result) = capability.intrinsic_result(&left_type, &right_type) {
                return Ok(result);
            }

            let Some(result) =
                self.resolve_operator_contract_result(&left_type, &right_type, capability)
            else {
                return Err(CompileError::InvalidBinaryOperation {
                    operator: binary_symbol(operator).to_string(),
                    left: left_type.to_string(),
                    right: right_type.to_string(),
                });
            };

            return Ok(match capability {
                Capability::Eq | Capability::Ord => Type::Bool,
                _ => result,
            });
        }

        if matches!(operator, BinaryOp::Is) {
            return Ok(Type::Bool);
        }

        Err(CompileError::InvalidBinaryOperation {
            operator: binary_symbol(operator).to_string(),
            left: left_type.to_string(),
            right: right_type.to_string(),
        })
    }

    fn member_type(&self, object_type: &Type, name: &str) -> Result<Type, CompileError> {
        if let Some(signature) = object_type.io_file_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.channel_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.task_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.mutex_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.semaphore_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.wait_group_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.barrier_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.event_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.rwlock_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.condvar_member_type(name) {
            return Ok(signature);
        }

        if let Some(signature) = object_type.option_result_member_type(name) {
            return Ok(signature);
        }

        match object_type {
            Type::Named(class_name)
            | Type::Generic {
                name: class_name, ..
            } => {
                self.check_member_visibility(class_name, name)?;

                let signatures = self.find_methods_for_type(object_type, name);

                if signatures.len() == 1 {
                    let signature = Self::substitute_self_in_function(&signatures[0], object_type);

                    return Ok(Type::Function(signature));
                }

                if signatures.len() > 1 {
                    return Ok(Type::Dynamic);
                }

                // Les méthodes par défaut (`map`, `filter`, `take`, ...)
                // appartiennent au protocole Iterator, pas à Iterable.
                if let Some(element) = self.iterator_element_type(object_type)
                    && let Some(signature) = self.iterator_member_type(&element, name)
                {
                    return Ok(signature);
                }

                // Variant d'enum : `Color.Red` retourne le type instancié de
                // l'enum, par exemple `Result<int, str>`.
                if let Some(info) = self.classes.get(class_name)
                    && info.enum_variants.contains(name)
                {
                    if info.generic_params.is_empty() {
                        return Ok(object_type.clone());
                    }

                    return Ok(match object_type {
                        Type::Generic { .. } => object_type.clone(),
                        Type::Named(_) => Type::Generic {
                            name: class_name.clone(),
                            arguments: info.generic_params.iter().map(|_| Type::Dynamic).collect(),
                        },
                        _ => unreachable!(),
                    });
                }

                if let Some(field_type) = self.find_field_for_type(object_type, name) {
                    return Ok(field_type);
                }

                // Membre STATIQUE (`NomClasse.membre` sans appel, ou accès
                // via une instance) : espace de noms séparé de `methods`/
                // `fields`, non hérité.
                let static_signatures = self.find_static_methods(class_name, name);

                if static_signatures.len() == 1 {
                    return Ok(Type::Function(static_signatures[0].clone()));
                }

                if static_signatures.len() > 1 {
                    return Ok(Type::Dynamic);
                }

                if let Some(field_type) = self.find_static_field(class_name, name) {
                    return Ok(field_type);
                }
            }

            Type::TypeParam(parameter) => {
                let Some(constraints) = self.generic_constraints.get(parameter) else {
                    return Err(CompileError::InvalidMemberAccess {
                        name: name.to_string(),
                    });
                };

                let mut candidate: Option<FunctionType> = None;

                for constraint in constraints {
                    let GenericConstraint::Interface(interface) = constraint;

                    let signatures = self.find_methods_for_type(interface, name);
                    if signatures.len() > 1 {
                        return Ok(Type::Dynamic);
                    }
                    if let Some(signature) = signatures.into_iter().next() {
                        let signature = Self::substitute_self_in_function(
                            &signature,
                            &Type::TypeParam(parameter.clone()),
                        );
                        if candidate.is_some() {
                            return Ok(Type::Dynamic);
                        }
                        candidate = Some(signature);
                    }
                }

                // Les méthodes par défaut (`map`, `filter`, `take`, ...)
                // appartiennent au protocole Iterator, pas à Iterable.
                if let Some(element) = self.iterator_element_type(object_type)
                    && let Some(signature) = self.iterator_member_type(&element, name)
                {
                    return Ok(signature);
                }

                return candidate.map(Type::Function).ok_or_else(|| {
                    CompileError::InvalidMemberAccess {
                        name: name.to_string(),
                    }
                });
            }

            Type::Module(path) => {
                let context =
                    self.context
                        .as_ref()
                        .ok_or_else(|| CompileError::InvalidMemberAccess {
                            name: name.to_string(),
                        })?;
                let interface = context
                    .module_loader
                    .interface(std::path::Path::new(path))?;
                return interface.exports.get(name).cloned().ok_or_else(|| {
                    CompileError::InvalidMemberAccess {
                        name: name.to_string(),
                    }
                });
            }

            // Record : forme fixe, donc un champ inexistant est une erreur
            // certaine. Un champ l'emporte sur les méthodes d'introspection.
            Type::Record(fields) => {
                if let Some((_, field_type)) = fields.iter().find(|(field, _)| field == name) {
                    return Ok(field_type.clone());
                }

                return object_type.record_method_type(name).ok_or_else(|| {
                    CompileError::InvalidMemberAccess {
                        name: name.to_string(),
                    }
                });
            }

            Type::Set(_) | Type::SetDynamic => {
                if let Some(replacement) = object_type.renamed_member(name) {
                    return Err(CompileError::RenamedMember {
                        name: name.to_string(),
                        replacement: replacement.to_string(),
                    });
                }

                // Type connu : un membre inexistant est une erreur certaine.
                return object_type.set_member_type(name).ok_or_else(|| {
                    CompileError::InvalidMemberAccess {
                        name: name.to_string(),
                    }
                });
            }

            // Accès SANS appel (`a.length`) : seuls les noms supprimés sont
            // signalés. Les méthodes standard typées sont traitées à
            // l'appel (voir `Expression::Call`), car `d.size` peut être une
            // clé de dict.
            Type::List(_)
            | Type::ListDynamic
            | Type::Dict(_, _)
            | Type::DictDynamic
            | Type::Tuple(_)
            | Type::TupleDynamic
            | Type::Str
            | Type::Range => {
                if let Some(replacement) = object_type.renamed_member(name) {
                    return Err(CompileError::RenamedMember {
                        name: name.to_string(),
                        replacement: replacement.to_string(),
                    });
                }
            }

            _ => {}
        }

        // Toutes les valeurs primitives exposées par la VM supportent
        // `to_string()`. Cette signature statique est nécessaire pour que
        // l'inférence des callbacks génériques (notamment `Iterator::map`)
        // obtienne réellement `str` au lieu de retomber sur `Dynamic`.
        if matches!(
            object_type,
            Type::Int | Type::Float | Type::Bool | Type::None
        ) && name == "to_string"
        {
            return Ok(Type::Function(FunctionType {
                generic_params: Vec::new(),
                is_async: false,
                generic_constraints: Vec::new(),
                params: Vec::new(),
                return_type: Box::new(Type::Str),
            }));
        }

        Ok(Type::Dynamic)
    }

    /// Résout une construction `new Class(...)` dans la même métadonnée
    /// sémantique qu'un appel normal. La résolution conserve également le
    /// nom de classe, car un constructeur n'est pas une fonction utilisateur
    /// ordinaire et devra être distingué lors d'une future émission sémantique.
    fn resolve_constructor_call(
        &mut self,
        raw_class_name: &str,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
    ) -> Result<ResolvedCall, CompileError> {
        let class_name = self.canonical_class_name(raw_class_name);

        if self
            .classes
            .get(&class_name)
            .is_some_and(|info| !info.enum_variants.is_empty())
        {
            return Err(CompileError::TypeMismatch {
                expected: "class".to_string(),
                found: format!("enum {class_name}"),
            });
        }

        // Constructeur `private` : `new` n'est permis que dans le
        // corps de la classe qui le déclare.
        self.check_member_visibility(&class_name, CONSTRUCTOR_NAME)?;

        let class_info = self.classes.get(&class_name).cloned();
        let class_generic_names = class_info
            .as_ref()
            .map(|info| info.generic_params.clone())
            .unwrap_or_default();

        let mut class_arguments = if !generic_args.is_empty() {
            if generic_args.len() != class_generic_names.len() {
                return Err(CompileError::InvalidGenericArity {
                    name: class_name.clone(),
                    expected: class_generic_names.len(),
                    found: generic_args.len(),
                });
            }

            generic_args
                .iter()
                .map(|argument| self.resolve_type(argument))
                .collect::<Vec<_>>()
        } else {
            vec![Type::Dynamic; class_generic_names.len()]
        };

        // Une classe générique peut déduire ses paramètres depuis son
        // constructeur : `new Box(42)` devient `Box<int>`.
        if !class_generic_names.is_empty()
            && generic_args.is_empty()
            && let Some(inferred) = self.infer_class_arguments_from_constructor(
                &class_name,
                arguments,
                &class_generic_names,
            )?
        {
            class_arguments = inferred;
        }

        if let Some(info) = &class_info
            && !info.generic_constraints.is_empty()
        {
            let substitutions = class_generic_names
                .iter()
                .cloned()
                .zip(class_arguments.iter().cloned())
                .collect::<HashMap<_, _>>();
            self.validate_constraint_set(&info.generic_constraints, &substitutions, &class_name)?;
        }

        let instance_type = if class_generic_names.is_empty() {
            Type::Named(class_name.clone())
        } else {
            Type::Generic {
                name: class_name.clone(),
                arguments: class_arguments,
            }
        };

        let signatures = self.find_methods_for_type(&instance_type, CONSTRUCTOR_NAME);

        if !signatures.is_empty() {
            let callable = CallableTarget::Overloaded(signatures);
            let signature = self.resolve_owned_callable(
                &callable,
                &[],
                arguments,
                &format!("{class_name}.{CONSTRUCTOR_NAME}"),
            )?;

            return Ok(ResolvedCall::from_constructor(
                class_name,
                callable,
                signature,
                instance_type,
            ));
        }

        for argument in arguments {
            self.check_expression(argument)?;
        }

        if !arguments.is_empty() && self.class_is_known(&class_name) {
            return Err(CompileError::WrongArgumentCount {
                expected: 0,
                found: arguments.len(),
            });
        }

        Ok(ResolvedCall::implicit_constructor(
            class_name,
            instance_type,
        ))
    }

    /// Résout un appel non-membre en une petite valeur sémantique réutilisable.
    ///
    /// La vérification des arguments reste effectuée ici, mais le résultat est
    /// désormais conservé sous une forme explicite : cible, signature choisie
    /// éventuelle et type de retour. Cela prépare une future représentation
    /// minimale des call-sites sans introduire de HIR/MIR supplémentaire.
    fn resolve_call(
        &mut self,
        callee: &Expression,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
    ) -> Result<ResolvedCall, CompileError> {
        let function_name = self.expression_name(callee);

        match self.resolve_call_target(callee)? {
            CallTarget::Native(spec) => {
                if let Some(result) = self.check_native_call(&spec, generic_args, arguments)? {
                    return Ok(ResolvedCall::special(CallTarget::Native(spec), result));
                }

                // Une native standard utilise sa signature déclarée dans
                // le registre ; aucun second contrat ne doit être déduit
                // depuis le binding runtime.
                let resolved =
                    self.resolve_type_callable(&spec.ty, generic_args, arguments, &function_name)?;
                let (_, signature, return_type) = resolved.into_parts();

                match signature {
                    Some(signature) => Ok(ResolvedCall::from_signature(
                        CallTarget::Native(spec),
                        signature,
                    )),
                    None => Ok(ResolvedCall::special(CallTarget::Native(spec), return_type)),
                }
            }
            CallTarget::Callable(callable) => {
                let signature = self.resolve_owned_callable(
                    &callable,
                    generic_args,
                    arguments,
                    &function_name,
                )?;
                Ok(ResolvedCall::from_signature(
                    CallTarget::Callable(callable),
                    signature,
                ))
            }
            CallTarget::Method { .. } | CallTarget::StaticMethod { .. } => {
                unreachable!("method targets are resolved through Expression::Call member routing")
            }
            CallTarget::Constructor { .. } => {
                unreachable!("constructor targets are resolved through Expression::New")
            }
            CallTarget::Dynamic => {
                for argument in arguments {
                    self.check_expression(argument)?;
                }
                Ok(ResolvedCall::dynamic())
            }
        }
    }

    /// Classe la cible d'un appel non-membre avant la validation des arguments.
    ///
    /// L'ordre est contractuel : une native visible gagne sur le nom libre, puis
    /// une surcharge utilisateur est conservée comme ensemble de signatures.
    /// Tout le reste est ramené à son `Type` normal et traité par le résolveur.
    fn resolve_call_target(&mut self, callee: &Expression) -> Result<CallTarget, CompileError> {
        if let Some(spec) = self.visible_native_spec(callee) {
            return Ok(CallTarget::Native(spec.clone()));
        }

        if let Expression::Variable(name) = callee
            && let Some(signatures) = self.overloads_of(name)
        {
            return Ok(CallTarget::Callable(CallableTarget::Overloaded(signatures)));
        }

        match self.check_expression(callee)? {
            Type::Function(signature) => Ok(CallTarget::Callable(CallableTarget::One(signature))),
            Type::Overloads(signatures) => {
                Ok(CallTarget::Callable(CallableTarget::Overloaded(signatures)))
            }
            Type::Dynamic => Ok(CallTarget::Dynamic),
            other => Err(CompileError::NotCallable {
                found: other.to_string(),
            }),
        }
    }

    /// Résout le contrat natif visible pour un callee variable.
    ///
    /// La présence d'un binding utilisateur du même nom empêche toute interprétation
    /// spéciale : seules les bindings explicitement marquées `native` peuvent
    /// emprunter la table des contrats natifs.
    fn visible_native_spec(
        &self,
        callee: &Expression,
    ) -> Option<&'static builtin_types::NativeSpec> {
        let Expression::Variable(name) = callee else {
            return None;
        };

        let binding = self.lookup(name)?;
        if !binding.native {
            return None;
        }

        builtin_types::spec(name)
    }

    /// Vérifie et résout un appel natif/intrinsèque.
    ///
    /// `Some(type)` signifie que l'appel possède une sémantique spéciale et que
    /// le traitement général des appels ne doit pas continuer. `None` signifie
    /// que la native suit sa signature normale.
    fn check_native_call(
        &mut self,
        spec: &builtin_types::NativeSpec,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
    ) -> Result<Option<Type>, CompileError> {
        validate_arity(&spec.arity, arguments.len()).map_err(|error| {
            CompileError::WrongArgumentCount {
                expected: error.expected,
                found: error.found,
            }
        })?;

        match spec.kind {
            builtin_types::NativeKind::Intrinsic(builtin_types::Intrinsic::Yield) => {
                Ok(Some(Type::None))
            }

            builtin_types::NativeKind::Intrinsic(builtin_types::Intrinsic::Sleep) => {
                let duration_type = self.check_expression(
                    arguments
                        .first()
                        .expect("l'arité de sleep doit être validée avant l'accès à l'argument"),
                )?;

                if !matches!(duration_type, Type::Int | Type::Dynamic) {
                    return Err(CompileError::WrongArgumentType {
                        function: spec.public_name().into(),
                        index: 0,
                        expected: "int".into(),
                        found: duration_type.to_string(),
                    });
                }

                Ok(Some(Type::None))
            }

            builtin_types::NativeKind::Intrinsic(builtin_types::Intrinsic::Select) => {
                if let Some(timeout) = arguments.get(1) {
                    let timeout_type = self.check_expression(timeout)?;
                    if !matches!(timeout_type, Type::Int | Type::Dynamic) {
                        return Err(CompileError::WrongArgumentType {
                            function: spec.public_name().into(),
                            index: 1,
                            expected: "int".into(),
                            found: timeout_type.to_string(),
                        });
                    }
                }

                let channels_type = self.check_expression(arguments.first().expect(
                    "l'arité de select doit être validée avant l'accès au premier argument",
                ))?;

                let is_channel = |ty: &Type| {
                    matches!(ty, Type::Dynamic)
                        || matches!(
                            ty,
                            Type::Generic { name, arguments }
                                if name.eq_ignore_ascii_case("Channel") && arguments.len() == 1
                        )
                };

                let channel_element_type = |ty: &Type| match ty {
                    Type::Generic { name, arguments }
                        if name.eq_ignore_ascii_case("Channel") && arguments.len() == 1 =>
                    {
                        Some(arguments[0].clone())
                    }
                    _ => None,
                };

                let is_select_case = |ty: &Type| match ty {
                    Type::Dynamic => true,
                    _ if is_channel(ty) => true,
                    Type::Tuple(elements) if elements.len() == 2 => is_channel(&elements[0]),
                    _ => false,
                };

                let validate_select_case = |checker: &Self,
                                            case_type: &Type|
                 -> Result<(), CompileError> {
                    match case_type {
                        Type::Dynamic => Ok(()),
                        _ if is_channel(case_type) => Ok(()),
                        Type::Tuple(types) if types.len() == 2 => {
                            if !is_channel(&types[0]) {
                                return Err(CompileError::WrongArgumentType {
                                    function: spec.public_name().into(),
                                    index: 0,
                                    expected: "List<Channel<dynamic>> or List<(Channel<dynamic>, dynamic)>".into(),
                                    found: types[0].to_string(),
                                });
                            }

                            if let Some(element_type) = channel_element_type(&types[0])
                                && !checker.are_assignable(&types[1], &element_type)
                            {
                                return Err(CompileError::WrongArgumentType {
                                    function: spec.public_name().into(),
                                    index: 0,
                                    expected: format!(
                                        "List<(Channel<{element_type}>, {element_type})>"
                                    ),
                                    found: case_type.to_string(),
                                });
                            }

                            Ok(())
                        }
                        _ => Err(CompileError::WrongArgumentType {
                            function: spec.public_name().into(),
                            index: 0,
                            expected: "List<Channel<dynamic>> or List<(Channel<dynamic>, dynamic)>"
                                .into(),
                            found: case_type.to_string(),
                        }),
                    }
                };

                match &channels_type {
                    Type::List(element_type) => {
                        if !is_select_case(element_type) {
                            return Err(CompileError::WrongArgumentType {
                                function: spec.public_name().into(),
                                index: 0,
                                expected:
                                    "List<Channel<dynamic>> or List<(Channel<dynamic>, dynamic)>"
                                        .into(),
                                found: channels_type.to_string(),
                            });
                        }
                        validate_select_case(self, element_type)?;
                    }
                    Type::ListDynamic | Type::Dynamic => {}
                    _ => {
                        return Err(CompileError::WrongArgumentType {
                            function: spec.public_name().into(),
                            index: 0,
                            expected: "List<Channel<dynamic>> or List<(Channel<dynamic>, dynamic)>"
                                .into(),
                            found: channels_type.to_string(),
                        });
                    }
                }

                Ok(Some(Type::Tuple(vec![
                    Type::Int,
                    Type::Dynamic,
                    Type::Bool,
                ])))
            }

            builtin_types::NativeKind::Intrinsic(builtin_types::Intrinsic::Spawn) => {
                let callee_type = self.check_expression(
                    arguments
                        .first()
                        .expect("l'arité de spawn doit être validée avant l'accès au callee"),
                )?;
                let task_arguments = &arguments[1..];
                let function_name = format!(
                    "{}({})",
                    spec.public_name(),
                    self.expression_name(
                        arguments
                            .first()
                            .expect("spawn doit avoir une cible après validation de l'arité"),
                    )
                );

                let resolved = self.resolve_type_callable(
                    &callee_type,
                    generic_args,
                    task_arguments,
                    &function_name,
                )?;
                let (_, signature, result_type) = resolved.into_parts();
                let is_async = signature
                    .as_ref()
                    .is_some_and(|signature| signature.is_async);

                if is_async {
                    return Ok(Some(result_type));
                }

                Ok(Some(Type::Generic {
                    name: "Task".into(),
                    arguments: vec![result_type],
                }))
            }

            _ if spec.behavior == builtin_types::NativeCallBehavior::ChannelConstructor => {
                if let Some(capacity) = arguments.first() {
                    let capacity_type = self.check_expression(capacity)?;
                    if !matches!(capacity_type, Type::Int | Type::Dynamic) {
                        return Err(CompileError::WrongArgumentType {
                            function: spec.public_name().into(),
                            index: 0,
                            expected: "int".into(),
                            found: capacity_type.to_string(),
                        });
                    }
                }

                let element_type = match generic_args {
                    [] => Type::Dynamic,
                    [argument] => self.resolve_type(argument),
                    _ => {
                        return Err(CompileError::InvalidGenericArity {
                            name: spec.public_name().into(),
                            expected: 1,
                            found: generic_args.len(),
                        });
                    }
                };

                Ok(Some(Type::Generic {
                    name: "Channel".into(),
                    arguments: vec![element_type],
                }))
            }

            _ if spec.behavior == builtin_types::NativeCallBehavior::RangeConstructor => {
                for (index, argument) in arguments.iter().enumerate() {
                    let argument_type = self.check_expression(argument)?;
                    if !matches!(argument_type, Type::Int | Type::Dynamic) {
                        return Err(CompileError::WrongArgumentType {
                            function: spec.public_name().into(),
                            index,
                            expected: "int".into(),
                            found: argument_type.to_string(),
                        });
                    }
                }

                Ok(Some(Type::Range))
            }

            _ if spec.behavior == builtin_types::NativeCallBehavior::SetConstructor => {
                let mut element: Option<Type> = None;

                for argument in arguments {
                    let argument_type = self.check_expression(argument)?;
                    element = Some(match element {
                        Some(current) => current.merge(&argument_type),
                        None => argument_type,
                    });
                }

                Ok(Some(Type::Set(Box::new(element.unwrap_or(Type::Dynamic)))))
            }

            _ if spec.behavior == builtin_types::NativeCallBehavior::ProcessRun => {
                let program_type = self.check_expression(&arguments[0])?;
                if !matches!(program_type, Type::Str | Type::Dynamic) {
                    return Err(CompileError::WrongArgumentType {
                        function: spec.public_name().into(),
                        index: 0,
                        expected: "str".into(),
                        found: program_type.to_string(),
                    });
                }

                let arguments_type = self.check_expression(&arguments[1])?;
                let string_like = |ty: &Type| matches!(ty, Type::Str | Type::Dynamic);
                let valid_arguments = match &arguments_type {
                    Type::List(element_type) => string_like(element_type),
                    Type::ListDynamic | Type::TupleDynamic | Type::Dynamic => true,
                    Type::Tuple(elements) => elements.iter().all(string_like),
                    _ => false,
                };
                if !valid_arguments {
                    return Err(CompileError::WrongArgumentType {
                        function: spec.public_name().into(),
                        index: 1,
                        expected: "List<str> or tuple of str values".into(),
                        found: arguments_type.to_string(),
                    });
                }

                if let Some(timeout) = arguments.get(2) {
                    let timeout_type = self.check_expression(timeout)?;
                    if !matches!(timeout_type, Type::Int | Type::Dynamic) {
                        return Err(CompileError::WrongArgumentType {
                            function: spec.public_name().into(),
                            index: 2,
                            expected: "int (timeout in milliseconds)".into(),
                            found: timeout_type.to_string(),
                        });
                    }
                }

                Ok(Some(Type::Record(vec![
                    ("stdout".into(), Type::Str),
                    ("stderr".into(), Type::Str),
                    ("code".into(), Type::Int),
                    ("success".into(), Type::Bool),
                ])))
            }

            _ => Ok(None),
        }
    }

    fn resolve_member_type_callable(
        &mut self,
        callable: &Type,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
        member_name: &str,
    ) -> Result<ResolvedCall, CompileError> {
        let resolved =
            self.resolve_type_callable(callable, generic_args, arguments, member_name)?;

        let (target, signature, return_type) = resolved.into_parts();

        match (target, signature) {
            (CallTarget::Callable(_), Some(signature)) => Ok(ResolvedCall::from_method(
                member_name.to_string(),
                signature,
            )),
            (CallTarget::Dynamic, None) => {
                Ok(ResolvedCall::dynamic_method(member_name.to_string()))
            }
            (target, signature) => unreachable!(
                "un appel membre doit produire une cible appelable ou dynamique,
                 jamais {target:?} avec signature {signature:?} et retour {return_type:?}"
            ),
        }
    }

    /// Résout les points d'entrée du runtime derrière l'API publique des
    /// modules standards. Cela conserve les règles intrinsèques de `spawn`,
    /// `sleep`, `select` et le comportement par défaut de `sync.channel()` sans
    /// réexposer ces symboles comme variables globales.
    fn std_namespace_native_spec(
        &self,
        object_type: &Type,
        member_name: &str,
    ) -> Option<&'static builtin_types::NativeSpec> {
        let Type::Module(module_path) = object_type else {
            return None;
        };
        let context = self.context.as_ref()?;
        let module_path = canonicalize_path_with_missing_leaf(Path::new(module_path.as_str()))?;
        let std_root =
            canonicalize_path_with_missing_leaf(context.module_loader.resolver().std_root())?;

        if module_path.parent()? != std_root.as_path() {
            return None;
        }

        let module_name = module_path.file_stem()?.to_str()?;
        let native_name = match (module_name, member_name) {
            ("thread", "spawn") => builtin_types::Intrinsic::Spawn.symbol(),
            ("thread", "sleep") => builtin_types::Intrinsic::Sleep.symbol(),
            ("thread", "select") => builtin_types::Intrinsic::Select.symbol(),
            ("sync", "channel") => "__kastel_sync_channel",
            _ => return None,
        };
        builtin_types::spec(native_name)
    }

    /// Résout un appel membre en conservant la même métadonnée sémantique
    /// minimale que les appels non-membres. La découverte de la méthode
    /// reste spécifique au type, mais la sélection et la validation de sa
    /// signature convergent vers `ResolvedCall`.
    fn check_member_call(
        &mut self,
        object: &Expression,
        member_name: &str,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
    ) -> Result<Option<ResolvedCall>, CompileError> {
        let object_type = self.check_expression(object)?;

        if let Some(spec) = self.std_namespace_native_spec(&object_type, member_name) {
            let spec = spec.clone();
            if let Some(return_type) = self.check_native_call(&spec, generic_args, arguments)? {
                return Ok(Some(ResolvedCall::special(
                    CallTarget::Native(spec),
                    return_type,
                )));
            }
        }

        // Méthodes d'instance puis méthodes statiques partagent le même
        // noyau de résolution d'overload. L'instance reste prioritaire.
        if let Some(class_name) = Self::type_name(&object_type) {
            self.check_member_visibility(&class_name, member_name)?;

            let signatures = self.find_methods_for_type(&object_type, member_name);
            if !signatures.is_empty() {
                let signature = self.resolve_owned_callable(
                    &CallableTarget::Overloaded(signatures),
                    generic_args,
                    arguments,
                    &format!("{class_name}.{member_name}"),
                )?;
                return Ok(Some(ResolvedCall::from_method(
                    member_name.to_string(),
                    signature,
                )));
            }

            let static_signatures = self.find_static_methods(&class_name, member_name);
            if !static_signatures.is_empty() {
                let signature = self.resolve_owned_callable(
                    &CallableTarget::Overloaded(static_signatures),
                    generic_args,
                    arguments,
                    &format!("{class_name}.{member_name}"),
                )?;
                return Ok(Some(ResolvedCall::from_static_method(
                    member_name.to_string(),
                    signature,
                )));
            }
        }

        // Membres des types runtime spécialisés. Tous utilisent maintenant
        // le même résolveur que les fonctions appelables ordinaires.
        if let Some(member_type) = object_type.io_file_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.channel_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.mutex_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.event_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.rwlock_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.condvar_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.option_result_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        if let Some(member_type) = object_type.bytes_member_type(member_name) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        // List, Dict, Tuple, String, Range : méthodes standard.
        if let Some(replacement) = object_type.renamed_member(member_name) {
            return Err(CompileError::RenamedMember {
                name: member_name.to_string(),
                replacement: replacement.to_string(),
            });
        }

        if !matches!(object_type, Type::Set(_) | Type::SetDynamic)
            && let Some(member_type) = object_type.collection_member_type(member_name)
        {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        // Dernier niveau : tout membre qui est réellement appelable (champ
        // fonctionnel, méthode fournie par une contrainte générique, export
        // de module, `to_string()` d'une primitive, ou membre dynamique) est
        // maintenant représenté explicitement comme un appel membre. Le
        // compilateur n'a donc plus besoin de déduire le dispatch à partir de
        // la seule forme AST `Expression::Member`.
        let member_type = self.member_type(&object_type, member_name)?;
        if matches!(
            member_type,
            Type::Function(_) | Type::Overloads(_) | Type::Dynamic
        ) {
            return Ok(Some(self.resolve_member_type_callable(
                &member_type,
                generic_args,
                arguments,
                member_name,
            )?));
        }

        Ok(None)
    }

    /// Signatures de la fonction SURCHARGÉE désignée par `name` (locale ou
    /// globale : la portée la plus proche qui définit `name` l'emporte, comme
    /// pour une variable). `None` si ce n'est pas une fonction surchargée.
    fn overloads_of(&self, name: &str) -> Option<Vec<FunctionType>> {
        for index in (0..self.scopes.len()).rev() {
            if self.scopes[index].contains_key(name) {
                let signatures = if index == 0 {
                    self.function_overloads.get(name)
                } else {
                    self.local_functions[index].get(name)
                };

                return signatures
                    .filter(|signatures| signatures.len() > 1)
                    .map(OverloadSet::to_vec);
            }
        }

        None
    }

    /// `true` si la classe demandée est connue localement.
    /// Les interfaces ne constituent pas une hiérarchie de constructeurs :
    /// elles ne participent donc jamais à la validation de l'arité de `new`.
    fn class_is_known(&self, class_name: &str) -> bool {
        self.classes.contains_key(class_name)
    }

    /// Première déclaration locale de `member`.
    /// Une interface fournit des contrats de méthodes, pas des membres
    /// d'instance ou des champs héritables. Une classe ne possède donc que
    /// ses propres membres.
    fn find_member_declaration(
        &self,
        class_name: &str,
        member: &str,
    ) -> Option<(String, Visibility)> {
        let class = self.classes.get(class_name)?;

        let is_member = class.fields.contains_key(member)
            || class.methods.contains_key(member)
            || (class.static_fields.contains_key(member)
                || class.static_methods.contains_key(member));

        if !is_member {
            return None;
        }

        let visibility = if class.private_members.contains(member) {
            Visibility::Private
        } else if class.protected_members.contains(member) {
            Visibility::Protected
        } else {
            Visibility::Public
        };

        Some((class_name.to_string(), visibility))
    }

    /// Il n'existe plus de sous-classe en Kastel. `protected` ne peut donc
    /// plus être justifié par une relation d'héritage. Tant que le mot-clé
    /// reste accepté par l'AST pour compatibilité, son accès est limité à la
    /// classe qui le déclare, comme une visibilité interne à la classe.
    fn is_same_class(&self, class_name: &str, owner: &str) -> bool {
        class_name == owner
    }

    /// Contrôle de visibilité statique. `private` et l'ancien mot-clé
    /// `protected` restent limités à la classe déclarante tant que ce dernier
    /// est conservé pour compatibilité syntaxique.
    fn check_member_visibility(&self, class_name: &str, member: &str) -> Result<(), CompileError> {
        match self.find_member_declaration(class_name, member) {
            Some((owner, Visibility::Private))
                if self.current_class.as_deref() != Some(owner.as_str()) =>
            {
                Err(CompileError::PrivateMemberAccess {
                    class_name: owner,
                    member: member.to_string(),
                })
            }

            Some((owner, Visibility::Protected))
                if !self
                    .current_class
                    .as_deref()
                    .is_some_and(|current| self.is_same_class(current, &owner)) =>
            {
                Err(CompileError::ProtectedMemberAccess {
                    class_name: owner,
                    member: member.to_string(),
                })
            }

            _ => Ok(()),
        }
    }

    fn type_name(ty: &Type) -> Option<String> {
        match ty {
            Type::Named(name) | Type::Generic { name, .. } => Some(name.clone()),
            _ => None,
        }
    }

    fn type_arguments(ty: &Type) -> Vec<Type> {
        match ty {
            Type::Generic { arguments, .. } => arguments.clone(),
            _ => Vec::new(),
        }
    }

    /// Type déclaré d'un champ de la classe concrète. Les interfaces ne
    /// portent pas d'état et les classes n'héritent plus de champs.
    fn find_field_for_type(&self, object_type: &Type, field: &str) -> Option<Type> {
        let name = Self::type_name(object_type)?;
        let class = self.classes.get(&name)?;

        if class.is_interface {
            return None;
        }

        let substitutions = class
            .generic_params
            .iter()
            .cloned()
            .zip(Self::type_arguments(object_type))
            .collect::<HashMap<_, _>>();

        class
            .fields
            .get(field)
            .map(|ty| Self::substitute_type(ty, &substitutions))
    }

    fn find_methods_for_type(&self, object_type: &Type, method_name: &str) -> Vec<FunctionType> {
        let Some(name) = Self::type_name(object_type) else {
            return Vec::new();
        };

        if let Some(capability) = Capability::from_name(&name) {
            if capability.operator_method_name() == method_name {
                return capability
                    .signature_for_interface(object_type)
                    .into_iter()
                    .collect();
            }
            return Vec::new();
        }

        if let Some(builtin) = Self::builtin_iterator_interface_requirements(object_type) {
            return builtin
                .into_iter()
                .filter(|(name, _)| name == method_name)
                .map(|(_, signature)| signature)
                .collect();
        }

        let Some(class) = self.classes.get(&name) else {
            return Vec::new();
        };

        let substitutions = class
            .generic_params
            .iter()
            .cloned()
            .zip(Self::type_arguments(object_type))
            .collect::<HashMap<_, _>>();

        let mut result = class
            .methods
            .get(method_name)
            .map(|overloads| {
                overloads
                    .iter()
                    .map(|signature| Self::substitute_function_signature(signature, &substitutions))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        // Une interface expose ses propres méthodes et celles de ses
        // interfaces parentes. Une classe concrète, elle, ne récupère rien
        // de ses interfaces au niveau de l'implémentation runtime.
        if class.is_interface {
            let mut pending = class
                .interface_types
                .iter()
                .map(|base| Self::substitute_type(base, &substitutions))
                .collect::<Vec<_>>();
            let mut visited = HashSet::new();

            while let Some(parent) = pending.pop() {
                let key = parent.to_string();
                if !visited.insert(key) {
                    continue;
                }

                if let Some(parent_name) = Self::type_name(&parent) {
                    if let Some(capability) = Capability::from_name(&parent_name) {
                        if capability.operator_method_name() == method_name
                            && let Some(signature) = capability.signature_for_interface(&parent)
                        {
                            result.push(signature);
                        }
                        continue;
                    }

                    if let Some(parent_info) = self.classes.get(&parent_name) {
                        let parent_substitutions = parent_info
                            .generic_params
                            .iter()
                            .cloned()
                            .zip(Self::type_arguments(&parent))
                            .collect::<HashMap<_, _>>();

                        if let Some(overloads) = parent_info.methods.get(method_name) {
                            result.extend(overloads.iter().map(|signature| {
                                Self::substitute_function_signature(
                                    signature,
                                    &parent_substitutions,
                                )
                            }));
                        }

                        pending.extend(
                            parent_info
                                .interface_types
                                .iter()
                                .map(|base| Self::substitute_type(base, &parent_substitutions)),
                        );
                    }
                }
            }
        }

        result.sort_by_key(|signature| signature.params.len());
        result.dedup_by(|left, right| {
            left.params.len() == right.params.len()
                && left.params == right.params
                && left.return_type == right.return_type
        });

        result
    }

    fn find_methods(&self, class_name: &str, method_name: &str) -> Vec<FunctionType> {
        self.find_methods_for_type(&Type::Named(class_name.to_string()), method_name)
    }

    /// Méthodes STATIQUES de `class_name` nommées `method_name`
    /// (`NomClasse.membre(...)`). Contrairement à `find_methods_for_type`,
    /// ne remonte PAS la hiérarchie : le statique n'est pas hérité.
    fn find_static_methods(&self, class_name: &str, method_name: &str) -> Vec<FunctionType> {
        self.classes
            .get(class_name)
            .and_then(|class| class.static_methods.get(method_name))
            .map(OverloadSet::to_vec)
            .unwrap_or_default()
    }

    /// Champ STATIQUE de `class_name` nommé `field`. Comme
    /// `find_static_methods`, pas de remontée de hiérarchie.
    fn find_static_field(&self, class_name: &str, field: &str) -> Option<Type> {
        self.classes
            .get(class_name)
            .and_then(|class| class.static_fields.get(field))
            .cloned()
    }

    fn substitute_self_in_function(signature: &FunctionType, concrete: &Type) -> FunctionType {
        FunctionType {
            generic_params: signature.generic_params.clone(),
            is_async: signature.is_async,
            generic_constraints: signature
                .generic_constraints
                .iter()
                .map(|(parameter, constraints)| {
                    (
                        parameter.clone(),
                        constraints
                            .iter()
                            .map(|constraint| match constraint {
                                GenericConstraint::Interface(interface) => {
                                    GenericConstraint::Interface(Box::new(
                                        Self::substitute_self_type(interface, concrete),
                                    ))
                                }
                            })
                            .collect(),
                    )
                })
                .collect(),
            params: signature
                .params
                .iter()
                .map(|param| Self::substitute_self_type(param, concrete))
                .collect(),
            return_type: Box::new(Self::substitute_self_type(&signature.return_type, concrete)),
        }
    }

    fn substitute_self_type(ty: &Type, concrete: &Type) -> Type {
        match ty {
            Type::SelfType => concrete.clone(),
            Type::List(element) => {
                Type::List(Box::new(Self::substitute_self_type(element, concrete)))
            }
            Type::Dict(key, value) => Type::Dict(
                Box::new(Self::substitute_self_type(key, concrete)),
                Box::new(Self::substitute_self_type(value, concrete)),
            ),
            Type::Tuple(elements) => Type::Tuple(
                elements
                    .iter()
                    .map(|element| Self::substitute_self_type(element, concrete))
                    .collect(),
            ),
            Type::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|(name, field)| {
                        (name.clone(), Self::substitute_self_type(field, concrete))
                    })
                    .collect(),
            ),
            Type::Union(members) => Type::union_of(
                members
                    .iter()
                    .map(|member| Self::substitute_self_type(member, concrete))
                    .collect(),
            ),
            Type::Function(function) => Type::Function(FunctionType {
                generic_params: function.generic_params.clone(),
                is_async: function.is_async,
                generic_constraints: function
                    .generic_constraints
                    .iter()
                    .map(|(parameter, constraints)| {
                        (
                            parameter.clone(),
                            constraints
                                .iter()
                                .map(|constraint| match constraint {
                                    GenericConstraint::Interface(interface) => {
                                        GenericConstraint::Interface(Box::new(
                                            Self::substitute_self_type(interface, concrete),
                                        ))
                                    }
                                })
                                .collect(),
                        )
                    })
                    .collect(),
                params: function
                    .params
                    .iter()
                    .map(|param| Self::substitute_self_type(param, concrete))
                    .collect(),
                return_type: Box::new(Self::substitute_self_type(&function.return_type, concrete)),
            }),
            Type::Generic { name, arguments } => Type::Generic {
                name: name.clone(),
                arguments: arguments
                    .iter()
                    .map(|argument| Self::substitute_self_type(argument, concrete))
                    .collect(),
            },
            other => other.clone(),
        }
    }

    fn substitute_generic_constraint(
        constraint: &GenericConstraint,
        substitutions: &HashMap<String, Type>,
    ) -> GenericConstraint {
        match constraint {
            GenericConstraint::Interface(interface) => GenericConstraint::Interface(Box::new(
                Self::substitute_type(interface, substitutions),
            )),
        }
    }

    fn substitute_function_signature(
        signature: &FunctionType,
        substitutions: &HashMap<String, Type>,
    ) -> FunctionType {
        FunctionType {
            generic_params: signature.generic_params.clone(),
            is_async: signature.is_async,
            generic_constraints: signature
                .generic_constraints
                .iter()
                .map(|(parameter, constraints)| {
                    (
                        parameter.clone(),
                        constraints
                            .iter()
                            .map(|constraint| {
                                Self::substitute_generic_constraint(constraint, substitutions)
                            })
                            .collect(),
                    )
                })
                .collect(),
            params: signature
                .params
                .iter()
                .map(|param| Self::substitute_type(param, substitutions))
                .collect(),
            return_type: Box::new(Self::substitute_type(&signature.return_type, substitutions)),
        }
    }

    fn infer_generic_bindings(
        expected: &Type,
        actual: &Type,
        bindings: &mut HashMap<String, Type>,
        generic_params: &[String],
    ) -> bool {
        match expected {
            Type::TypeParam(name) if generic_params.iter().any(|parameter| parameter == name) => {
                if let Some(previous) = bindings.get(name) {
                    previous == actual || previous.is_dynamic() || actual.is_dynamic()
                } else {
                    // Avec le typage gradué de Kastel, un argument Dynamic
                    // reste un cas d'inférence valide : le résultat est
                    // alors Dynamic plutôt qu'une erreur d'inférence.
                    bindings.insert(
                        name.clone(),
                        if actual.is_dynamic() {
                            Type::Dynamic
                        } else {
                            actual.clone()
                        },
                    );
                    true
                }
            }
            Type::List(expected) => {
                matches!(actual, Type::List(actual) if Self::infer_generic_bindings(expected, actual, bindings, generic_params))
            }
            Type::Dict(expected_key, expected_value) => {
                matches!(actual, Type::Dict(actual_key, actual_value) if Self::infer_generic_bindings(expected_key, actual_key, bindings, generic_params) && Self::infer_generic_bindings(expected_value, actual_value, bindings, generic_params))
            }
            Type::Set(expected) => {
                matches!(actual, Type::Set(actual) if Self::infer_generic_bindings(expected, actual, bindings, generic_params))
            }
            Type::Tuple(expected) => {
                matches!(actual, Type::Tuple(actual) if expected.len() == actual.len() && expected.iter().zip(actual).all(|(expected, actual)| Self::infer_generic_bindings(expected, actual, bindings, generic_params)))
            }
            Type::Record(expected) => {
                let Type::Record(actual) = actual else {
                    return false;
                };

                expected.iter().all(|(expected_name, expected_type)| {
                    actual
                        .iter()
                        .find(|(actual_name, _)| actual_name == expected_name)
                        .is_some_and(|(_, actual_type)| {
                            Self::infer_generic_bindings(
                                expected_type,
                                actual_type,
                                bindings,
                                generic_params,
                            )
                        })
                })
            }
            Type::Union(expected_members) => {
                // Une union peut contenir une branche générique (`T | None`).
                // Il faut tester chaque branche indépendamment : une branche
                // non générique peut réussir sans produire de binding, alors
                // qu'une branche `T` apporte l'information utile.
                //
                // On choisit la branche qui produit le plus de bindings
                // nouveaux. Si plusieurs branches produisent exactement le
                // même résultat mais des substitutions différentes,
                // l'inférence est ambiguë et doit échouer plutôt que choisir
                // arbitrairement un type.
                let mut candidates = Vec::new();

                for expected_member in expected_members {
                    let mut candidate = bindings.clone();
                    if Self::infer_generic_bindings(
                        expected_member,
                        actual,
                        &mut candidate,
                        generic_params,
                    ) {
                        let exact_match = expected_member == actual;
                        let new_bindings = candidate
                            .iter()
                            .filter(|(name, value)| bindings.get(name.as_str()) != Some(*value))
                            .count();
                        candidates.push((exact_match, new_bindings, candidate));
                    }
                }

                let Some(max_exact_match) = candidates
                    .iter()
                    .map(|(exact_match, _, _)| *exact_match)
                    .max()
                else {
                    return false;
                };

                let Some(max_bindings) = candidates
                    .iter()
                    .filter(|(exact_match, _, _)| *exact_match == max_exact_match)
                    .map(|(_, count, _)| *count)
                    .max()
                else {
                    return false;
                };

                let best = candidates
                    .into_iter()
                    .filter(|(exact_match, count, _)| {
                        *exact_match == max_exact_match && *count == max_bindings
                    })
                    .map(|(_, _, candidate)| candidate)
                    .collect::<Vec<_>>();

                let first = &best[0];
                if best.iter().skip(1).any(|candidate| candidate != first) {
                    return false;
                }

                *bindings = first.clone();
                true
            }
            Type::Generic {
                name: expected_name,
                arguments: expected_arguments,
            } => match actual {
                Type::Generic {
                    name: actual_name,
                    arguments: actual_arguments,
                } if expected_name == actual_name
                    && expected_arguments.len() == actual_arguments.len() =>
                {
                    expected_arguments
                        .iter()
                        .zip(actual_arguments)
                        .all(|(expected, actual)| {
                            Self::infer_generic_bindings(expected, actual, bindings, generic_params)
                        })
                }
                _ => false,
            },

            // Pour un callback générique, l'entrée est contrainte par le
            // protocole (`map` attend un `func(T) -> U`), tandis que `U` est
            // déduit du type de retour du callback. Les paramètres du callback
            // sont validés ensuite par `are_assignable()`.
            Type::Function(expected) => match actual {
                Type::Function(actual) if expected.params.len() == actual.params.len() => {
                    Self::infer_generic_bindings(
                        &expected.return_type,
                        &actual.return_type,
                        bindings,
                        generic_params,
                    )
                }
                _ => false,
            },

            _ => true,
        }
    }

    fn check_function_expression_with_expected(
        &mut self,
        params: &[String],
        body: &[Statement],
        expected: &FunctionType,
    ) -> Result<Type, CompileError> {
        if params.len() != expected.params.len() {
            return Err(CompileError::WrongArgumentCount {
                expected: expected.params.len() as i32,
                found: params.len(),
            });
        }

        let previous_return = self.current_return_type.take();
        let previous_returns = std::mem::take(&mut self.return_types);

        self.push_scope();

        let result = (|| {
            for (parameter, parameter_type) in params.iter().zip(&expected.params) {
                self.declare(
                    parameter,
                    Binding {
                        ty: parameter_type.clone(),
                        _mutable: true,
                        native: false,
                    },
                )?;
            }

            self.current_return_type = None;
            self.check_statements(body)?;

            Ok::<Type, CompileError>(self.infer_return_type())
        })();

        self.pop_scope();
        self.current_return_type = previous_return;
        self.return_types = previous_returns;

        let return_type = result?;

        Ok(Type::Function(FunctionType {
            generic_params: expected.generic_params.clone(),
            is_async: false,
            generic_constraints: expected.generic_constraints.clone(),
            params: expected.params.clone(),
            return_type: Box::new(return_type),
        }))
    }

    fn instantiate_call_signature(
        &mut self,
        signature: &FunctionType,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
        function_name: &str,
    ) -> Result<FunctionType, CompileError> {
        if signature.params.len() != arguments.len() {
            return Err(CompileError::WrongArgumentCount {
                expected: signature.params.len() as i32,
                found: arguments.len(),
            });
        }

        let mut substitutions = HashMap::new();

        if !generic_args.is_empty() {
            if generic_args.len() != signature.generic_params.len() {
                return Err(CompileError::InvalidGenericArity {
                    name: function_name.to_string(),
                    expected: signature.generic_params.len(),
                    found: generic_args.len(),
                });
            }

            for (parameter, argument) in signature.generic_params.iter().zip(generic_args.iter()) {
                substitutions.insert(parameter.clone(), self.resolve_type(argument));
            }
        } else if signature.generic_params.is_empty() && !generic_args.is_empty() {
            return Err(CompileError::InvalidGenericArity {
                name: function_name.to_string(),
                expected: 0,
                found: generic_args.len(),
            });
        }

        // Les callbacks sont volontairement différés jusqu'à ce que les
        // arguments ordinaires aient pu déterminer les paramètres génériques
        // d'entrée. Sans cela, un paramètre `T` reste abstrait dans le corps
        // d'un callback et empêche par exemple `value.to_string()` alors que
        // le premier argument fixe déjà `T = int`.
        let mut actual_types = vec![None; arguments.len()];

        for (index, (argument, expected)) in arguments.iter().zip(&signature.params).enumerate() {
            if matches!(
                (argument, expected),
                (Expression::Function { .. }, Type::Function(_))
            ) {
                continue;
            }

            let actual = self.check_expression(argument)?;

            if generic_args.is_empty() && !signature.generic_params.is_empty() {
                Self::infer_generic_bindings(
                    expected,
                    &actual,
                    &mut substitutions,
                    &signature.generic_params,
                );
            }

            actual_types[index] = Some(actual);
        }

        // Maintenant que les arguments non-callback ont produit leurs
        // substitutions, chaque callback reçoit sa signature concrète.
        for (index, (argument, expected)) in arguments.iter().zip(&signature.params).enumerate() {
            let Expression::Function { params, body } = argument else {
                continue;
            };
            let Type::Function(expected_function) = expected else {
                let actual = self.check_expression(argument)?;
                actual_types[index] = Some(actual);
                continue;
            };

            let contextual_signature =
                Self::substitute_function_signature(expected_function, &substitutions);
            let actual =
                self.check_function_expression_with_expected(params, body, &contextual_signature)?;

            if generic_args.is_empty() && !signature.generic_params.is_empty() {
                Self::infer_generic_bindings(
                    expected,
                    &actual,
                    &mut substitutions,
                    &signature.generic_params,
                );
            }

            actual_types[index] = Some(actual);
        }

        if !signature.generic_params.is_empty() && generic_args.is_empty() {
            for parameter in &signature.generic_params {
                if !substitutions.contains_key(parameter) {
                    return Err(CompileError::CannotInferGenericType {
                        parameter: parameter.clone(),
                        function: function_name.to_string(),
                    });
                }
            }
        }

        let Some(actual_types) = actual_types.into_iter().collect::<Option<Vec<_>>>() else {
            unreachable!("tous les arguments doivent être vérifiés avant l'instanciation");
        };

        self.validate_generic_constraints(signature, &substitutions, function_name)?;

        let instantiated = Self::substitute_function_signature(signature, &substitutions);

        for (index, (actual, expected)) in actual_types.iter().zip(&instantiated.params).enumerate()
        {
            if !self.are_assignable(actual, expected) {
                return Err(CompileError::WrongArgumentType {
                    function: function_name.to_string(),
                    index: index + 1,
                    expected: expected.to_string(),
                    found: actual.to_string(),
                });
            }
        }

        Ok(instantiated)
    }

    fn resolve_selected_callable(
        &mut self,
        callable: Callable<'_>,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
        function_name: &str,
    ) -> Result<FunctionType, CompileError> {
        let signature =
            callable
                .select(arguments.len())
                .map_err(|error| CompileError::WrongArgumentCount {
                    expected: error.expected,
                    found: error.found,
                })?;

        self.instantiate_call_signature(signature, generic_args, arguments, function_name)
    }

    fn resolve_owned_callable(
        &mut self,
        callable: &CallableTarget,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
        function_name: &str,
    ) -> Result<FunctionType, CompileError> {
        let signature =
            callable
                .select(arguments.len())
                .map_err(|error| CompileError::WrongArgumentCount {
                    expected: error.expected,
                    found: error.found,
                })?;

        self.instantiate_call_signature(signature, generic_args, arguments, function_name)
    }

    fn resolve_type_callable(
        &mut self,
        callable: &Type,
        generic_args: &[TypeExpr],
        arguments: &[Expression],
        function_name: &str,
    ) -> Result<ResolvedCall, CompileError> {
        match callable {
            Type::Function(signature) => {
                let selected = self.resolve_selected_callable(
                    Callable::One(signature),
                    generic_args,
                    arguments,
                    function_name,
                )?;
                Ok(ResolvedCall::from_callable(
                    CallableTarget::One(selected.clone()),
                    selected,
                ))
            }
            Type::Overloads(signatures) => {
                let callable = CallableTarget::Overloaded(signatures.clone());
                let selected =
                    self.resolve_owned_callable(&callable, generic_args, arguments, function_name)?;
                Ok(ResolvedCall::from_callable(callable, selected))
            }
            Type::Dynamic => {
                for argument in arguments {
                    self.check_expression(argument)?;
                }
                Ok(ResolvedCall::dynamic())
            }
            other => Err(CompileError::NotCallable {
                found: other.to_string(),
            }),
        }
    }

    fn infer_class_arguments_from_constructor(
        &mut self,
        class_name: &str,
        arguments: &[Expression],
        class_generic_names: &[String],
    ) -> Result<Option<Vec<Type>>, CompileError> {
        let signatures = self.find_methods(class_name, CONSTRUCTOR_NAME);
        let Some(signature) = Callable::Overloaded(&signatures)
            .select(arguments.len())
            .ok()
        else {
            return Ok(None);
        };

        let actual_types = arguments
            .iter()
            .map(|argument| self.check_expression(argument))
            .collect::<Result<Vec<_>, _>>()?;
        let mut bindings = HashMap::new();

        for (expected, actual) in signature.params.iter().zip(actual_types) {
            Self::infer_generic_bindings(expected, &actual, &mut bindings, class_generic_names);
        }

        if class_generic_names
            .iter()
            .all(|parameter| bindings.contains_key(parameter))
        {
            Ok(Some(
                class_generic_names
                    .iter()
                    .map(|parameter| bindings.get(parameter).cloned().unwrap_or(Type::Dynamic))
                    .collect(),
            ))
        } else {
            Ok(None)
        }
    }

    fn check_pattern(
        &self,
        pattern: &Pattern,
        matched_type: &Type,
    ) -> Result<HashMap<String, Type>, CompileError> {
        match pattern {
            Pattern::Wildcard => Ok(HashMap::new()),

            Pattern::Binding(name) => {
                let mut bindings = HashMap::new();
                bindings.insert(name.clone(), matched_type.clone());
                Ok(bindings)
            }

            Pattern::Literal(literal) => {
                let literal_type = Self::pattern_literal_type(literal);
                self.ensure_assignable(&literal_type, matched_type)?;
                Ok(HashMap::new())
            }

            Pattern::Or(patterns) => {
                if patterns.is_empty() {
                    return Err(CompileError::InvalidPattern(
                        "un pattern OR ne peut pas être vide".to_string(),
                    ));
                }

                let mut expected_bindings: Option<HashMap<String, Type>> = None;

                for alternative in patterns {
                    let bindings = self.check_pattern(alternative, matched_type)?;

                    if let Some(expected) = &expected_bindings {
                        if expected.keys().collect::<HashSet<_>>()
                            != bindings.keys().collect::<HashSet<_>>()
                        {
                            return Err(CompileError::InvalidPattern(
                                "toutes les alternatives d'un pattern `|` doivent définir les mêmes variables".to_string(),
                            ));
                        }

                        for (name, expected_type) in expected {
                            let actual_type = bindings
                                .get(name)
                                .expect("binding vérifié par l'ensemble des noms");
                            if expected_type != actual_type {
                                return Err(CompileError::InvalidPattern(format!(
                                    "la variable '{name}' n'a pas le même type dans toutes les alternatives du `|`"
                                )));
                            }
                        }
                    } else {
                        expected_bindings = Some(bindings);
                    }
                }

                Ok(expected_bindings.unwrap_or_default())
            }

            Pattern::Range {
                start,
                end,
                inclusive,
            } => {
                let start_literal = match start.as_ref() {
                    Pattern::Literal(literal) => literal,
                    _ => {
                        return Err(CompileError::InvalidPattern(
                            "le début d'un range doit être un littéral".to_string(),
                        ));
                    }
                };

                let end_literal = match end.as_ref() {
                    Pattern::Literal(literal) => literal,
                    _ => {
                        return Err(CompileError::InvalidPattern(
                            "la fin d'un range doit être un littéral".to_string(),
                        ));
                    }
                };

                let start_type = Self::pattern_literal_type(start_literal);
                let end_type = Self::pattern_literal_type(end_literal);

                if !matches!(start_type, Type::Int | Type::Float)
                    || !matches!(end_type, Type::Int | Type::Float)
                {
                    return Err(CompileError::InvalidPattern(
                        "un range ne peut utiliser que des littéraux numériques".to_string(),
                    ));
                }

                self.ensure_assignable(&start_type, matched_type)?;
                self.ensure_assignable(&end_type, matched_type)?;

                if let Some(order) = Self::compare_numeric_literals(start_literal, end_literal)
                    && (order > 0 || (!*inclusive && order == 0))
                {
                    return Err(CompileError::InvalidPattern(
                        "le range est vide ou inversé".to_string(),
                    ));
                }

                Ok(HashMap::new())
            }

            Pattern::List(patterns) | Pattern::ListRest(patterns) => {
                let element_type = self.pattern_list_element_type(matched_type)?;
                let mut bindings = HashMap::new();

                for child in patterns {
                    Self::merge_pattern_bindings(
                        &mut bindings,
                        self.check_pattern(child, &element_type)?,
                    )?;
                }

                Ok(bindings)
            }

            Pattern::Tuple(patterns) => {
                let element_types =
                    self.pattern_tuple_element_types(matched_type, patterns.len())?;
                let mut bindings = HashMap::new();

                for (pattern, element_type) in patterns.iter().zip(element_types.iter()) {
                    Self::merge_pattern_bindings(
                        &mut bindings,
                        self.check_pattern(pattern, element_type)?,
                    )?;
                }

                Ok(bindings)
            }

            Pattern::OptionSome(inner) => {
                let inner_type =
                    self.pattern_generic_constructor_argument(matched_type, "Option", 0)?;
                self.check_pattern(inner, &inner_type)
            }

            Pattern::ResultOk(inner) => {
                let inner_type =
                    self.pattern_generic_constructor_argument(matched_type, "Result", 0)?;
                self.check_pattern(inner, &inner_type)
            }

            Pattern::ResultErr(inner) => {
                let inner_type =
                    self.pattern_generic_constructor_argument(matched_type, "Result", 1)?;
                self.check_pattern(inner, &inner_type)
            }

            Pattern::EnumVariant {
                enum_name,
                variant_name,
            } => {
                let canonical_name = self.canonical_class_name(enum_name);
                let Some(class) = self.classes.get(&canonical_name) else {
                    return Err(CompileError::InvalidPattern(format!(
                        "enum '{enum_name}' introuvable"
                    )));
                };

                if !class.enum_variants.contains(variant_name) {
                    return Err(CompileError::InvalidPattern(format!(
                        "'{enum_name}.{variant_name}' n'est pas un variant d'enum valide"
                    )));
                }

                if !self.pattern_type_matches_name(matched_type, &canonical_name) {
                    return Err(CompileError::InvalidPattern(format!(
                        "le pattern '{enum_name}.{variant_name}' ne correspond pas au type '{matched_type}'"
                    )));
                }

                Ok(HashMap::new())
            }
        }
    }

    fn pattern_literal_type(literal: &Literal) -> Type {
        match literal {
            Literal::Integer(_) => Type::Int,
            Literal::Float(_) => Type::Float,
            Literal::String(_) => Type::Str,
            Literal::Bool(_) => Type::Bool,
            Literal::None => Type::None,
        }
    }

    fn compare_numeric_literals(start: &Literal, end: &Literal) -> Option<i8> {
        let value = |literal: &Literal| -> Option<f64> {
            match literal {
                Literal::Integer(value) => Some(*value as f64),
                Literal::Float(value) => Some(*value),
                _ => None,
            }
        };

        let start = value(start)?;
        let end = value(end)?;

        Some(if start < end {
            -1
        } else if start > end {
            1
        } else {
            0
        })
    }

    fn ensure_irrefutable_for_pattern(&self, pattern: &Pattern) -> Result<(), CompileError> {
        match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => Ok(()),

            Pattern::Tuple(patterns) | Pattern::List(patterns) | Pattern::ListRest(patterns) => {
                for pattern in patterns {
                    self.ensure_irrefutable_for_pattern(pattern)?;
                }
                Ok(())
            }

            Pattern::Or(_)
            | Pattern::Literal(_)
            | Pattern::Range { .. }
            | Pattern::OptionSome(_)
            | Pattern::ResultOk(_)
            | Pattern::ResultErr(_)
            | Pattern::EnumVariant { .. } => Err(CompileError::InvalidPattern(
                "un pattern de for doit être irrefutable : utilisez une liaison, '_' ou un tuple/liste de patterns irrefutables".to_string(),
            )),
        }
    }

    fn merge_pattern_bindings(
        target: &mut HashMap<String, Type>,
        additions: HashMap<String, Type>,
    ) -> Result<(), CompileError> {
        for (name, ty) in additions {
            if target.contains_key(&name) {
                return Err(CompileError::InvalidPattern(format!(
                    "la variable '{name}' est liée plusieurs fois dans le même pattern"
                )));
            }
            target.insert(name, ty);
        }
        Ok(())
    }

    fn pattern_list_element_type(&self, matched_type: &Type) -> Result<Type, CompileError> {
        match matched_type {
            Type::List(element) => Ok((**element).clone()),
            Type::ListDynamic | Type::Dynamic | Type::Union(_) => Ok(matched_type.element_type()),
            _ => Err(CompileError::InvalidPattern(format!(
                "un pattern de liste ne peut pas être appliqué au type '{matched_type}'"
            ))),
        }
    }

    fn pattern_tuple_element_types(
        &self,
        matched_type: &Type,
        count: usize,
    ) -> Result<Vec<Type>, CompileError> {
        match matched_type {
            Type::Tuple(elements) => {
                if elements.len() != count {
                    return Err(CompileError::InvalidPattern(format!(
                        "le tuple contient {} élément(s), mais le pattern en attend {count}",
                        elements.len()
                    )));
                }
                Ok(elements.clone())
            }
            Type::TupleDynamic | Type::Dynamic | Type::Union(_) => Ok(vec![Type::Dynamic; count]),
            _ => Err(CompileError::InvalidPattern(format!(
                "un pattern de tuple ne peut pas être appliqué au type '{matched_type}'"
            ))),
        }
    }

    fn pattern_generic_constructor_argument(
        &self,
        matched_type: &Type,
        constructor: &str,
        index: usize,
    ) -> Result<Type, CompileError> {
        match matched_type {
            Type::Generic { name, arguments }
                if name.eq_ignore_ascii_case(constructor) && arguments.len() > index =>
            {
                Ok(arguments[index].clone())
            }

            Type::Named(name) if name.eq_ignore_ascii_case(constructor) => Ok(Type::Dynamic),

            Type::Union(members) => {
                let mut result: Option<Type> = None;
                for member in members {
                    if let Ok(argument) =
                        self.pattern_generic_constructor_argument(member, constructor, index)
                    {
                        result = Some(match result {
                            None => argument,
                            Some(current) => current.merge(&argument),
                        });
                    }
                }

                result.ok_or_else(|| {
                    CompileError::InvalidPattern(format!(
                        "le pattern '{constructor}' ne correspond pas au type '{matched_type}'"
                    ))
                })
            }

            Type::Dynamic => Ok(Type::Dynamic),

            _ => Err(CompileError::InvalidPattern(format!(
                "le pattern '{constructor}' ne correspond pas au type '{matched_type}'"
            ))),
        }
    }

    fn pattern_type_matches_name(&self, matched_type: &Type, name: &str) -> bool {
        match matched_type {
            Type::Named(current) | Type::Generic { name: current, .. } => current == name,
            Type::Union(members) => members
                .iter()
                .any(|member| self.pattern_type_matches_name(member, name)),
            Type::Dynamic => true,
            _ => false,
        }
    }

    fn check_match_exhaustiveness(
        &self,
        matched_type: &Type,
        arms: &[MatchArm],
    ) -> Result<(), CompileError> {
        if !self.is_closed_match_type(matched_type) {
            return Ok(());
        }

        let patterns = arms
            .iter()
            .filter(|arm| arm.guard.is_none())
            .map(|arm| &arm.pattern)
            .collect::<Vec<_>>();

        if self.type_covered_by_patterns(matched_type, &patterns) {
            return Ok(());
        }

        let missing = self.missing_match_cases(matched_type, &patterns).join(", ");

        Err(CompileError::NonExhaustiveMatch {
            matched_type: matched_type.to_string(),
            missing,
        })
    }

    fn is_closed_match_type(&self, ty: &Type) -> bool {
        match ty {
            Type::Bool | Type::None => true,
            Type::Generic { name, .. } if name.eq_ignore_ascii_case("Option") => true,
            Type::Generic { name, .. } if name.eq_ignore_ascii_case("Result") => true,
            Type::Named(name) if name.eq_ignore_ascii_case("Option") => true,
            Type::Named(name) if name.eq_ignore_ascii_case("Result") => true,
            Type::Named(name) | Type::Generic { name, .. } => self
                .classes
                .get(name)
                .is_some_and(|class| !class.enum_variants.is_empty()),
            Type::Union(members) => members
                .iter()
                .all(|member| self.is_closed_match_type(member)),
            _ => false,
        }
    }

    fn type_covered_by_patterns(&self, ty: &Type, patterns: &[&Pattern]) -> bool {
        if patterns
            .iter()
            .any(|pattern| matches!(pattern, Pattern::Wildcard | Pattern::Binding(_)))
        {
            return true;
        }

        match ty {
            Type::Bool => {
                self.bool_case_covered(patterns, true) && self.bool_case_covered(patterns, false)
            }
            Type::None => patterns
                .iter()
                .any(|pattern| Self::none_pattern_covered(pattern)),

            Type::Generic { name, arguments } if name.eq_ignore_ascii_case("Option") => {
                let inner = arguments.first().cloned().unwrap_or(Type::Dynamic);
                let mut some_patterns = Vec::new();
                let mut none_covered = false;
                for pattern in patterns {
                    self.collect_option_cases(pattern, &mut some_patterns, &mut none_covered);
                }
                none_covered
                    && self
                        .type_covered_by_patterns(&inner, &some_patterns.iter().collect::<Vec<_>>())
            }

            Type::Named(name) if name.eq_ignore_ascii_case("Option") => {
                let mut some_patterns = Vec::new();
                let mut none_covered = false;
                for pattern in patterns {
                    self.collect_option_cases(pattern, &mut some_patterns, &mut none_covered);
                }
                none_covered
                    && !some_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &Type::Dynamic,
                        &some_patterns.iter().collect::<Vec<_>>(),
                    )
            }

            Type::Generic { name, arguments } if name.eq_ignore_ascii_case("Result") => {
                let ok_type = arguments.first().cloned().unwrap_or(Type::Dynamic);
                let err_type = arguments.get(1).cloned().unwrap_or(Type::Dynamic);
                let mut ok_patterns = Vec::new();
                let mut err_patterns = Vec::new();
                for pattern in patterns {
                    self.collect_result_cases(pattern, &mut ok_patterns, &mut err_patterns);
                }
                !ok_patterns.is_empty()
                    && !err_patterns.is_empty()
                    && self
                        .type_covered_by_patterns(&ok_type, &ok_patterns.iter().collect::<Vec<_>>())
                    && self.type_covered_by_patterns(
                        &err_type,
                        &err_patterns.iter().collect::<Vec<_>>(),
                    )
            }

            Type::Named(name) if name.eq_ignore_ascii_case("Result") => {
                let mut ok_patterns = Vec::new();
                let mut err_patterns = Vec::new();
                for pattern in patterns {
                    self.collect_result_cases(pattern, &mut ok_patterns, &mut err_patterns);
                }
                !ok_patterns.is_empty()
                    && !err_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &Type::Dynamic,
                        &ok_patterns.iter().collect::<Vec<_>>(),
                    )
                    && self.type_covered_by_patterns(
                        &Type::Dynamic,
                        &err_patterns.iter().collect::<Vec<_>>(),
                    )
            }

            Type::Named(name) | Type::Generic { name, .. } => {
                let Some(class) = self.classes.get(name) else {
                    return false;
                };
                if class.enum_variants.is_empty() {
                    return false;
                }

                class
                    .enum_variants
                    .iter()
                    .all(|variant| self.enum_variant_covered(patterns, name, variant))
            }

            Type::Union(members) => members
                .iter()
                .all(|member| self.type_covered_by_patterns(member, patterns)),

            _ => false,
        }
    }

    fn bool_case_covered(&self, patterns: &[&Pattern], value: bool) -> bool {
        patterns.iter().any(|pattern| match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => true,
            Pattern::Literal(Literal::Bool(actual)) => *actual == value,
            Pattern::Or(alternatives) => alternatives.iter().any(|alternative| {
                self.bool_case_covered(std::slice::from_ref(&alternative), value)
            }),
            _ => false,
        })
    }

    fn none_pattern_covered(pattern: &Pattern) -> bool {
        match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => true,
            Pattern::Literal(Literal::None) => true,
            Pattern::Or(alternatives) => alternatives.iter().any(Self::none_pattern_covered),
            _ => false,
        }
    }

    fn catch_all_pattern(pattern: &Pattern) -> bool {
        match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => true,
            Pattern::Or(alternatives) => alternatives.iter().any(Self::catch_all_pattern),
            _ => false,
        }
    }

    fn collect_option_cases(
        &self,
        pattern: &Pattern,
        some_patterns: &mut Vec<Pattern>,
        none_covered: &mut bool,
    ) {
        match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => {
                some_patterns.push(Pattern::Wildcard);
                *none_covered = true;
            }
            Pattern::OptionSome(inner) => some_patterns.push((**inner).clone()),
            Pattern::Literal(Literal::None) => *none_covered = true,
            Pattern::Or(alternatives) => {
                for alternative in alternatives {
                    self.collect_option_cases(alternative, some_patterns, none_covered);
                }
            }
            _ => {}
        }
    }

    fn collect_result_cases(
        &self,
        pattern: &Pattern,
        ok_patterns: &mut Vec<Pattern>,
        err_patterns: &mut Vec<Pattern>,
    ) {
        match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => {
                ok_patterns.push(Pattern::Wildcard);
                err_patterns.push(Pattern::Wildcard);
            }
            Pattern::ResultOk(inner) => ok_patterns.push((**inner).clone()),
            Pattern::ResultErr(inner) => err_patterns.push((**inner).clone()),
            Pattern::Or(alternatives) => {
                for alternative in alternatives {
                    self.collect_result_cases(alternative, ok_patterns, err_patterns);
                }
            }
            _ => {}
        }
    }

    fn enum_variant_covered(
        &self,
        patterns: &[&Pattern],
        enum_name: &str,
        variant_name: &str,
    ) -> bool {
        patterns.iter().any(|pattern| match pattern {
            Pattern::Wildcard | Pattern::Binding(_) => true,
            Pattern::EnumVariant {
                enum_name: current_enum,
                variant_name: current_variant,
            } => current_enum == enum_name && current_variant == variant_name,
            Pattern::Or(alternatives) => self.enum_variant_covered(
                &alternatives.iter().collect::<Vec<_>>(),
                enum_name,
                variant_name,
            ),
            _ => false,
        })
    }

    fn missing_match_cases(&self, ty: &Type, patterns: &[&Pattern]) -> Vec<String> {
        match ty {
            Type::Bool => {
                let mut missing = Vec::new();
                if !self.bool_case_covered(patterns, true) {
                    missing.push("true".to_string());
                }
                if !self.bool_case_covered(patterns, false) {
                    missing.push("false".to_string());
                }
                missing
            }
            Type::None => {
                if self.type_covered_by_patterns(ty, patterns) {
                    Vec::new()
                } else {
                    vec!["None".to_string()]
                }
            }
            Type::Generic { name, arguments } if name.eq_ignore_ascii_case("Option") => {
                let inner = arguments.first().cloned().unwrap_or(Type::Dynamic);
                let mut some_patterns = Vec::new();
                let mut none_covered = false;
                for pattern in patterns {
                    self.collect_option_cases(pattern, &mut some_patterns, &mut none_covered);
                }

                let some_covered = !some_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &inner,
                        &some_patterns.iter().collect::<Vec<_>>(),
                    );

                let mut missing = Vec::new();
                if !some_covered {
                    missing.push("Some(_)".to_string());
                }
                if !none_covered {
                    missing.push("None".to_string());
                }
                missing
            }
            Type::Named(name) if name.eq_ignore_ascii_case("Option") => {
                let mut some_patterns = Vec::new();
                let mut none_covered = false;
                for pattern in patterns {
                    self.collect_option_cases(pattern, &mut some_patterns, &mut none_covered);
                }
                let some_covered = some_patterns.iter().any(Self::catch_all_pattern);
                let mut missing = Vec::new();
                if !some_covered {
                    missing.push("Some(_)".to_string());
                }
                if !none_covered {
                    missing.push("None".to_string());
                }
                missing
            }
            Type::Generic { name, arguments } if name.eq_ignore_ascii_case("Result") => {
                let ok_type = arguments.first().cloned().unwrap_or(Type::Dynamic);
                let err_type = arguments.get(1).cloned().unwrap_or(Type::Dynamic);
                let mut ok_patterns = Vec::new();
                let mut err_patterns = Vec::new();
                for pattern in patterns {
                    self.collect_result_cases(pattern, &mut ok_patterns, &mut err_patterns);
                }
                let ok_covered = !ok_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &ok_type,
                        &ok_patterns.iter().collect::<Vec<_>>(),
                    );
                let err_covered = !err_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &err_type,
                        &err_patterns.iter().collect::<Vec<_>>(),
                    );

                [(!ok_covered, "Ok(_)"), (!err_covered, "Err(_)")]
                    .into_iter()
                    .filter(|&(missing, _label)| missing)
                    .map(|(_missing, label)| label.to_string())
                    .collect()
            }
            Type::Named(name) if name.eq_ignore_ascii_case("Result") => {
                let mut ok_patterns = Vec::new();
                let mut err_patterns = Vec::new();
                for pattern in patterns {
                    self.collect_result_cases(pattern, &mut ok_patterns, &mut err_patterns);
                }

                let ok_covered = !ok_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &Type::Dynamic,
                        &ok_patterns.iter().collect::<Vec<_>>(),
                    );
                let err_covered = !err_patterns.is_empty()
                    && self.type_covered_by_patterns(
                        &Type::Dynamic,
                        &err_patterns.iter().collect::<Vec<_>>(),
                    );

                [(!ok_covered, "Ok(_)"), (!err_covered, "Err(_)")]
                    .into_iter()
                    .filter(|&(missing, _label)| missing)
                    .map(|(_missing, label)| label.to_string())
                    .collect()
            }
            Type::Named(name) | Type::Generic { name, .. } => {
                let Some(class) = self.classes.get(name) else {
                    return vec![ty.to_string()];
                };
                let mut missing = class
                    .enum_variants
                    .iter()
                    .filter(|variant| !self.enum_variant_covered(patterns, name, variant))
                    .cloned()
                    .collect::<Vec<_>>();
                missing.sort();
                missing
            }
            Type::Union(members) => members
                .iter()
                .flat_map(|member| {
                    self.missing_match_cases(member, patterns)
                        .into_iter()
                        .map(move |missing| format!("{member}: {missing}"))
                })
                .collect(),
            _ => vec![ty.to_string()],
        }
    }

    fn expression_name(&self, expression: &Expression) -> String {
        match expression {
            Expression::Variable(name) => name.clone(),
            Expression::Member { object, name, .. } => {
                let object = self.expression_name(object);
                format!("{object}.{name}")
            }
            _ => "<call>".to_string(),
        }
    }

    fn are_assignable(&self, actual: &Type, expected: &Type) -> bool {
        if expected.is_dynamic() || actual == expected {
            return true;
        }

        if let Type::TypeParam(name) = actual
            && let Some(constraints) = self.generic_constraints.get(name)
            && matches!(expected, Type::Named(_) | Type::Generic { .. })
        {
            return constraints.iter().any(|constraint| {
                matches!(constraint, GenericConstraint::Interface(interface) if self.are_assignable(interface, expected))
            });
        }

        if self.is_generic_nominal_assignable(actual, expected) {
            return true;
        }

        let parents = |name: &str| self.nominal_parents.get(name).cloned().unwrap_or_default();
        actual.is_assignable_to(expected, &parents)
    }

    /// Vérifie la compatibilité nominale des classes/interfaces génériques en
    /// tenant compte des arguments de type propagés dans les bases.
    fn is_generic_nominal_assignable(&self, actual: &Type, expected: &Type) -> bool {
        let mut visited = HashSet::new();
        self.is_generic_nominal_assignable_inner(actual, expected, &mut visited)
    }

    fn is_generic_nominal_assignable_inner(
        &self,
        actual: &Type,
        expected: &Type,
        visited: &mut HashSet<(String, String)>,
    ) -> bool {
        if actual == expected {
            return true;
        }

        let key = (actual.to_string(), expected.to_string());
        if !visited.insert(key) {
            return false;
        }

        let actual_name = match actual {
            Type::Named(name) | Type::Generic { name, .. } => name.as_str(),
            _ => return false,
        };

        if let (
            Type::Generic {
                name: left_name,
                arguments: left_args,
            },
            Type::Generic {
                name: right_name,
                arguments: right_args,
            },
        ) = (actual, expected)
            && left_name == right_name
            && left_args.len() == right_args.len()
        {
            return left_args
                .iter()
                .zip(right_args)
                .all(|(left, right)| left == right);
        }

        if let Type::Named(expected_name)
        | Type::Generic {
            name: expected_name,
            ..
        } = expected
            && actual_name == expected_name
        {
            if let Type::Generic {
                arguments: actual_args,
                ..
            } = actual
                && let Type::Generic {
                    arguments: expected_args,
                    ..
                } = expected
                && actual_args.len() == expected_args.len()
            {
                return actual_args
                    .iter()
                    .zip(expected_args)
                    .all(|(left, right)| left == right);
            }

            return matches!(expected, Type::Named(_));
        }

        let Some(class) = self.classes.get(actual_name) else {
            return false;
        };

        let substitutions = class
            .generic_params
            .iter()
            .cloned()
            .zip(Self::type_arguments(actual))
            .collect::<HashMap<_, _>>();

        class.interface_types.iter().any(|base| {
            let instantiated = Self::substitute_type(base, &substitutions);
            self.is_generic_nominal_assignable_inner(&instantiated, expected, visited)
        })
    }

    fn ensure_assignable(&self, actual: &Type, expected: &Type) -> Result<(), CompileError> {
        if self.are_assignable(actual, expected) {
            Ok(())
        } else {
            Err(CompileError::TypeMismatch {
                expected: expected.to_string(),
                found: actual.to_string(),
            })
        }
    }

    fn declare(&mut self, name: &str, binding: Binding) -> Result<(), CompileError> {
        let is_global_scope = self.scopes.len() == 1;
        let existing_native = self
            .scopes
            .last()
            .and_then(|scope| scope.get(name))
            .is_some_and(|binding| binding.native);

        let scope = self
            .scopes
            .last_mut()
            .expect("TypeChecker scope is never empty");

        if scope.contains_key(name) {
            if is_global_scope && existing_native {
                scope.insert(
                    name.to_string(),
                    Binding {
                        native: false,
                        ..binding
                    },
                );
                return Ok(());
            }

            return Err(CompileError::VariableAlreadyDeclared(name.to_string()));
        }

        scope.insert(name.to_string(), binding);
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        self.local_functions.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        debug_assert!(self.scopes.len() > 1);
        self.scopes.pop();
        self.local_functions.pop();
    }

    fn with_location<T>(
        &mut self,
        line: usize,
        column: usize,
        f: impl FnOnce(&mut Self) -> Result<T, CompileError>,
    ) -> Result<T, CompileError> {
        f(&mut *self).map_err(|error| match error {
            CompileError::WithLocation { .. } => error,
            other => CompileError::WithLocation {
                line,
                column,
                source: Box::new(other),
            },
        })
    }
}

fn binary_symbol(operator: &BinaryOp) -> &'static str {
    match operator {
        BinaryOp::Add => "+",
        BinaryOp::Subtract => "-",
        BinaryOp::Multiply => "*",
        BinaryOp::Divide => "/",
        BinaryOp::Modulo => "%",
        BinaryOp::Equal => "==",
        BinaryOp::NotEqual => "!=",
        BinaryOp::Less => "<",
        BinaryOp::LessEqual => "<=",
        BinaryOp::Greater => ">",
        BinaryOp::GreaterEqual => ">=",
        BinaryOp::And => "and",
        BinaryOp::Or => "or",
        BinaryOp::Is => "is",
        BinaryOp::BitAnd => "&",
        BinaryOp::BitOr => "|",
        BinaryOp::BitXor => "^",
        BinaryOp::ShiftLeft => "<<",
        BinaryOp::ShiftRight => ">>",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{lexer::Lexer, parser::Parser};

    fn check(source: &str) -> Result<(), CompileError> {
        let tokens = Lexer::new(source.to_string()).scan_token().unwrap();
        let statements = Parser::new(tokens).parse().unwrap();
        TypeChecker::check(&statements)
    }

    fn check_for_compiler(source: &str) -> Result<TypeCheckResult, CompileError> {
        let tokens = Lexer::new(source.to_string()).scan_token().unwrap();
        let statements = Parser::new(tokens).parse().unwrap();
        TypeChecker::check_for_compiler(&statements, None)
    }

    fn check_for_compiler_in_std(source: &str) -> Result<TypeCheckResult, CompileError> {
        let tokens = Lexer::new(source.to_string()).scan_token().unwrap();
        let statements = Parser::new(tokens).parse().unwrap();
        let project_root = std::env::current_dir().expect("répertoire de travail disponible");
        let resolver = crate::module::resolver::ModuleResolver::new(project_root);
        let current_module = resolver.std_root().join("__kastel_type_checker_test.ks");
        let loader = Rc::new(ModuleTypeLoader::new(resolver));
        let context = TypeCheckContext::new(current_module, loader);
        TypeChecker::check_for_compiler(&statements, Some(context))
    }

    fn compile_as_user(source: &str) -> Result<(), CompileError> {
        let tokens = Lexer::new(source.to_string()).scan_token().unwrap();
        let statements = Parser::new(tokens).parse().unwrap();
        let project_root = std::env::current_dir().expect("répertoire de travail disponible");
        let resolver = crate::module::resolver::ModuleResolver::new(project_root.clone());
        let current_module = project_root.join("__kastel_user_visibility_test.ks");
        let loader = Rc::new(ModuleTypeLoader::new(resolver));
        let context = TypeCheckContext::new(current_module, loader);
        let mut compiler = crate::compiler::compiler::Compiler::new();
        crate::stdlib::execute_native(&mut compiler);
        compiler
            .compile_with_context(&statements, context)
            .map(|_| ())
    }

    #[test]
    fn inference_and_annotations_are_accepted() {
        let result = check(
            r#"
let x = 10;
let y: int = 20;
let z = x + y;
let name: str = "Bruno";
let values: List<int> = [1, 2, 3];
let users: Dict<str, int> = {
    "age": 25
};
let p: { name: str, age: int } = { name: "Bruno", age: 25 };
func add(a: int, b: int) -> int {
    return a + b;
}
let result = add(10, 20);
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn explicitly_typed_none_function_may_fall_through_without_return() {
        assert!(
            check(
                r#"func ping() -> None { }
let value = ping();"#
            )
            .is_ok()
        );

        assert!(check(r#"func must_return() -> int { }"#).is_err());
    }

    #[test]
    fn nested_generics_and_compact_equal_parse() {
        let result =
            check("let m: Dict<str, List<int>> = { \"a\": [1, 2] };\nlet v: List<int>= [1, 2];");
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn wrong_annotation_is_rejected() {
        assert!(check("let x: int = \"a\";").is_err());
    }

    #[test]
    fn process_run_supports_optional_timeout_and_checks_its_types() {
        assert!(check(r#"let result = process_run("echo", ["hello"]);"#).is_ok());
        assert!(check(r#"let result = process_run("echo", ["hello"], 1000);"#).is_ok());
        assert!(check(r#"process_run(42, []);"#).is_err());
        assert!(check(r#"process_run("echo", [1]);"#).is_err());
        assert!(check(r#"process_run("echo", [], "slow");"#).is_err());
        assert!(check(r#"process_run("echo", [], 1000, 2000);"#).is_err());
    }

    #[test]
    fn division_with_dynamic_operand_is_float() {
        assert!(check("func f(n) { let q: int = n / 2; return q; }").is_err());
        assert!(check("func g(n) { let q: float = n / 2; return q; }").is_ok());
    }

    #[test]
    fn methods_and_constructors_can_be_overloaded_by_arity() {
        let result = check(
            r#"
class Point {
    func initialize() { self.x = 0; self.y = 0; }
    func initialize(x: int) { self.x = x; self.y = 0; }
    func initialize(x: int, y: int) { self.x = x; self.y = y; }
    func scale() -> int { return 1; }
    func scale(k: int) -> int { return k; }
}
let a = new Point();
let b = new Point(1);
let c = new Point(1, 2);
let k: int = c.scale();
let m: int = c.scale(3);
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn static_member_calls_use_resolved_static_method_metadata() {
        let result = check_for_compiler(
            r#"
            class Box {
                static func make() -> int {
                    return 42;
                }
            }

            let value: int = Box.make();
            "#,
        )
        .expect("le type checker doit résoudre la méthode statique");

        assert!(result.resolved_calls.iter().any(|(_, resolved)| {
            matches!(
                &resolved.target,
                CallTarget::StaticMethod { name }
                    if name == "make"
            )
        }));
    }

    #[test]
    fn member_accesses_collect_resolved_metadata() {
        let result = check_for_compiler(
            r#"
class Box {
    let x: int;

    func initialize(x: int) { self.x = x; }
}
let box = new Box(7);
let value: int = box.x;
"#,
        )
        .expect("les accès membres doivent être résolus");

        assert!(result.resolved_members.iter().any(|(_, resolved)| {
            matches!(resolved, ResolvedMember::Property { name } if name == "x")
        }));
    }

    #[test]
    fn member_calls_use_resolved_call_metadata() {
        let result = check_for_compiler(
            r#"
class Box {
    func initialize(x: int) { self.x = x; }
    func value() -> int { return self.x; }
    static func make() -> int { return 42; }
}
let box = new Box(7);
let value: int = box.value();
let created: int = Box.make();
let values: List<int> = [1, 2];
let size: int = values.size();
"#,
        );
        assert!(result.is_ok(), "{:?}", result.as_ref().err());
        let result = result.unwrap();
        let method_count = result
            .resolved_calls
            .iter()
            .filter(|(_, resolved)| matches!(&resolved.target, CallTarget::Method { .. }))
            .count();
        let static_method_count = result
            .resolved_calls
            .iter()
            .filter(|(_, resolved)| matches!(&resolved.target, CallTarget::StaticMethod { .. }))
            .count();
        assert_eq!(
            method_count, 2,
            "value() et size() doivent être résolus comme méthodes d'instance"
        );
        assert_eq!(
            static_method_count, 1,
            "Box.make() doit être résolu comme méthode statique"
        );
    }

    #[test]
    fn member_call_resolution_distinguishes_callable_targets_from_members() {
        let result = check_for_compiler(
            r#"
interface Greeter {
    func greet() -> str;
}

class Person : Greeter {
    func greet() -> str {
        return "hello";
    }
}

func use_greeter<T: Greeter>(value: T) -> str {
    return value.greet();
}

let person = new Person();
let message = use_greeter(person);
"#,
        )
        .expect("les appels membres sur une contrainte d'interface doivent être valides");

        assert!(result.resolved_calls.iter().any(|(_, resolved)| {
            matches!(
                &resolved.target,
                CallTarget::Method { name } if name == "greet"
            )
        }));
    }

    #[test]
    fn constructor_calls_use_resolved_call_metadata() {
        let result = check(
            r#"
class Box<T> {
    func initialize(value: T) { self.value = value; }
}
let inferred: Box<int> = new Box(42);
let explicit: Box<str> = new Box<str>("kastel");
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn implicit_constructor_uses_resolved_call_metadata() {
        let result = check(
            r#"
class Empty {}
let value: Empty = new Empty();
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn same_arity_method_is_a_duplicate() {
        let result = check("class A { func f(x) { return 1; } func f(y) { return 2; } }");
        assert!(matches!(result, Err(CompileError::DuplicateMethod { .. })));
    }

    #[test]
    fn no_overload_for_the_given_arity_is_rejected() {
        assert!(check("class A { func f(x) { return 1; } } let a = new A(); a.f(1, 2);").is_err());
        assert!(check("class B { func initialize(x) { self.x = x; } } let b = new B();").is_err());
    }

    #[test]
    fn interfaces_can_declare_overloads() {
        let result = check(
            r#"
interface Shape {
    func area() -> float;
    func area(scale: float) -> float;
}
class Square: Shape {
    func area() -> float { return 1.0; }
    func area(scale: float) -> float { return scale; }
}
let s: Shape = new Square();
let a: float = s.area();
let b: float = s.area(2.0);
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());

        let duplicate = check("interface I { func f(); func f(); }");
        assert!(matches!(
            duplicate,
            Err(CompileError::DuplicateMethod { .. })
        ));

        let wrong_call = check(
            r#"
interface Shape { func area() -> float; }
class Square: Shape { func area() -> float { return 1.0; } }
let s: Shape = new Square();
s.area(1.0, 2.0);
"#,
        );
        assert!(wrong_call.is_err());
    }

    #[test]
    fn tuple_annotations_are_checked_element_by_element() {
        let result = check(
            r#"
let t: Tuple<float, str> = (1, "a");
func first(p: Tuple<int, int>) -> int { return p[0]; }
let r: int = first((1, 2));
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());

        assert!(check("let bad: Tuple<int> = (1, 2);").is_err());
        assert!(check("let bad: Tuple<int, str> = (1.5, \"a\");").is_err());
    }

    fn parse_fails(source: &str) -> bool {
        let tokens = Lexer::new(source.to_string()).scan_token().unwrap();
        Parser::new(tokens).parse().is_err()
    }

    /// Les erreurs relevées pendant `check_statements` sont enveloppées dans
    /// `WithLocation` : on remonte à l'erreur d'origine.
    fn is_private_access(result: &Result<(), CompileError>) -> bool {
        let mut error = match result {
            Err(error) => error,
            Ok(()) => return false,
        };

        while let CompileError::WithLocation { source, .. } = error {
            error = &**source;
        }

        matches!(error, CompileError::PrivateMemberAccess { .. })
    }

    /// Comme `is_private_access` : remonte l'erreur d'origine sous `WithLocation`
    /// et vérifie qu'il s'agit de `SelfOutsideClass`.
    fn is_self_outside_class(result: &Result<(), CompileError>) -> bool {
        let mut error = match result {
            Err(error) => error,
            Ok(()) => return false,
        };

        while let CompileError::WithLocation { source, .. } = error {
            error = &**source;
        }

        matches!(error, CompileError::SelfOutsideClass)
    }

    const PERSONNE: &str = r#"
class Personne {
    private let age: int = 0;

    public func initialize(age: int) {
        self.age = age;
    }

    public func setAge(age: int) {
        self.age = age;
    }

    public func getAge() -> int {
        return self.age;
    }

    public func number() -> int {
        return 22;
    }
}

let p: Personne = new Personne(26);
p.setAge(44);
let age: int = p.getAge();
"#;

    #[test]
    fn public_api_of_a_class_with_private_field_type_checks() {
        let result = check(PERSONNE);
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn private_field_is_forbidden_outside_the_class() {
        let read = check(&format!("{PERSONNE}\nprintln(p.age);"));
        assert!(is_private_access(&read), "{:?}", read);

        let write = check(&format!("{PERSONNE}\np.age = 3;"));
        assert!(is_private_access(&write), "{:?}", write);
    }

    #[test]
    fn private_method_is_forbidden_outside_the_class() {
        let result = check(
            r#"
class A {
    private func secret() -> int { return 1; }
    func open() -> int { return self.secret(); }
}
let a = new A();
let x: int = a.open();
a.secret();
"#,
        );
        assert!(is_private_access(&result), "{:?}", result);
    }

    #[test]
    fn private_members_are_usable_by_other_instances_and_callbacks() {
        let result = check(
            r#"
class A {
    private let n: int = 1;
    func same(other: A) -> int { return other.n; }
    func later() { let f = func() { return self.n; }; return f(); }
}
"#,
        );
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn protected_does_not_create_class_inheritance() {
        let result = check("class Base { protected let value: int = 41; } class Derived: Base {}");
        assert!(matches!(
            result,
            Err(CompileError::InvalidInheritanceTarget { .. })
        ));
    }

    #[test]
    fn protected_hierarchy_access_test_is_obsolete_without_class_inheritance() {
        let result = check("class Base { protected let value: int = 41; } class Derived: Base {}");
        assert!(matches!(
            result,
            Err(CompileError::InvalidInheritanceTarget { .. })
        ));
    }

    #[test]
    fn declared_field_types_are_enforced() {
        assert!(check("class A { let n: int = 0; func f() { self.n = \"x\"; } }").is_err());
        assert!(check("class A { let n: int = \"x\"; }").is_err());
        assert!(check("class A { let n: float = 1; }").is_ok());
    }

    #[test]
    fn initialize_is_the_constructor_and_legacy_init_is_rejected() {
        assert!(
            check("class A { func initialize(x: int) { self.x = x; } } let a = new A(1);").is_ok()
        );
        assert!(
            check("class A { func initialize(x: int) { self.x = x; } } let a = new A();").is_err()
        );

        // L'ancien nom est refusé avec un message de migration.
        assert!(parse_fails("class A { func init(x) { self.x = x; } }"));
    }

    #[test]
    fn constructors_are_overloaded_by_arity() {
        let source = r#"
class Point {
    func initialize() { self.x = 0; }
    func initialize(x: int) { self.x = x; }
    func initialize(x: int, y: int) { self.x = x; self.y = y; }
}
"#;
        assert!(
            check(&format!(
                "{source}\nlet a = new Point(); let b = new Point(1); let c = new Point(1, 2);"
            ))
            .is_ok()
        );
        assert!(check(&format!("{source}\nlet d = new Point(1, 2, 3);")).is_err());
        assert!(check(&format!("{source}\nlet e = new Point(\"x\");")).is_err());

        let duplicate = check("class P { func initialize(a) {} func initialize(b) {} }");
        assert!(matches!(
            duplicate,
            Err(CompileError::DuplicateMethod { .. })
        ));
    }

    #[test]
    fn class_without_constructor_uses_an_implicit_default_constructor() {
        assert!(check("class A { func f() { return 1; } } let a = new A();").is_ok());
        assert!(check("class A { func f() { return 1; } } let a = new A(1);").is_err());

        // Des champs avec valeur initiale ne changent rien : toujours le
        // constructeur par défaut.
        assert!(check("class B { let n: int = 0; } let b = new B();").is_ok());
        assert!(check("class B { let n: int = 0; } let b = new B(5);").is_err());
    }

    #[test]
    fn self_value_is_rejected_outside_classes_but_self_type_stays_valid() {
        // Fonction libre et record : pas de `self`.
        assert!(is_self_outside_class(&check("func f() { return self; }")));
        assert!(is_self_outside_class(&check(
            "let p = { n: 1, get: func() { return self.n; } };"
        )));

        // Méthode de classe, méthode d'enum et fonction locale imbriquée
        // dans une méthode : `self` reste valide.
        assert!(
            check(
                r#"
class A {
    let n: int = 0;
    func get() -> int { return self.n; }
    func later() { let f = func() { return self.n; }; return f(); }
}
enum Status {
    Done,
    Todo

    func is_done() -> bool { return self == Status.Done; }
}
"#
            )
            .is_ok()
        );

        // `Self` (type) dans une interface : toujours accepté.
        assert!(
            check(
                r#"
interface SelfAddable {
    func add(other: Self) -> Self;
}
class Money : SelfAddable {
    let amount: int;
    func initialize(amount: int) { self.amount = amount; }
    func add(other: Self) -> Self { return new Money(self.amount + other.amount); }
}
"#
            )
            .is_ok()
        );
    }

    #[test]
    fn class_inheritance_is_rejected_before_constructor_resolution() {
        let result = check("class A { func initialize(x: int) {} } class B: A {}");
        assert!(matches!(
            result,
            Err(CompileError::InvalidInheritanceTarget { .. })
        ));
    }

    #[test]
    fn duplicate_fields_and_mixed_overload_visibility_are_parse_errors() {
        assert!(parse_fails("class A { let n = 1; let n = 2; }"));
        assert!(parse_fails(
            "class A { func f() { return 1; } private func f(x) { return 2; } }"
        ));
    }

    #[test]
    fn sets_are_typed_by_their_elements() {
        let ok = check(
            r#"
let s = Set(1, 2, 3);
s.add(4);
let n: int = s.size();
let has: bool = s.contains(2);
let empty: bool = s.is_empty();
s.remove(2);
s.clear();

let typed: Set<int> = Set(1, 2, 2);
let a = Set(1, 2, 3);
let b = Set(3, 4, 5);
let u: Set<int> = a.union(b);
let i: Set<int> = a.intersection(b);
let sub: bool = a.is_subset(b);
let c = a.copy();
c.add(9);
let list: List<int> = a.to_list();
let from_literal: Set<int> = {1, 2, 3};

for x in a {
    let doubled: int = x * 2;
}
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // Le type d'élément est protégé à l'ajout.
        assert!(check("let s: Set<int> = Set(); s.add(\"a\");").is_err());
        assert!(check("let s = Set(1, 2); let n: str = s.size();").is_err());
        assert!(check("let s: Set<str> = Set(1, 2);").is_err());

        // Membre inexistant ou mauvaise arité.
        assert!(check("let s = Set(1); s.nope();").is_err());
        assert!(check("let s = Set(1); s.size(1);").is_err());
    }

    #[test]
    fn brace_literal_is_a_set_unless_it_starts_with_a_key() {
        let ok = check(
            r#"
let d: Dict<str, int> = { "age": 25 };
let quoted = { "k": 2 };
let empty = {};
let s: Set<str> = { "x", "y" };
let one: Set<int> = { 1 };
let trailing: Set<int> = { 1, 2, };
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // `{1, 2}` n'est PAS un dict.
        assert!(check("let d: Dict<str, int> = { 1, 2 };").is_err());
    }

    #[test]
    fn standard_collection_api_is_typed() {
        let ok = check(
            r#"
let a = [1, 2, 3];
let n: int = a.size();
let e: bool = a.is_empty();
let c: bool = a.contains(2);
a.add(4);
a.remove(2);
let b = a.copy();
let shown: str = a.to_string();
a.clear();

let d = {"a": 10, "b": 20};
let m: int = d.size();
let has: bool = d.contains("a");
let v: int = d.get("a");
d.set("a", 11);
let ks: List<str> = d.keys();
let entries = d.entries();

let t = (1, 2, 3);
let f: int = t.first();
let l: int = t.size();
let converted: List<int> = t.to_list();

let s = "Hello";
let sz: int = s.size();
let empty: bool = s.is_empty();
let inside: bool = s.contains("ll");

for x in Set(1, 2) {
    let doubled: int = x * 2;
}
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // Mauvaise arité ou mauvais type de retour.
        assert!(check("let a = [1]; a.size(1);").is_err());
        assert!(check("let a = [1]; let n: str = a.size();").is_err());
        assert!(check("let d = {\"a\": 1}; let k: int = d.keys();").is_err());
    }

    #[test]
    fn removed_collection_names_are_reported_with_their_replacement() {
        let renamed = |source: &str| -> bool {
            let mut error = match check(source) {
                Err(error) => error,
                Ok(()) => return false,
            };

            while let CompileError::WithLocation { source, .. } = error {
                error = *source;
            }

            matches!(error, CompileError::RenamedMember { .. })
        };

        assert!(renamed("let a = [1]; let n = a.length;"));
        assert!(renamed("let a = [1]; a.push(2);"));
        assert!(renamed("let t = (1, 2); let n = t.length;"));
        assert!(renamed("let s = \"x\"; let n = s.length;"));
        assert!(renamed("let s = Set(1); let n = s.length;"));
        assert!(renamed("let d = {\"a\": 1}; d.has(\"a\");"));
        assert!(renamed("let d = {\"a\": 1}; let e = d.items();"));
        assert!(renamed("let a = [1]; let i = a.to_iterator();"));
    }

    #[test]
    fn record_fields_named_like_methods_and_user_classes_are_not_affected() {
        // `size` et `length` sont ici de simples champs de record.
        let ok = check(
            r#"
let d = { size: 3, length: 4 };
let a: int = d.size;
let b: int = d.length;

class Pile {
    func size() -> int { return 1; }
    func add(x) { return x; }
}
let p = new Pile();
let n: int = p.size();
p.add(2);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());
    }

    #[test]
    fn records_have_named_fixed_fields_and_structural_types() {
        let ok = check(
            r#"
type Person = { name: str, age: int };

let p: Person = { name: "Bruno", age: 25 };
let n: str = p.name;
let a: int = p.age;
p.age = 26;

func greet(who: Person) -> str {
    return who.name;
}
let g: str = greet(p);

let q = p.copy();
let keys: List<str> = p.keys();
let shown: str = p.to_string();

// Typage structurel : des champs EN PLUS sont permis.
let wider = { name: "Alice", age: 30, city: "Paris" };
let w: Person = wider;

let people: List<Person> = [{ name: "A", age: 1 }, { name: "B", age: 2 }];
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        let prelude = "type Person = { name: str, age: int };\n";

        // Champ manquant, mauvais type, champ inexistant.
        assert!(check(&format!("{prelude}let p: Person = {{ name: \"Bruno\" }};")).is_err());
        assert!(check(&format!("{prelude}let p: Person = {{ name: 1, age: 25 }};")).is_err());
        assert!(
            check(&format!(
                "{prelude}let p: Person = {{ name: \"B\", age: 1 }}; p.age = \"x\";"
            ))
            .is_err()
        );
        assert!(
            check(&format!(
                "{prelude}let p: Person = {{ name: \"B\", age: 1 }}; let e = p.email;"
            ))
            .is_err()
        );
        assert!(
            check(&format!(
                "{prelude}let p: Person = {{ name: \"B\", age: 1 }}; p.email = \"x\";"
            ))
            .is_err()
        );

        // Un record n'est pas un dict, et inversement.
        assert!(check("let d: Dict<str, int> = { name: 1 };").is_err());
        assert!(check("let r: { name: int } = { \"name\": 1 };").is_err());
    }

    #[test]
    fn record_and_dict_literals_do_not_mix() {
        assert!(parse_fails("let x = { name: 1, \"age\": 2 };"));
        assert!(parse_fails("let x = { \"name\": 1, age: 2 };"));
        assert!(parse_fails("let x = { name: 1, name: 2 };"));
        assert!(parse_fails("let x = { \"a\": 1, \"a\": 2 };"));

        assert!(check("let x = { name: 1, age: 2 };").is_ok());
        assert!(check("let x = { \"name\": 1, \"age\": 2 };").is_ok());
    }

    #[test]
    fn type_aliases_can_be_used_before_their_declaration() {
        let ok = check(
            r#"
func double(x: Number) -> Number {
    return x * 2;
}

type Number = int | float;
type Names = List<str>;

let n: Number = double(2);
let names: Names = ["a", "b"];
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // Alias cyclique : pas de boucle infinie.
        assert!(check("type A = A; let x: A = 1;").is_ok());

        // Deux alias de même nom.
        assert!(check("type A = int; type A = str;").is_err());

        // `type` reste une fonction ordinaire.
        assert!(check("let t = type(1);").is_ok());
    }

    #[test]
    fn union_types_accept_any_member_and_support_arithmetic() {
        let ok = check(
            r#"
type Number = int | float;

let a: Number = 1;
let b: Number = 2.5;
let c: Number = a + b;
let d: Number = a * 2;
let e: bool = a < b;
let neg: Number = -a;
let f: float = a;

let t: str | int = "a";
let u: str | int = 5;

func half(x: int | float) -> float {
    return x / 2;
}
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // Valeur hors de l'union, ou union plus large que la cible.
        assert!(check("type Number = int | float; let s: Number = \"x\";").is_err());
        assert!(check("type Number = int | float; let a: Number = 1; let i: int = a;").is_err());
        assert!(check("let t: str | int = 2.5;").is_err());
    }

    #[test]
    fn array_was_renamed_list() {
        assert!(check("let a: List<int> = [1, 2];").is_ok());
        assert!(parse_fails("let a: Array<int> = [1, 2];"));
    }

    #[test]
    fn global_functions_can_be_overloaded_by_arity() {
        let ok = check(
            r#"
func area() -> int { return 0; }
func area(a: int) -> int { return a; }
func area(a: int, b: int) -> int { return a * b; }

let x: int = area();
let y: int = area(3);
let z: int = area(2, 5);

// Pris comme valeur, le nom reste dynamique.
let f = area;

// Une variable locale de même nom masque la fonction.
func shadow() {
    let area = 5;
    return area;
}
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // Aucune surcharge à 3 arguments, ou mauvais type d'argument.
        assert!(check("func f(a) {} func f(a, b) {} f(1, 2, 3);").is_err());
        assert!(check("func f(a: int) {} func f(a: int, b: int) {} f(\"x\");").is_err());

        // Même arité = doublon.
        let duplicate = check("func f(a) {} func f(b) {}");
        assert!(matches!(
            duplicate,
            Err(CompileError::DuplicateFunction { .. })
        ));

        // Le type de retour dépend de la surcharge choisie.
        assert!(
            check("func g(a: int) -> int { return a; } func g(a: str) -> str { return a; }")
                .is_err()
        );
        assert!(
            check(
                "func g(a: int) -> int { return a; } func g(a: int, b: int) -> str { return \"s\"; } let s: str = g(1, 2); let n: int = g(1);"
            )
            .is_ok()
        );
        assert!(
            check(
                "func g(a: int) -> int { return a; } func g(a: int, b: int) -> str { return \"s\"; } let n: int = g(1, 2);"
            )
            .is_err()
        );
    }

    #[test]
    fn private_constructors_are_refused_statically_outside_the_class() {
        assert!(
            check("class S { private func initialize() { self.v = 1; } } let s = new S();")
                .is_err()
        );

        // Public : aucun problème.
        assert!(check("class S { func initialize() { self.v = 1; } } let s = new S();").is_ok());
    }

    #[test]
    fn an_exported_alias_resolves_in_a_function_declared_after_it_in_the_same_file() {
        // Régression : `register_aliases` ne déballait pas l'enveloppe
        // `Export`, donc un alias EXPORTÉ n'était jamais enregistré avant que
        // `collect_declarations` calcule les signatures de fonctions du même
        // fichier — `origin()` était alors typé `Point` (non résolu) au lieu
        // de `{ x: int, y: int }`, même si `Point` est déclaré AVANT
        // `origin` dans le fichier.
        let ok = check(
            r#"
export type Point = { x: int, y: int };
export type Number = int | float;

export func origin() -> Point {
    return { x: 0, y: 0 };
}

let p: Point = origin();
let x: int = p.x;

func half(n: Number) -> float {
    return n / 2;
}
let h: float = half(4);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());
    }

    #[test]
    fn an_exported_alias_resolves_in_a_function_declared_before_it() {
        // Sens inverse : la fonction précède l'alias qu'elle utilise dans le
        // même fichier (référence en avant), couvert par `register_aliases`
        // (première passe, avant `collect_declarations`).
        let ok = check(
            r#"
export func origin() -> Point {
    return { x: 0, y: 0 };
}

export type Point = { x: int, y: int };

let p: Point = origin();
let x: int = p.x;
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());
    }
    #[test]
    fn function_types_support_generic_callbacks() {
        let valid = check(
            r#"
func apply<T, U>(value: T, transform: func(T) -> U) -> U {
    return transform(value);
}

let text: str = apply(42, func(value) {
    return value.to_string();
});
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        let invalid = check(
            r#"
func apply<T, U>(value: T, transform: func(T) -> U) -> U {
    return transform(value);
}

let text: str = apply(42, func(value) {
    return true;
});
"#,
        );
        assert!(invalid.is_err(), "{invalid:?}");
    }

    #[test]
    fn generic_functions_support_explicit_arguments_and_inference() {
        let ok = check(
            r#"
func identity<T>(value: T) -> T {
    return value;
}

func first<T>(items: List<T>) -> T {
    return items[0];
}

let a: int = identity(42);
let b: str = identity<str>("kastel");
let c: int = first([1, 2, 3]);
let left = 1;
let right = 2;
let comparison: bool = left < right;
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(
            check(
                "func identity<T>(value: T) -> T { return value; } let x = identity<int, str>(1);"
            )
            .is_err()
        );
        assert!(
            check("func identity<T>(value: T) -> T { return value; } let x: int = identity(1.5);")
                .is_err()
        );
        assert!(check("func identity<T>(value: T) -> T { return value; } let d: dynamic = 1; let x: dynamic = identity(d);").is_ok());
    }

    #[test]
    fn generic_functions_infer_through_unions() {
        let valid = check(
            r#"
func keep<T>(value: T | None) -> T | None {
    return value;
}

let number: int | None = keep(42);
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        let invalid_return = check(
            r#"
func invalid<T>(value: T | None) -> T {
    return value;
}
"#,
        );
        assert!(
            invalid_return.is_err(),
            "une union ne doit pas être retournable comme T"
        );

        let invalid_inference = check(
            r#"
func keep<T>(value: T | None) -> T | None {
    return value;
}

let text: str | None = keep(None);
"#,
        );
        assert!(
            invalid_inference.is_err(),
            "None seul ne doit pas permettre d'inférer T"
        );
    }

    #[test]
    fn generic_constraints_use_interfaces_only() {
        let ok = check(
            r#"
interface Marker {}

class Number: Marker {}

func combine<T: Add + Eq>(a: T, b: T) -> T {
    let _same: bool = a == b;
    return a + b;
}

func identity_marker<T: Marker>(value: T) -> T {
    return value;
}

let a: int = combine(10, 20);
let number: Number = new Number();
let same: Number = identity_marker(number);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(
            check(
                r#"
interface Marker {}

class Number: Marker {}

func add<T: Add>(a: T, b: T) -> T {
    return a + b;
}

let x: int = add(new Number(), new Number());
"#,
            )
            .is_err()
        );

        assert!(
            check(
                r#"
interface Marker {}

func identity_marker<T: Marker>(value: T) -> T {
    return value;
}

let x: int = identity_marker(42);
"#,
            )
            .is_err()
        );
    }

    #[test]
    fn interface_self_contract_is_checked_nominally() {
        let valid = check(
            r#"
interface Cloneable {
    func clone() -> Self;
}

class Money: Cloneable {
    func clone() -> Self {
        return new Money();
    }
}

let value: Cloneable = new Money();
let copy: Money = new Money().clone();
"#,
        );
        assert!(valid.is_ok(), "{:?}", valid.err());

        let invalid = check(
            r#"
interface Cloneable {
    func clone() -> Self;
}

class Money: Cloneable {
    func clone() -> int {
        return 0;
    }
}
"#,
        );
        assert!(invalid.is_err());
    }

    #[test]
    fn generic_interface_constraints_expose_only_interface_members() {
        let ok = check(
            r#"
interface Printable {
    func render() -> str;
}

class Document: Printable {
    func render() -> str {
        return "doc";
    }
}

func render<T: Printable>(value: T) -> str {
    return value.render();
}

let document: Document = new Document();
let output: str = render(document);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        let forward = check(
            r#"
func render<T: Printable>(value: T) -> str {
    return value.render();
}

interface Printable {
    func render() -> str;
}

class Document: Printable {
    func render() -> str {
        return "doc";
    }
}

let output: str = render(new Document());
"#,
        );
        assert!(forward.is_ok(), "{:?}", forward.err());

        assert!(
            check(
                r#"
interface Printable { func render() -> str; }
class Broken: Printable {}
"#,
            )
            .is_err()
        );

        assert!(
            check(
                r#"
class NotAnInterface {}
func identity<T: NotAnInterface>(value: T) -> T {
    return value;
}
"#,
            )
            .is_err()
        );
    }

    /// Régression : `member_type` jetait le résultat du membre trouvé pour
    /// un `T` contraint par une interface (`let _ = candidate...`) et
    /// retombait toujours sur `Ok(Type::Dynamic)`. Conséquence : un appel de
    /// méthode INEXISTANTE sur l'interface n'était jamais rejeté, et un
    /// appel valide perdait toute vérification d'arité/type ainsi que son
    /// type de retour réel.
    #[test]
    fn generic_interface_constraint_rejects_unknown_member_and_checks_arity() {
        // Méthode absente de l'interface : doit être une erreur certaine,
        // pas un `Dynamic` permissif.
        assert!(
            check(
                r#"
interface Printable {
    func render() -> str;
}

func show<T: Printable>(value: T) -> str {
    return value.oops();
}
"#,
            )
            .is_err()
        );

        // Appel valide mais avec une arité incorrecte : doit être rejeté
        // comme pour n'importe quelle autre méthode typée.
        assert!(
            check(
                r#"
interface Printable {
    func render() -> str;
}

func show<T: Printable>(value: T) -> str {
    return value.render("extra");
}
"#,
            )
            .is_err()
        );

        // Sans aucune contrainte, le compilateur ne connaît aucun membre de
        // `T` : l'accès doit être rejeté plutôt que silencieusement permis.
        assert!(
            check(
                r#"
func show<T>(value: T) -> str {
    return value.render();
}
"#,
            )
            .is_err()
        );
    }

    #[test]
    fn generic_operator_constraints_use_intrinsic_interfaces() {
        let ok = check(
            r#"
func add<T: Add>(a: T, b: T) -> T {
    return a + b;
}

func same<T: Eq>(a: T, b: T) -> bool {
    return a == b;
}

func less<T: Ord>(a: T, b: T) -> bool {
    return a < b;
}

func mask<T: BitAnd>(a: T, b: T) -> T {
    return a & b;
}

let a: int = add(45, 6);
let b: str = add<str>("foo", "bar");
let c: bool = same(1, 1);
let d: bool = less(1, 2);
let e: int = mask(7, 3);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(
            check(
                r#"
func add<T: Add>(a: T, b: T) -> T {
    return a + b;
}
let x: int = add(true, false);
"#,
            )
            .is_err()
        );

        assert!(
            check(
                r#"
func add<T>(a: T, b: T) -> T {
    return a + b;
}
"#,
            )
            .is_err()
        );
    }

    /// Un opérateur générique doit respecter la signature de son interface :
    /// `Mul` impose `mul(Self) -> Self`, donc `T * T` est valide mais `T * int`
    /// n'est pas garanti pour tous les `T: Mul`.
    #[test]
    fn generic_interface_constraint_requires_contract_operand() {
        let ok = check(
            r#"
func double<T: Mul>(value: T) -> T {
    return value * value;
}

let a = 1;
let b = 2;
let smaller: bool = a < b;
let value: int = double<int>(123);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // Le type concret ne satisfait pas le contrat : toujours rejeté.
        assert!(
            check(
                r#"
func mask<T: BitAnd>(value: T) -> T {
    return value & true;
}
"#,
            )
            .is_err()
        );

        // Deux TypeParam DIFFÉRENTS restent incompatibles même si les
        // deux satisfont leur contrat `Add`.
        assert!(
            check(
                r#"
func combine<T: Add, U: Add>(a: T, b: U) -> T {
    return a + b;
}
"#,
            )
            .is_err()
        );
    }

    /// Une surcharge d'opérateur sur une classe utilisateur exige
    /// l'implémentation explicite de l'interface intrinsèque correspondante.
    /// Une simple méthode `add` ne suffit plus.
    #[test]
    fn class_operator_requires_declared_interface() {
        let ok = check(
            r#"
interface Addable {
    func add(other: Self) -> Self;
}

class Money : Addable {
    let amount: int;

    func initialize(amount: int) {
        self.amount = amount;
    }

    func add(other: Self) -> Self {
        return new Money(self.amount + other.amount);
    }
}

let a = new Money(100);
let b = new Money(50);

let total: Money = a + b;
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // La méthode seule ne suffit plus : l'interface doit être déclarée.
        let without_interface = check(
            r#"
class Money {
    let amount: int;

    func initialize(amount: int) {
        self.amount = amount;
    }

    func add(other: Money) -> Money {
        return new Money(self.amount + other.amount);
    }
}

let total: Money = new Money(100) + new Money(50);
"#,
        );
        assert!(without_interface.is_err(), "{:?}", without_interface.err());

        // Pas de méthode `add` du tout : toujours rejeté.
        assert!(
            check(
                r#"
class Point {
    let x: int;

    func initialize(x: int) {
        self.x = x;
    }
}

let total = new Point(1) + new Point(2);
"#,
            )
            .is_err()
        );

        // Méthode `add` présente mais argument incompatible : rejeté.
        assert!(
            check(
                r#"
class Money {
    let amount: int;

    func initialize(amount: int) {
        self.amount = amount;
    }

    func add(other: Money) -> Money {
        return new Money(self.amount + other.amount);
    }
}

let total = new Money(100) + "50";
"#,
            )
            .is_err()
        );

        // Une implémentation d'Add avec une mauvaise signature ne satisfait
        // pas le contrat `add(Self) -> Self`.
        assert!(
            check(
                r#"
interface Addable {
    func add(other: Self) -> Self;
}

class Money: Addable {
    func add(other: int) -> Money {
        return new Money();
    }
}
"#,
            )
            .is_err()
        );
    }

    /// Nouveau : un `TypeParam` contraint par une INTERFACE utilisateur
    /// (comportement métier) qui déclare elle-même une méthode d'opérateur
    /// bénéficie aussi de la surcharge — pas seulement les classes
    /// concrètes. L'interface se réfère à elle-même via `Self`, ce qui fixe
    /// le contrat de l'opérateur pour le type qui l'implémente.
    #[test]
    fn generic_interface_constraint_uses_intrinsic_operator_contract() {
        let ok = check(
            r#"
interface Addable: Add {
    func add(other: Self) -> Self;
}

class Money : Addable {
    let amount: int;

    func initialize(amount: int) {
        self.amount = amount;
    }

    func add(other: Self) -> Self {
        return new Money(self.amount + 1);
    }
}

func combine<T: Addable>(a: T, b: T) -> T {
    return a + b;
}

let total = combine<Money>(new Money(100), new Money(50));
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        // `T` contraint par une interface sans contrat `Add` : rejeté.
        assert!(
            check(
                r#"
interface Printable {
    func render() -> str;
}

func combine<T: Printable>(a: T, b: T) -> T {
    return a + b;
}
"#,
            )
            .is_err()
        );
    }

    #[test]
    fn heterogeneous_operator_interfaces_support_rhs_and_output() {
        let ok = check(
            r#"
class Ratio: Div<int, float> {
    func div(other: int) -> float {
        return 1.5;
    }
}

let ratio: float = new Ratio() / 2;
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(
            check(
                r#"
class Broken: Div<int, float> {
    func div(other: int) -> int {
        return 1;
    }
}
"#,
            )
            .is_err(),
            "Output d'une implémentation d'opérateur doit respecter exactement le contrat"
        );

        let generic = check(
            r#"
func divide<T: Div<T, R>, R>(a: T, b: T) -> R {
    return a / b;
}

let value: float = divide<int, float>(10, 2);
"#,
        );
        assert!(generic.is_ok(), "{:?}", generic.err());

        assert!(
            check(
                r#"
func divide<T: Div>(a: T, b: T) -> T {
    return a / b;
}

let value: int = divide<int>(10, 2);
"#,
            )
            .is_err(),
            "Div sans Output explicite ne doit pas prétendre que int / int retourne int"
        );
    }

    #[test]
    fn heterogeneous_eq_and_ord_contracts_keep_fixed_outputs() {
        let eq = check(
            r#"
class Token: Eq<str> {
    func equals(other: str) -> bool {
        return true;
    }
}

let token = new Token();
let same: bool = token == "x";
"#,
        );
        assert!(eq.is_ok(), "{:?}", eq.err());

        let ord = check(
            r#"
class Version: Ord<int> {
    func compare(other: int) -> int {
        return 0;
    }
}

let version = new Version();
let ordered: bool = version < 10;
"#,
        );
        assert!(ord.is_ok(), "{:?}", ord.err());
    }

    #[test]
    fn generic_classes_infer_constructor_arguments_and_substitute_members() {
        let ok = check(
            r#"
class Box<T> {
    private let value: T;

    func initialize(value: T) {
        self.value = value;
    }

    func get() -> T {
        return self.value;
    }
}

let box: Box<int> = new Box(42);
let value: int = box.get();
let explicit: Box<str> = new Box<str>("kastel");
let text: str = explicit.get();
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(
            check("class Box<T> { func initialize(value: T) {} } let b = new Box<int, str>(1);")
                .is_err()
        );
    }

    #[test]
    fn generic_class_constraints_are_checked_in_type_annotations() {
        let valid = check(
            r#"
interface Addable {}

class Box<T: Addable> {
    func initialize(value: T) { }
}

class Number: Addable {
}

let good: Box<Number> = new Box<Number>(new Number());
let nested: List<Box<Number>> = [new Box<Number>(new Number())];
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        // `dynamic` rend l'affectation elle-même valide : l'erreur doit donc
        // venir de la contrainte de `Box<T>`, pas d'un simple mismatch.
        let invalid = check(
            r#"
interface Addable {}

class Box<T: Addable> {
    func initialize(value: T) { }
}

class Bad {
}

let source: dynamic = 1;
let bad: Box<Bad> = source;
"#,
        );
        assert!(
            invalid.is_err(),
            "une annotation doit respecter la contrainte de Box<T>"
        );

        let invalid_nested = check(
            r#"
interface Addable {}

class Box<T: Addable> {
}

class Bad {
}

let source: dynamic = [];
let bad: List<Box<Bad>> = source;
"#,
        );
        assert!(
            invalid_nested.is_err(),
            "une contrainte doit aussi être vérifiée dans un type imbriqué"
        );
    }

    #[test]
    fn generic_class_constraints_are_inherited_by_outer_generic_parameters() {
        let valid = check(
            r#"
interface Addable {}

class Box<T: Addable> {
}

class Holder<T: Addable> {
    let box: Box<T>;
}
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        let invalid = check(
            r#"
interface Addable {}

class Box<T: Addable> {
}

class Holder<T> {
    let box: Box<T>;
}
"#,
        );
        assert!(
            invalid.is_err(),
            "T sans la contrainte requise ne doit pas pouvoir devenir Box<T>"
        );

        let invalid_function = check(
            r#"
interface Addable {}

class Box<T: Addable> {
}

func wrap<T>(value: T) -> Box<T> {
    let dynamic_value: dynamic = value;
    return dynamic_value;
}
"#,
        );
        assert!(
            invalid_function.is_err(),
            "une signature de fonction doit également imposer la contrainte de Box<T>"
        );
    }

    #[test]
    fn generic_class_constraints_are_checked_and_available_in_methods() {
        let ok = check(
            r#"
class Box<T: Add> {
    func add(a: T, b: T) -> T {
        return a + b;
    }
}

let box: Box<int> = new Box<int>();
let value: int = box.add(1, 2);
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(
            check(
                r#"
class Box<T: Add> {
    func add(a: T, b: T) -> T {
        return a + b;
    }
}

let box = new Box<bool>();
"#,
            )
            .is_err()
        );
    }

    #[test]
    fn generic_methods_support_inference_and_explicit_arguments() {
        let ok = check(
            r#"
class Holder {
    func echo<T>(value: T) -> T {
        return value;
    }
}

let holder = new Holder();
let a: int = holder.echo(10);
let b: str = holder.echo<str>("kastel");
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(check("class Holder { func echo<T>(value: T) -> T { return value; } } let x: int = new Holder().echo<int, str>(1);").is_err());
    }

    #[test]
    fn generic_functions_and_classes_infer_from_structural_record_parameters() {
        let valid = check(
            r#"
func unwrap<T>(box: { value: T }) -> T {
    return box.value;
}

let number: int = unwrap({ value: 42 });

type Wrapper<U> = { value: U };
func unwrap_alias<T>(box: Wrapper<T>) -> T {
    return box.value;
}

let text: str = unwrap_alias({ value: "kastel" });

class RecordBox<T> {
    let value: T;

    func initialize(box: { value: T }) {
        self.value = box.value;
    }

    func get() -> T {
        return self.value;
    }
}

let boxed: RecordBox<int> = new RecordBox({ value: 7 });
let boxed_value: int = boxed.get();
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        let invalid = check(
            r#"
func unwrap<T>(box: { value: T }) -> T {
    return box.value;
}

let bad: int = unwrap({ other: 42 });
"#,
        );
        assert!(
            invalid.is_err(),
            "un champ absent doit empêcher l'inférence générique"
        );
    }

    #[test]
    fn generic_type_alias_constraints_are_preserved_at_use_site() {
        let valid = check(
            r#"
interface Addable {}

class Number: Addable {}
class Bad {}

type Bag<T: Addable> = List<T>;

let good: Bag<Number> = [];
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        let invalid = check(
            r#"
interface Addable {}

class Bad {}

type Bag<T: Addable> = List<T>;

let bad: Bag<Bad> = [];
"#,
        );
        assert!(
            invalid.is_err(),
            "la contrainte de l'alias ne doit pas disparaître après expansion"
        );

        // La contrainte reste aussi active lorsqu'un paramètre générique
        // extérieur est utilisé comme argument de l'alias.
        let forwarded = check(
            r#"
interface Addable {}
class Number: Addable {}

type Bag<T: Addable> = List<T>;

func keep<T: Addable>(value: Bag<T>) -> Bag<T> {
    return value;
}

let bag: Bag<Number> = [];
let same: Bag<Number> = keep(bag);
"#,
        );
        assert!(forwarded.is_ok(), "{forwarded:?}");
    }

    #[test]
    fn generic_aliases_can_be_instantiated() {
        let ok = check(
            r#"

type Pair<A, B> = { first: A, second: B };
let pair: Pair<int, str> = { first: 7, second: "kastel" };
let first: int = pair.first;
let second: str = pair.second;
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(check("type Pair<A, B> = { first: A, second: B }; let p: Pair<int> = { first: 1, second: \"x\" };").is_err());
    }

    #[test]
    fn generic_class_inheritance_is_rejected() {
        let result = check("class Parent<T> {} class Child: Parent<int> {}");
        assert!(matches!(
            result,
            Err(CompileError::InvalidInheritanceTarget { .. })
        ));
    }

    #[test]
    fn generic_interfaces_and_enums_preserve_instantiated_types() {
        let ok = check(
            r#"
interface Comparable<T> {
    func compare(other: T) -> int;
}

class Number: Comparable<int> {
    func compare(other: int) -> int {
        return 0;
    }
}

let comparable: Comparable<int> = new Number();

 enum Result<T, E> {
    Ok,
    Error
}

let result: Result<int, str> = Result.Ok;
let other: Result<float, str> = Result.Ok;
"#,
        );
        assert!(ok.is_ok(), "{:?}", ok.err());

        assert!(check("interface Comparable<T> { func compare(other: T) -> int; } class Number: Comparable<int> { func compare(other: int) -> int { return 0; } } let bad: Comparable<str> = new Number();").is_err());
    }

    #[test]
    fn parameterized_interface_constraints_support_type_parameter_substitution() {
        let valid = check(
            r#"
interface Comparable<T> {
    func compare(other: T) -> int;
}

class Number: Comparable<int> {
    func compare(other: int) -> int {
        return 0;
    }
}

func compare_with<T: Comparable<U>, U>(value: T, other: U) -> int {
    return value.compare(other);
}

let result: int = compare_with(new Number(), 42);
"#,
        );
        assert!(valid.is_ok(), "{valid:?}");

        let invalid = check(
            r#"
interface Comparable<T> {
    func compare(other: T) -> int;
}

class Number: Comparable<int> {
    func compare(other: int) -> int {
        return 0;
    }
}

func compare_with<T: Comparable<U>, U>(value: T, other: U) -> int {
    return value.compare(other);
}

let result: int = compare_with(new Number(), "not-an-int");
"#,
        );
        assert!(
            invalid.is_err(),
            "Comparable<int> ne doit pas satisfaire Comparable<str>"
        );

        let outer = check(
            r#"
interface Comparable<T> {
    func compare(other: T) -> int;
}

class Number: Comparable<int> {
    func compare(other: int) -> int {
        return 0;
    }
}

func use<T: Comparable<U>, U>(value: T, other: U) -> int {
    return value.compare(other);
}

func forward<U>(value: Number, other: U) -> int {
    return use(value, other);
}
"#,
        );
        assert!(
            outer.is_err(),
            "U doit rester vérifié contre Comparable<int> dans une fonction générique"
        );
    }

    #[test]
    fn iterator_interface_is_implementable_and_provides_default_methods() {
        let ok = check(
            r#"
class Counter: Iterator<int> {
    let current: int;
    let stop: int;

    func initialize(stop: int) {
        self.current = 0;
        self.stop = stop;
    }

    func next() -> int {
        let value = self.current;
        self.current = self.current + 1;
        return value;
    }

    func has_next() -> bool {
        return self.current < self.stop;
    }
}

let iterator = new Counter(4);
let first: int = iterator.next();
let ready: bool = iterator.has_next();
let peeked: int = iterator.peek();
let mapped: Iterator<int> = iterator.map(func(value) { return value * 2; });
let mapped_float: Iterator<float> = iterator.map(func(value) { return value / 2; });
let mapped_string: Iterator<str> = iterator.map(func(value) { return value.to_string(); });
let filtered: Iterator<int> = mapped.filter(func(value) { return value > 1; });
let limited: Iterator<int> = filtered.take(2);
let values: List<int> = limited.collect();

func consume<T: Iterator<int>>(source: T) -> int {
    let total = 0;
    for value in source {
        total = total + value;
    }
    return total;
}

let total: int = consume(new Counter(4));
"#,
        );

        assert!(ok.is_ok(), "{:?}", ok.err());
    }

    #[test]
    fn iterator_map_infers_output_type_from_callback_return() {
        let ok = check(
            r#"
let numbers: Iterator<int> = [1, 2, 3].iter();
let strings: Iterator<str> = numbers.map(func(value) {
    return value.to_string();
});
let floats: Iterator<float> = numbers.map(func(value) {
    return value / 2;
});

func consume<T: Iterator<str>>(source: T) -> int {
    return source.count();
}

let count: int = consume(strings);
"#,
        );

        assert!(ok.is_ok(), "{ok:?}");

        let invalid = check(
            r#"
let numbers: Iterator<int> = [1, 2, 3].iter();
let wrong: Iterator<int> = numbers.map(func(value) {
    return value.to_string();
});
"#,
        );

        assert!(invalid.is_err(), "{invalid:?}");
    }

    #[test]
    fn iterator_predicate_adapters_use_contextual_callback_types() {
        let ok = check(
            r#"
let numbers: Iterator<int> = [1, 2, 3].iter();

let filtered: Iterator<int> = numbers.filter(func(value) {
    return value > 1;
});

let has_even: bool = filtered.any(func(value) {
    return value % 2 == 0;
});

let all_positive: bool = filtered.all(func(value) {
    return value > 0;
});
"#,
        );

        assert!(ok.is_ok(), "{ok:?}");

        let invalid_filter = check(
            r#"
let numbers: Iterator<int> = [1, 2, 3].iter();
let filtered: Iterator<int> = numbers.filter(func(value) {
    return value + 1;
});
"#,
        );

        assert!(invalid_filter.is_err(), "{invalid_filter:?}");

        let invalid_any = check(
            r#"
let numbers: Iterator<int> = [1, 2, 3].iter();
let result: bool = numbers.any(func(value) {
    return value + 1;
});
"#,
        );

        assert!(invalid_any.is_err(), "{invalid_any:?}");

        let invalid_all = check(
            r#"
let numbers: Iterator<int> = [1, 2, 3].iter();
let result: bool = numbers.all(func(value) {
    return value + 1;
});
"#,
        );

        assert!(invalid_all.is_err(), "{invalid_all:?}");
    }

    #[test]
    fn iterable_interface_can_produce_a_custom_iterator() {
        let ok = check(
            r#"
class Bag: Iterable<int> {
    let values: List<int>;

    func initialize() {
        self.values = [1, 2, 3];
    }

    func iter() -> Iterator<int> {
        return self.values.iter();
    }
}

let bag = new Bag();
let sum = 0;
for value in bag {
    sum = sum + value;
}
let doubled: List<int> = bag.iter().map(func(value) { return value * 2; }).collect();
"#,
        );

        assert!(ok.is_ok(), "{:?}", ok.err());
    }

    #[test]
    fn iterable_does_not_implicitly_expose_iterator_adapters() {
        let result = check(
            r#"
class Bag: Iterable<int> {
    func initialize() {
    }

    func iter() -> Iterator<int> {
        return [1, 2, 3].iter();
    }
}

let bag = new Bag();
let iterator = bag.iter();
let mapped: Iterator<int> = iterator.map(func(value) { return value * 2; });
"#,
        );

        assert!(result.is_ok(), "{result:?}");

        let direct = check(
            r#"
class Bag: Iterable<int> {
}

let bag = new Bag();
let mapped = bag.map(func(value) { return value; });
"#,
        );

        assert!(direct.is_err(), "Iterable ne doit pas être un Iterator");
    }

    #[test]
    fn standard_iterator_types_match_runtime_elements() {
        let ok = check(
            r#"
let numbers: Iterator<int> = range(0, 3).iter();
let keys: Iterator<str> = {"a": 1, "b": 2}.iter();
let list_values: Iterator<int> = [1, 2, 3].iter();
"#,
        );

        assert!(ok.is_ok(), "{ok:?}");
    }

    fn is_invalid_iterable(result: &Result<(), CompileError>) -> bool {
        let mut error = match result {
            Err(error) => error,
            Ok(()) => return false,
        };

        while let CompileError::WithLocation { source, .. } = error {
            error = &**source;
        }

        matches!(error, CompileError::InvalidIterable { .. })
    }

    #[test]
    fn user_code_cannot_reference_global_concurrency_primitives() {
        for name in [
            "spawn",
            "sleep",
            "select",
            "channel",
            "mutex",
            "semaphore",
            "wait_group",
            "barrier",
            "rwlock",
            "event",
            "condvar",
            "__kastel_thread_spawn",
            "__kastel_thread_sleep",
            "__kastel_thread_select",
            "__kastel_sync_channel",
            "__kastel_sync_mutex",
            "__kastel_sync_semaphore",
            "__kastel_sync_wait_group",
            "__kastel_sync_barrier",
            "__kastel_sync_rwlock",
            "__kastel_sync_event",
            "__kastel_sync_condvar",
        ] {
            let source = format!("let value = {name};");
            assert!(
                compile_as_user(&source).is_err(),
                "la globale doit être inaccessible: {name}"
            );
        }
        assert!(compile_as_user("yield();").is_ok(), "yield() reste global");
    }

    #[test]
    fn compiler_check_collects_intrinsic_call_metadata() {
        let result = check_for_compiler_in_std(
            r#"
let task = __kastel_thread_spawn(func() {
});
"#,
        )
        .expect("spawn doit être valide");

        assert!(result.resolved_calls.iter().any(|(_, resolved)| {
            matches!(
                &resolved.target,
                CallTarget::Native(spec)
                    if matches!(spec.kind, builtin_types::NativeKind::Intrinsic(
                        builtin_types::Intrinsic::Spawn
                    ))
            )
        }));
    }

    #[test]
    fn compiler_check_collects_constructor_call_metadata() {
        let result = check_for_compiler(
            r#"
class Box {
    func initialize(value: int) {
    }
}
let box = new Box(42);
"#,
        )
        .expect("new Box(42) doit être valide");

        assert!(result.resolved_calls.iter().any(|(_, resolved)| {
            matches!(
                &resolved.target,
                CallTarget::Constructor { class_name, .. } if class_name == "Box"
            )
        }));
    }

    #[test]
    fn compiler_check_keeps_user_binding_instead_of_intrinsic_metadata() {
        let result = check_for_compiler(
            r#"
let spawn = func(value) {
    return value;
};
let value = spawn(42);
"#,
        )
        .expect("une variable utilisateur peut masquer spawn");

        assert!(
            result
                .resolved_calls
                .iter()
                .any(|(_, resolved)| { matches!(&resolved.target, CallTarget::Callable(_)) })
        );
        assert!(!result.resolved_calls.iter().any(|(_, resolved)| {
            matches!(
                &resolved.target,
                CallTarget::Native(spec)
                    if matches!(spec.kind, builtin_types::NativeKind::Intrinsic(
                        builtin_types::Intrinsic::Spawn
                    ))
            )
        }));
    }

    #[test]
    fn direct_range_calls_have_the_concrete_range_type() {
        let result = check(
            r#"
let values: Range = range(0, 5);
let start: int = range(0, 5).start();
let stop: int = range(0, 5).stop();
let step: int = range(0, 5, 2).step();
for value in range(0, 5) {
    let current: int = value;
}
"#,
        );

        assert!(
            result.is_ok(),
            "un appel direct à range() doit être typé Range: {result:?}"
        );
    }

    #[test]
    fn range_rejects_a_known_non_integer_argument() {
        let result = check("let value = range(0, \"stop\");");

        assert!(
            result.is_err(),
            "range() doit refuser un argument statiquement connu comme str"
        );
    }

    #[test]
    fn special_native_call_behaviors_are_checked_through_the_contract() {
        let range = check("let value: Range = range(0, 5);");
        assert!(range.is_ok(), "range doit être résolu via le contrat natif");

        // Le constructeur de canal n'est plus une native globale publique.
        // Vérifier son contrat natif dans le contexte std, via son symbole interne.
        let channel =
           check_for_compiler_in_std("let c: Channel<int> = __kastel_sync_channel<int>(4);");
        assert!(
            channel.is_ok(),
            "le constructeur interne de channel doit être résolu via le contrat natif: {channel:?}"
        );

        let set = check("let values: Set<int> = Set(1, 2, 3);");
        assert!(set.is_ok(), "Set doit être résolu via le contrat natif");
    }

    #[test]
    fn variable_arity_natives_are_checked_statically() {
        let invalid_range = check("let value = range();");
        assert!(
            invalid_range.is_err(),
            "range() doit être refusé statiquement"
        );

        let invalid_range_too_many = check("let value = range(1, 2, 3, 4);");
        assert!(
            invalid_range_too_many.is_err(),
            "range(1, 2, 3, 4) doit être refusé statiquement"
        );

        let invalid_input = check(r#"let value = input("prompt", "extra");"#);
        assert!(
            invalid_input.is_err(),
            "input() accepte au plus un argument"
        );

        let invalid_exit = check("exit(0, 1);");
        assert!(invalid_exit.is_err(), "exit() accepte au plus un argument");

        let invalid_print = check("print();");
        assert!(invalid_print.is_err(), "print() exige au moins un argument");

        let valid_set = check("let values = Set();");
        assert!(valid_set.is_ok(), "Set() doit accepter zéro argument");
    }

    #[test]
    fn for_supports_tuple_destructuring_and_checks_bindings() {
        let ok = check(
            r#"
let pairs: List<Tuple<int, str>> = [(1, "a"), (2, "b")];
for (number, name) in pairs {
    let n: int = number;
    let s: str = name;
}
"#,
        );
        assert!(ok.is_ok(), "{ok:?}");

        let wrong_binding = check(
            r#"
let pairs: List<Tuple<int, str>> = [(1, "a")];
for (number, name) in pairs {
    let wrong: str = number;
}
"#,
        );
        assert!(wrong_binding.is_err(), "{wrong_binding:?}");

        let wrong_arity = check(
            r#"
let pairs: List<Tuple<int, str>> = [(1, "a")];
for (number,) in pairs {
}
"#,
        );
        assert!(wrong_arity.is_err(), "{wrong_arity:?}");

        let refutable = check(
            r#"
let pairs: List<Tuple<int, str>> = [(1, "a")];
for (1, name) in pairs {
}
"#,
        );
        assert!(refutable.is_err(), "{refutable:?}");
    }

    #[test]
    fn for_rejects_a_known_non_iterable_class() {
        let result = check(
            r#"
class NotIterable {
}

for value in new NotIterable() {
}
"#,
        );

        assert!(is_invalid_iterable(&result), "{result:?}");
    }
}
