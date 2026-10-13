//! Encodage/décodage JSON natifs.
//!
//! Nécessaire en natif (pas exprimable proprement en Kastel pur) :
//! un vrai parseur récursif avec gestion des échappements `\uXXXX`,
//! des nombres flottants/exposants, et un formatage compact fiable.
//! Écrire ça à la main en Kastel (via string.split/char_at) serait
//! à la fois beaucoup plus lent et beaucoup plus fragile.
//!
//! Mapping :
//!   JSON object -> dict (clés converties en chaînes)
//!   JSON array  -> array
//!   JSON string -> string
//!   JSON number -> integer (si pas de '.'/'e') sinon float
//!   true/false  -> boolean
//!   null        -> None
//!
//! À l'encodage, seuls integer/float/boolean/None/string/array/
//! tuple/dict (à clés string) sont supportés — une classe, une
//! closure, un module, etc. n'ont pas de représentation JSON
//! canonique et déclenchent une erreur claire plutôt qu'un résultat
//! silencieusement incorrect.

use std::collections::HashMap;

use crate::{
    error::runtime_error::RuntimeError,
    runtime::gc_handle::Gc,
    runtime::object::Object,
    runtime::value::{ContainerGuard, MAX_JSON_DEPTH, Value},
};

/// Limite commune à l'entrée et à la sortie JSON (16 Mio d'octets UTF-8).
const MAX_JSON_TEXT_BYTES: usize = 16 * 1024 * 1024;
/// Nombre maximal de valeurs JSON décodées, hors noms de clés.
const MAX_JSON_VALUES: usize = 250_000;

fn json_limit_error(operation: &str, limit: usize) -> RuntimeError {
    RuntimeError::ModuleError(format!(
        "json.{operation}: limite dépassée ({limit} octets maximum)"
    ))
}

fn allocation_error(operation: &str) -> RuntimeError {
    RuntimeError::ModuleError(format!("json.{operation}: mémoire insuffisante"))
}

fn append_bounded(
    out: &mut String,
    fragment: &str,
    limit: usize,
    operation: &str,
) -> Result<(), RuntimeError> {
    let new_len = out
        .len()
        .checked_add(fragment.len())
        .filter(|length| *length <= limit)
        .ok_or_else(|| json_limit_error(operation, limit))?;
    let additional = new_len - out.len();
    out.try_reserve(additional)
        .map_err(|_| allocation_error(operation))?;
    out.push_str(fragment);
    Ok(())
}

fn append_output(out: &mut String, fragment: &str) -> Result<(), RuntimeError> {
    append_bounded(out, fragment, MAX_JSON_TEXT_BYTES, "encode")
}

fn append_output_char(out: &mut String, value: char) -> Result<(), RuntimeError> {
    let mut encoded = [0_u8; 4];
    append_output(out, value.encode_utf8(&mut encoded))
}

// ====================================================================
// ENCODE
// ====================================================================

pub fn native_json_encode(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    let mut out = String::new();

    encode_value(&args[0], &mut out)?;

    Ok(Value::new_string(out))
}

fn encode_value(value: &Value, out: &mut String) -> Result<(), RuntimeError> {
    match value {
        Value::Integer(n) => append_output(out, &n.to_string()),

        Value::Float(f) => {
            if f.is_finite() {
                append_output(out, &f.to_string())
            } else {
                // JSON n'a pas NaN/Infinity : null est le repli le
                // plus courant (même comportement que JSON.stringify
                // en JavaScript).
                append_output(out, "null")
            }
        }

        Value::Boolean(b) => append_output(out, if *b { "true" } else { "false" }),

        Value::None => append_output(out, "null"),

        Value::Object(handle) => encode_object(handle, out),

        _ => Err(unsupported_encode_type()),
    }
}

fn encode_object(handle: &Gc<Object>, out: &mut String) -> Result<(), RuntimeError> {
    // Structure cyclique ou trop profonde : erreur claire plutôt qu'un
    // débordement de pile natif.
    let is_container = matches!(
        &*handle.borrow(),
        Object::List(_) | Object::Tuple(_) | Object::Set(_) | Object::Dict(_) | Object::Record(_)
    );

    let _guard = if is_container {
        Some(ContainerGuard::enter(handle, MAX_JSON_DEPTH).ok_or(RuntimeError::CyclicStructure)?)
    } else {
        None
    };

    match &*handle.borrow() {
        Object::String(text) => encode_string(text, out),

        Object::List(items) => {
            append_output_char(out, '[')?;
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    append_output_char(out, ',')?;
                }
                encode_value(item, out)?;
            }
            append_output_char(out, ']')
        }

        Object::Tuple(items) => {
            append_output_char(out, '[')?;
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    append_output_char(out, ',')?;
                }
                encode_value(item, out)?;
            }
            append_output_char(out, ']')
        }

        // Un ensemble devient un tableau JSON (ordre non garanti).
        Object::Set(items) => {
            append_output_char(out, '[')?;
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    append_output_char(out, ',')?;
                }
                encode_value(item, out)?;
            }
            append_output_char(out, ']')
        }

        // Un record devient un objet JSON (noms de champs -> clés).
        Object::Record(fields) => {
            append_output_char(out, '{')?;
            for (index, (name, value)) in fields.iter().enumerate() {
                if index > 0 {
                    append_output_char(out, ',')?;
                }
                encode_string(name, out)?;
                append_output_char(out, ':')?;
                encode_value(value, out)?;
            }
            append_output_char(out, '}')
        }

        Object::Dict(pairs) => {
            append_output_char(out, '{')?;
            for (index, (key, value)) in pairs.iter().enumerate() {
                if index > 0 {
                    append_output_char(out, ',')?;
                }
                encode_dict_key(key, out)?;
                append_output_char(out, ':')?;
                encode_value(value, out)?;
            }
            append_output_char(out, '}')
        }

        _ => Err(unsupported_encode_type()),
    }
}

fn encode_dict_key(key: &Value, out: &mut String) -> Result<(), RuntimeError> {
    let handle = match key {
        Value::Object(handle) => handle,
        _ => {
            return Err(RuntimeError::ModuleError(
                "json.encode: les clés de dict doivent être des chaînes".to_string(),
            ));
        }
    };
    let object = handle.borrow();
    match &*object {
        Object::String(text) => encode_string(text, out),
        _ => Err(RuntimeError::ModuleError(
            "json.encode: les clés de dict doivent être des chaînes".to_string(),
        )),
    }
}

fn encode_string(value: &str, out: &mut String) -> Result<(), RuntimeError> {
    append_output_char(out, '"')?;

    for c in value.chars() {
        match c {
            '"' => append_output(out, "\\\"")?,
            '\\' => append_output(out, "\\\\")?,
            '\n' => append_output(out, "\\n")?,
            '\r' => append_output(out, "\\r")?,
            '\t' => append_output(out, "\\t")?,
            c if (c as u32) < 0x20 => {
                let escaped = format!("\\u{:04x}", c as u32);
                append_output(out, &escaped)?;
            }
            c => append_output_char(out, c)?,
        }
    }

    append_output_char(out, '"')
}

fn unsupported_encode_type() -> RuntimeError {
    RuntimeError::ModuleError(
        "json.encode: type non encodable en JSON (attendu : integer, float, boolean, None, \
             string, array, tuple, ou dict à clés string)"
            .to_string(),
    )
}

// ====================================================================
// DECODE
// ====================================================================

pub fn native_json_decode(args: &[Value]) -> Result<Value, RuntimeError> {
    if args.len() != 1 {
        return Err(RuntimeError::WrongArgumentCount {
            expected: 1,
            found: args.len(),
        });
    }

    // Évite de cloner une chaîne non fiable avant d'en vérifier la taille.
    let chars = {
        let handle = match &args[0] {
            Value::Object(handle) => handle,
            _ => return Err(RuntimeError::TypeError),
        };
        let object = handle.borrow();
        let text = match &*object {
            Object::String(text) => text,
            _ => return Err(RuntimeError::TypeError),
        };

        if text.len() > MAX_JSON_TEXT_BYTES {
            return Err(json_limit_error("decode", MAX_JSON_TEXT_BYTES));
        }

        let mut chars = Vec::new();
        chars
            .try_reserve_exact(text.chars().count())
            .map_err(|_| allocation_error("decode"))?;
        chars.extend(text.chars());
        chars
    };

    let mut parser = JsonParser {
        chars,
        pos: 0,
        depth: 0,
        values_seen: 0,
    };

    let value = parser.parse_value()?;

    parser.skip_whitespace();

    if parser.pos != parser.chars.len() {
        return Err(parser.error("caractères en trop après la valeur JSON"));
    }

    Ok(value)
}

fn push_decoded_char(out: &mut String, character: char) -> Result<(), RuntimeError> {
    let mut encoded = [0_u8; 4];
    let fragment = character.encode_utf8(&mut encoded);
    let new_len = out
        .len()
        .checked_add(fragment.len())
        .filter(|length| *length <= MAX_JSON_TEXT_BYTES)
        .ok_or_else(|| json_limit_error("decode", MAX_JSON_TEXT_BYTES))?;
    out.try_reserve(new_len - out.len())
        .map_err(|_| allocation_error("decode"))?;
    out.push(character);
    Ok(())
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,

    /// Profondeur d'imbrication courante (limitée par `MAX_JSON_DEPTH`).
    depth: usize,
    /// Valeurs déjà analysées, pour borner le nombre de petites allocations.
    values_seen: usize,
}

impl JsonParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let current = self.peek();

        if current.is_some() {
            self.pos += 1;
        }

        current
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }

    fn error(&self, message: &str) -> RuntimeError {
        RuntimeError::ModuleError(format!("json.decode: {message} (position {})", self.pos))
    }

    fn expect(&mut self, expected: char) -> Result<(), RuntimeError> {
        if self.advance() == Some(expected) {
            Ok(())
        } else {
            Err(self.error(&format!("'{expected}' attendu")))
        }
    }

    fn parse_value(&mut self) -> Result<Value, RuntimeError> {
        self.skip_whitespace();

        if self.values_seen >= MAX_JSON_VALUES {
            return Err(self.error("nombre maximal de valeurs JSON dépassé"));
        }
        self.values_seen += 1;

        match self.peek() {
            Some(opening @ ('{' | '[')) => {
                if self.depth >= MAX_JSON_DEPTH {
                    return Err(self.error("imbrication trop profonde"));
                }

                self.depth += 1;

                let result = if opening == '{' {
                    self.parse_object()
                } else {
                    self.parse_array()
                };

                self.depth -= 1;

                result
            }
            Some('"') => Ok(Value::new_string(self.parse_string()?)),
            Some('t') | Some('f') => self.parse_bool(),
            Some('n') => self.parse_null(),
            Some(c) if c == '-' || c.is_ascii_digit() => self.parse_number(),
            _ => Err(self.error("valeur JSON attendue")),
        }
    }

    fn parse_object(&mut self) -> Result<Value, RuntimeError> {
        self.expect('{')?;
        self.skip_whitespace();

        let mut pairs = Vec::new();

        if self.peek() == Some('}') {
            self.advance();
            return Value::try_new_dict(pairs);
        }

        loop {
            self.skip_whitespace();

            let key = self.parse_string()?;

            self.skip_whitespace();
            self.expect(':')?;

            let value = self.parse_value()?;
            pairs
                .try_reserve(1)
                .map_err(|_| allocation_error("decode"))?;
            pairs.push((Value::new_string(key), value));

            self.skip_whitespace();

            match self.advance() {
                Some(',') => continue,
                Some('}') => break,
                _ => return Err(self.error("',' ou '}' attendu")),
            }
        }

        Value::try_new_dict(pairs)
    }

    fn parse_array(&mut self) -> Result<Value, RuntimeError> {
        self.expect('[')?;
        self.skip_whitespace();

        let mut items = Vec::new();

        if self.peek() == Some(']') {
            self.advance();
            return Ok(Value::new_array(items));
        }

        loop {
            let value = self.parse_value()?;
            items
                .try_reserve(1)
                .map_err(|_| allocation_error("decode"))?;
            items.push(value);

            self.skip_whitespace();

            match self.advance() {
                Some(',') => continue,
                Some(']') => break,
                _ => return Err(self.error("',' ou ']' attendu")),
            }
        }

        Ok(Value::new_array(items))
    }

    /// Lit exactement les quatre chiffres hexadécimaux qui suivent `\\u`.
    /// La validation des paires de substituts est effectuée par `parse_string`.
    fn parse_unicode_escape(&mut self) -> Result<u16, RuntimeError> {
        let mut code = 0_u16;

        for _ in 0..4 {
            let digit = self
                .advance()
                .and_then(|character| character.to_digit(16))
                .ok_or_else(|| self.error("échappement \\u invalide"))?;
            code = (code << 4) | digit as u16;
        }

        Ok(code)
    }

    fn parse_string(&mut self) -> Result<String, RuntimeError> {
        self.expect('"')?;

        let mut result = String::new();

        loop {
            match self.advance() {
                None => return Err(self.error("chaîne non terminée")),
                Some('"') => break,

                Some('\\') => match self.advance() {
                    Some('"') => push_decoded_char(&mut result, '"')?,
                    Some('\\') => push_decoded_char(&mut result, '\\')?,
                    Some('/') => push_decoded_char(&mut result, '/')?,
                    Some('b') => push_decoded_char(&mut result, '\u{8}')?,
                    Some('f') => push_decoded_char(&mut result, '\u{c}')?,
                    Some('n') => push_decoded_char(&mut result, '\n')?,
                    Some('r') => push_decoded_char(&mut result, '\r')?,
                    Some('t') => push_decoded_char(&mut result, '\t')?,
                    Some('u') => {
                        let first = self.parse_unicode_escape()?;
                        let scalar = match first {
                            // JSON represents characters outside the BMP as UTF-16 surrogate pairs.
                            0xD800..=0xDBFF => {
                                if self.advance() != Some('\\') || self.advance() != Some('u') {
                                    return Err(
                                        self.error("substitut Unicode haut sans paire \\u valide")
                                    );
                                }

                                let second = self.parse_unicode_escape()?;
                                if !(0xDC00..=0xDFFF).contains(&second) {
                                    return Err(self.error(
                                        "substitut Unicode bas invalide dans la paire \\u",
                                    ));
                                }

                                0x1_0000
                                    + (((first as u32 - 0xD800) << 10) | (second as u32 - 0xDC00))
                            }
                            0xDC00..=0xDFFF => {
                                return Err(self.error("substitut Unicode bas sans substitut haut"));
                            }
                            _ => first as u32,
                        };

                        let character = char::from_u32(scalar)
                            .ok_or_else(|| self.error("code Unicode invalide"))?;
                        push_decoded_char(&mut result, character)?;
                    }
                    _ => return Err(self.error("échappement invalide")),
                },

                Some(c) if c <= '\u{1f}' => {
                    return Err(self.error("caractère de contrôle non échappé dans une chaîne"));
                }

                Some(c) => push_decoded_char(&mut result, c)?,
            }
        }

        Ok(result)
    }

    fn parse_bool(&mut self) -> Result<Value, RuntimeError> {
        if self.chars[self.pos..].starts_with(&['t', 'r', 'u', 'e']) {
            self.pos += 4;
            Ok(Value::Boolean(true))
        } else if self.chars[self.pos..].starts_with(&['f', 'a', 'l', 's', 'e']) {
            self.pos += 5;
            Ok(Value::Boolean(false))
        } else {
            Err(self.error("littéral invalide"))
        }
    }

    fn parse_null(&mut self) -> Result<Value, RuntimeError> {
        if self.chars[self.pos..].starts_with(&['n', 'u', 'l', 'l']) {
            self.pos += 4;
            Ok(Value::None)
        } else {
            Err(self.error("littéral invalide"))
        }
    }

    fn parse_number(&mut self) -> Result<Value, RuntimeError> {
        let start = self.pos;
        let mut is_float = false;

        if self.peek() == Some('-') {
            self.pos += 1;
        }

        match self.peek() {
            Some('0') => {
                self.pos += 1;

                if matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    return Err(self.error("zéro initial interdit dans un nombre JSON"));
                }
            }
            Some('1'..='9') => {
                self.pos += 1;

                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.error("chiffre attendu dans le nombre JSON")),
        }

        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;

            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(self.error("chiffre attendu après le point décimal"));
            }

            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }

        if matches!(self.peek(), Some('e' | 'E')) {
            is_float = true;
            self.pos += 1;

            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }

            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(self.error("chiffre attendu dans l'exposant"));
            }

            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }

        let mut text = String::new();
        text.try_reserve_exact(self.pos - start)
            .map_err(|_| allocation_error("decode"))?;
        for character in &self.chars[start..self.pos] {
            text.push(*character);
        }

        if is_float {
            text.parse::<f64>()
                .map(Value::Float)
                .map_err(|_| self.error("nombre invalide"))
        } else {
            text.parse::<i64>()
                .map(Value::Integer)
                .or_else(|_| text.parse::<f64>().map(Value::Float))
                .map_err(|_| self.error("nombre invalide"))
        }
    }
}

// ====================================================================
// ENREGISTREMENT
// ====================================================================

fn register_one(globals: &mut HashMap<String, Value>, name: &str, function: super::NativeFn) {
    globals.insert(name.to_string(), Value::NativeFunction(function));
}

pub fn register(globals: &mut HashMap<String, Value>) {
    register_one(globals, "json_encode", native_json_encode);
    register_one(globals, "json_decode", native_json_decode);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(value: &str) -> Value {
        Value::new_string(value.to_string())
    }

    #[test]
    fn json_round_trips_nested_values() {
        let value = Value::new_record(vec![
            ("name".to_string(), string("Kastel")),
            (
                "items".to_string(),
                Value::new_array(vec![Value::Integer(1), Value::Boolean(true), Value::None]),
            ),
        ]);

        let encoded = native_json_encode(&[value]).unwrap();
        let encoded_text = encoded.as_string_value().unwrap();
        let decoded = native_json_decode(&[string(&encoded_text)]).unwrap();

        assert_eq!(
            native_json_encode(&[decoded]).unwrap().as_string_value(),
            Some(encoded_text)
        );
    }

    #[test]
    fn json_preserves_integer_and_float_numbers() {
        assert_eq!(
            native_json_decode(&[string("42")]).unwrap(),
            Value::Integer(42)
        );

        match native_json_decode(&[string("-1.25e2")]).unwrap() {
            Value::Float(value) => assert_eq!(value, -125.0),
            other => panic!("nombre flottant attendu, reçu {other:?}"),
        }
    }

    #[test]
    fn json_rejects_invalid_number_shapes() {
        for input in ["-", "01", "1.", "1e", "1e+", "1e-"] {
            assert!(
                native_json_decode(&[string(input)]).is_err(),
                "JSON invalide accepté: {input}"
            );
        }
    }

    #[test]
    fn json_decodes_utf16_surrogate_pairs() {
        let decoded = native_json_decode(&[string(r#""\uD834\uDD1E""#)]).unwrap();
        assert_eq!(decoded.as_string_value().as_deref(), Some("𝄞"));

        let decoded = native_json_decode(&[string(r#""\u00E9""#)]).unwrap();
        assert_eq!(decoded.as_string_value().as_deref(), Some("é"));
    }

    #[test]
    fn json_rejects_unpaired_utf16_surrogates() {
        for input in [r#""\uD834""#, r#""\uDD1E""#, r#""\uD834\u0041""#] {
            assert!(
                native_json_decode(&[string(input)]).is_err(),
                "JSON avec substitut non apparié accepté: {input}"
            );
        }
    }

    #[test]
    fn json_rejects_unescaped_control_characters_and_trailing_data() {
        assert!(native_json_decode(&[string("\"bad\nstring\"")]).is_err());
        assert!(native_json_decode(&[string("true false")]).is_err());
    }

    #[test]
    fn json_decode_rejects_input_over_the_byte_limit() {
        let oversized = "x".repeat(MAX_JSON_TEXT_BYTES + 1);
        let error = native_json_decode(&[string(&oversized)]).unwrap_err();
        assert!(format!("{error}").contains("json.decode"));
        assert!(format!("{error}").contains("limite dépassée"));
    }

    #[test]
    fn json_decode_limits_total_value_count() {
        let mut input = String::from("[");
        input.push_str(&"null,".repeat(MAX_JSON_VALUES));
        input.push_str("null]");
        assert!(native_json_decode(&[string(&input)]).is_err());
    }

    #[test]
    fn json_encode_rejects_output_over_the_byte_limit() {
        let oversized = Value::new_string("x".repeat(MAX_JSON_TEXT_BYTES));
        assert!(native_json_encode(&[oversized]).is_err());
    }

    #[test]
    fn bounded_json_output_rejects_a_fragment_before_appending_it() {
        let mut output = String::from("123");
        assert!(append_bounded(&mut output, "4", 3, "encode").is_err());
        assert_eq!(output, "123");
    }

    #[test]
    fn json_reports_wrong_argument_types_and_arities() {
        assert!(matches!(
            native_json_encode(&[]),
            Err(RuntimeError::WrongArgumentCount { .. })
        ));
        assert!(matches!(
            native_json_decode(&[Value::Integer(1)]),
            Err(RuntimeError::TypeError)
        ));
        assert!(matches!(
            native_json_decode(&[]),
            Err(RuntimeError::WrongArgumentCount { .. })
        ));
    }
}
