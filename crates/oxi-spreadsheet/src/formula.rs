//! Formule del foglio, come `FormulaEngine` dell'upstream: `=SUM(A1:A10)`,
//! operatori `+ - * / ^ &` e confronti `= <> < > <= >=`, stringhe tra
//! virgolette, `VERO`/`FALSO`, riferimenti `A1`, `$B$2`, intervalli
//! `A1:C3`. Le righe sono quelle dei dati: `A1` è la prima riga sotto
//! l'intestazione. Errori come upstream: `#DIV/0!`, `#REF!` (riferimento
//! circolare), `#ERRORE` (formula non valida).
//!
//! Meglio di upstream: gli errori si propagano (upstream sommava
//! `#DIV/0!` come zero o dava `#ERRORE`), `#NOME?` per una funzione
//! sconosciuta, ogni cella è calcolata una sola volta (memo) e ci sono
//! anche `MEDIAN`, `PRODUCT`, `MOD`, `POWER`, `IFERROR`, `AND`, `OR`,
//! `NOT`, `COUNTIF`, `SUMIF`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Num(f64),
    Text(String),
    Bool(bool),
    Error(&'static str),
}

impl Value {
    fn num(&self) -> f64 {
        match self {
            Self::Num(n) => *n,
            Self::Bool(b) => f64::from(u8::from(*b)),
            Self::Text(t) => number(t).unwrap_or(0.0),
            Self::Error(_) => 0.0,
        }
    }

    fn is_numlike(&self) -> bool {
        match self {
            Self::Num(_) | Self::Bool(_) => true,
            Self::Text(t) => number(t).is_some(),
            Self::Error(_) => false,
        }
    }

    fn truthy(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Num(n) => *n != 0.0,
            Self::Text(t) => match t.to_uppercase().as_str() {
                "TRUE" | "VERO" => true,
                "FALSE" | "FALSO" => false,
                _ => number(t).map_or(!t.is_empty(), |n| n != 0.0),
            },
            Self::Error(_) => false,
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Text(t) => t.clone(),
            other => format(other),
        }
    }
}

/// Numero di una cella: accetta anche la virgola decimale, come upstream.
pub fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    text.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

/// Testo mostrato nella cella (come `_fmt` di upstream).
pub fn format(value: &Value) -> String {
    match value {
        Value::Bool(true) => "VERO".into(),
        Value::Bool(false) => "FALSO".into(),
        Value::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                format!("{}", *n as i64)
            } else {
                let text = format!("{n:.10}");
                let text = text.trim_end_matches('0').trim_end_matches('.');
                if text.len() > 17 {
                    format!("{n:.10e}")
                } else {
                    text.to_string()
                }
            }
        }
        Value::Text(t) => t.clone(),
        Value::Error(e) => (*e).to_string(),
    }
}

/// Lettere della colonna: 0 → A, 25 → Z, 26 → AA.
pub fn column_name(mut index: usize) -> String {
    let mut name = Vec::new();
    index += 1;
    while index > 0 {
        let rem = (index - 1) % 26;
        name.push(b'A' + rem as u8);
        index = (index - 1) / 26;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

/// `B3` → (riga 2, colonna 1), entrambe da zero.
pub fn parse_cell(text: &str) -> Option<(usize, usize)> {
    let text = text.replace('$', "");
    let split = text.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = text.split_at(split);
    if letters.is_empty() || !letters.chars().all(|c| c.is_ascii_alphabetic()) || letters.len() > 3
    {
        return None;
    }
    let row: usize = digits.parse().ok()?;
    if row == 0 {
        return None;
    }
    let col = letters
        .to_ascii_uppercase()
        .bytes()
        .fold(0usize, |acc, b| acc * 26 + usize::from(b - b'A' + 1));
    Some((row - 1, col - 1))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Num(f64),
    Str(String),
    Cell(String),
    Ident(String),
    Op(&'static str),
    Punct(char),
}

/// Sposta i riferimenti di cella della formula di `row_delta` righe e
/// `col_delta` colonne, come il trascinamento della maniglia del foglio:
/// i riferimenti non ancorati cambiano, quelli con `$` restano fissi.
/// I riferimenti che finiscono fuori dal foglio diventano `#REF!`.
#[must_use]
pub fn shift_formula(formula: &str, row_delta: i32, col_delta: i32) -> String {
    if row_delta == 0 && col_delta == 0 {
        return formula.to_string();
    }
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::with_capacity(formula.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let current = chars[i];
        if current == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let inner = chars[i];
                out.push(inner);
                i += 1;
                if inner == '"' {
                    if chars.get(i) == Some(&'"') {
                        out.push('"');
                        i += 1;
                        continue;
                    }
                    break;
                }
            }
            continue;
        }
        let previous_ok = i == 0
            || !(chars[i - 1].is_ascii_alphanumeric() || matches!(chars[i - 1], '_' | '$' | '.'));
        if previous_ok && (current == '$' || current.is_ascii_alphabetic()) {
            let mut j = i;
            let col_absolute = if chars[j] == '$' {
                j += 1;
                true
            } else {
                false
            };
            let letters_start = j;
            while j < chars.len() && chars[j].is_ascii_alphabetic() {
                j += 1;
            }
            let letters = j - letters_start;
            let row_absolute = j < chars.len() && chars[j] == '$';
            if row_absolute {
                j += 1;
            }
            let digits_start = j;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let digits = j - digits_start;
            let boundary_ok = j >= chars.len()
                || !(chars[j].is_ascii_alphanumeric() || matches!(chars[j], '_' | '.' | '$' | '('));
            if (1..=3).contains(&letters) && digits > 0 && boundary_ok {
                let column = chars[letters_start..letters_start + letters]
                    .iter()
                    .fold(0i64, |acc, ch| {
                        acc * 26 + i64::from(ch.to_ascii_uppercase() as u8 - b'A' + 1)
                    })
                    - 1;
                let row_text: String = chars[digits_start..digits_start + digits].iter().collect();
                if let Ok(row) = row_text.parse::<i64>() {
                    let new_col = if col_absolute {
                        column
                    } else {
                        column + i64::from(col_delta)
                    };
                    let new_row = if row_absolute {
                        row
                    } else {
                        row + i64::from(row_delta)
                    };
                    if new_col < 0 || new_row < 1 || new_col >= 16_384 || new_row > 1_048_576 {
                        out.push_str("#REF!");
                    } else {
                        if col_absolute {
                            out.push('$');
                        }
                        out.push_str(&column_name(new_col as usize));
                        if row_absolute {
                            out.push('$');
                        }
                        out.push_str(&new_row.to_string());
                    }
                    i = j;
                    continue;
                }
            }
        }
        out.push(current);
        i += 1;
    }
    out
}

/// Formula non valida (simbolo sconosciuto, stringa non chiusa).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadFormula;

/// Divide la formula (senza `=` iniziale) in simboli.
pub fn tokenize(source: &str) -> Result<Vec<Token>, BadFormula> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '"' {
            let mut text = String::new();
            i += 1;
            loop {
                match chars.get(i) {
                    None => return Err(BadFormula),
                    Some('"') if chars.get(i + 1) == Some(&'"') => {
                        text.push('"');
                        i += 2;
                    }
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some(&other) => {
                        text.push(other);
                        i += 1;
                    }
                }
            }
            tokens.push(Token::Str(text));
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            tokens.push(Token::Num(text.parse().map_err(|_| BadFormula)?));
        } else if c.is_alphabetic() || c == '$' || c == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || matches!(chars[i], '$' | '_' | '.'))
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if parse_cell(&word).is_some() {
                tokens.push(Token::Cell(word.replace('$', "").to_ascii_uppercase()));
            } else {
                tokens.push(Token::Ident(word.to_uppercase()));
            }
        } else {
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            if let Some(op) = ["<>", "<=", ">="].into_iter().find(|op| *op == two) {
                tokens.push(Token::Op(op));
                i += 2;
                continue;
            }
            let op = match c {
                '+' => "+",
                '-' => "-",
                '*' => "*",
                '/' => "/",
                '^' => "^",
                '&' => "&",
                '=' => "=",
                '<' => "<",
                '>' => ">",
                '%' => "%",
                '(' | ')' | ',' | ';' | ':' => {
                    tokens.push(Token::Punct(c));
                    i += 1;
                    continue;
                }
                _ => return Err(BadFormula),
            };
            tokens.push(Token::Op(op));
            i += 1;
        }
    }
    Ok(tokens)
}

/// Argomento di funzione: un valore o i valori di un intervallo.
enum Arg {
    One(Value),
    Many(Vec<Value>),
}

impl Arg {
    fn flat(args: &[Arg]) -> Vec<&Value> {
        args.iter()
            .flat_map(|arg| match arg {
                Arg::One(v) => std::slice::from_ref(v).iter(),
                Arg::Many(vs) => vs.iter(),
            })
            .collect()
    }

    fn one(&self) -> Value {
        match self {
            Arg::One(v) => v.clone(),
            Arg::Many(vs) => vs.first().cloned().unwrap_or(Value::Text(String::new())),
        }
    }
}

const MAX_DEPTH: usize = 400;

/// Valuta le formule di una tabella di dati (senza intestazione).
pub struct Engine<'a> {
    rows: &'a [Vec<String>],
    memo: RefCell<HashMap<(usize, usize), Value>>,
    visiting: RefCell<HashSet<(usize, usize)>>,
}

struct Parser<'e, 'a> {
    engine: &'e Engine<'a>,
    tokens: Vec<Token>,
    pos: usize,
}

type Parsed = Result<Value, &'static str>;

impl<'a> Engine<'a> {
    pub fn new(rows: &'a [Vec<String>]) -> Self {
        Self {
            rows,
            memo: RefCell::new(HashMap::new()),
            visiting: RefCell::new(HashSet::new()),
        }
    }

    /// Testo da mostrare nella cella: il valore calcolato per le formule.
    pub fn display(&self, row: usize, col: usize) -> String {
        format(&self.value(row, col))
    }

    pub fn value(&self, row: usize, col: usize) -> Value {
        let raw = self
            .rows
            .get(row)
            .and_then(|r| r.get(col))
            .map_or("", String::as_str);
        let Some(formula) = raw.strip_prefix('=') else {
            return match number(raw) {
                Some(n) => Value::Num(n),
                None => Value::Text(raw.to_string()),
            };
        };
        if let Some(value) = self.memo.borrow().get(&(row, col)) {
            return value.clone();
        }
        // Ciclo o catena troppo profonda (upstream: limite di ricorsione).
        if self.visiting.borrow().len() >= MAX_DEPTH
            || !self.visiting.borrow_mut().insert((row, col))
        {
            return Value::Error("#REF!");
        }
        let value = self.evaluate(formula);
        self.visiting.borrow_mut().remove(&(row, col));
        self.memo.borrow_mut().insert((row, col), value.clone());
        value
    }

    /// Valuta una formula senza `=`, nel contesto di questa tabella.
    pub fn evaluate(&self, formula: &str) -> Value {
        let Ok(tokens) = tokenize(formula) else {
            return Value::Error("#ERRORE");
        };
        let mut parser = Parser {
            engine: self,
            tokens,
            pos: 0,
        };
        match parser.expr() {
            Ok(value) if parser.pos == parser.tokens.len() => value,
            Ok(_) => Value::Error("#ERRORE"),
            Err(error) => Value::Error(error),
        }
    }
}

fn check(value: Value) -> Parsed {
    match value {
        Value::Error(e) => Err(e),
        other => Ok(other),
    }
}

impl Parser<'_, '_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn eat_op(&mut self, ops: &[&'static str]) -> Option<&'static str> {
        if let Some(Token::Op(op)) = self.peek()
            && ops.contains(op)
        {
            let op = *op;
            self.pos += 1;
            return Some(op);
        }
        None
    }

    fn eat_punct(&mut self, c: char) -> bool {
        if self.peek() == Some(&Token::Punct(c)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Parsed {
        let left = self.concat()?;
        let Some(op) = self.eat_op(&["=", "<>", "<", ">", "<=", ">="]) else {
            return Ok(left);
        };
        let right = self.concat()?;
        let ordering = if left.is_numlike() && right.is_numlike() {
            left.num().partial_cmp(&right.num())
        } else {
            Some(left.text().to_lowercase().cmp(&right.text().to_lowercase()))
        };
        let Some(ordering) = ordering else {
            return Err("#ERRORE");
        };
        use std::cmp::Ordering::{Equal, Greater, Less};
        Ok(Value::Bool(match op {
            "=" => ordering == Equal,
            "<>" => ordering != Equal,
            "<" => ordering == Less,
            ">" => ordering == Greater,
            "<=" => ordering != Greater,
            _ => ordering != Less,
        }))
    }

    fn concat(&mut self) -> Parsed {
        let mut left = self.add()?;
        while self.eat_op(&["&"]).is_some() {
            let right = self.add()?;
            left = Value::Text(left.text() + &right.text());
        }
        Ok(left)
    }

    fn add(&mut self) -> Parsed {
        let mut left = self.mul()?;
        while let Some(op) = self.eat_op(&["+", "-"]) {
            let right = self.mul()?;
            left = Value::Num(if op == "+" {
                left.num() + right.num()
            } else {
                left.num() - right.num()
            });
        }
        Ok(left)
    }

    fn mul(&mut self) -> Parsed {
        let mut left = self.unary()?;
        while let Some(op) = self.eat_op(&["*", "/"]) {
            let right = self.unary()?;
            left = if op == "*" {
                Value::Num(left.num() * right.num())
            } else if right.num() == 0.0 {
                return Err("#DIV/0!");
            } else {
                Value::Num(left.num() / right.num())
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Parsed {
        if self.eat_op(&["-"]).is_some() {
            return Ok(Value::Num(-self.power()?.num()));
        }
        if self.eat_op(&["+"]).is_some() {
            return Ok(Value::Num(self.power()?.num()));
        }
        self.power()
    }

    fn power(&mut self) -> Parsed {
        let base = self.percent()?;
        if self.eat_op(&["^"]).is_some() {
            let exponent = self.percent()?;
            let result = base.num().powf(exponent.num());
            return if result.is_finite() {
                Ok(Value::Num(result))
            } else {
                Err("#ERRORE")
            };
        }
        Ok(base)
    }

    fn percent(&mut self) -> Parsed {
        let value = self.primary()?;
        if self.eat_op(&["%"]).is_some() {
            return Ok(Value::Num(value.num() / 100.0));
        }
        Ok(value)
    }

    fn primary(&mut self) -> Parsed {
        let Some(token) = self.peek().cloned() else {
            return Err("#ERRORE");
        };
        self.pos += 1;
        match token {
            Token::Num(n) => Ok(Value::Num(n)),
            Token::Str(s) => Ok(Value::Text(s)),
            Token::Cell(cell) => {
                if self.peek() == Some(&Token::Punct(':')) {
                    // Un intervallo fuori da una funzione vale la prima cella.
                    let values = self.range_from(&cell)?;
                    return check(
                        values
                            .into_iter()
                            .next()
                            .unwrap_or(Value::Text(String::new())),
                    );
                }
                let (row, col) = parse_cell(&cell).ok_or("#REF!")?;
                check(self.engine.value(row, col))
            }
            Token::Punct('(') => {
                let value = self.expr()?;
                if !self.eat_punct(')') {
                    return Err("#ERRORE");
                }
                Ok(value)
            }
            Token::Ident(name) => {
                if self.eat_punct('(') {
                    let args = self.args()?;
                    return call(&name, &args);
                }
                match name.as_str() {
                    "TRUE" | "VERO" => Ok(Value::Bool(true)),
                    "FALSE" | "FALSO" => Ok(Value::Bool(false)),
                    _ => Err("#NOME?"),
                }
            }
            _ => Err("#ERRORE"),
        }
    }

    fn range_from(&mut self, first: &str) -> Result<Vec<Value>, &'static str> {
        self.pos += 1; // ':'
        let Some(Token::Cell(last)) = self.peek().cloned() else {
            return Err("#ERRORE");
        };
        self.pos += 1;
        let (r1, c1) = parse_cell(first).ok_or("#REF!")?;
        let (r2, c2) = parse_cell(&last).ok_or("#REF!")?;
        let mut values = Vec::new();
        // Le celle oltre la tabella sono vuote: si fermano alla fine dei dati.
        let last_row = r1.max(r2).min(self.engine.rows.len().saturating_sub(1));
        for row in r1.min(r2)..=last_row {
            for col in c1.min(c2)..=c1.max(c2) {
                let value = self.engine.value(row, col);
                if let Value::Error(e) = value {
                    return Err(e);
                }
                values.push(value);
            }
        }
        Ok(values)
    }

    fn args(&mut self) -> Result<Vec<Arg>, &'static str> {
        let mut args = Vec::new();
        if self.eat_punct(')') {
            return Ok(args);
        }
        loop {
            let is_range = matches!(
                (self.tokens.get(self.pos), self.tokens.get(self.pos + 1)),
                (Some(Token::Cell(_)), Some(Token::Punct(':')))
            ) && matches!(
                self.tokens.get(self.pos + 3),
                None | Some(Token::Punct(',' | ';' | ')'))
            );
            if is_range {
                let Some(Token::Cell(first)) = self.peek().cloned() else {
                    unreachable!()
                };
                self.pos += 1;
                args.push(Arg::Many(self.range_from(&first)?));
            } else {
                // IFERROR deve vedere l'errore del primo argomento.
                match self.expr() {
                    Ok(value) => args.push(Arg::One(value)),
                    Err(error) => args.push(Arg::One(Value::Error(error))),
                }
            }
            if self.eat_punct(',') || self.eat_punct(';') {
                continue;
            }
            if self.eat_punct(')') {
                return Ok(args);
            }
            return Err("#ERRORE");
        }
    }
}

fn criterion(values: &Value, rule: &Value) -> bool {
    let rule_text = rule.text();
    let (op, operand) = ["<>", "<=", ">=", "<", ">", "="]
        .into_iter()
        .find_map(|op| {
            rule_text
                .strip_prefix(op)
                .map(|rest| (op, rest.to_string()))
        })
        .unwrap_or(("=", rule_text.clone()));
    let ordering = match (number(&operand), values.is_numlike()) {
        (Some(n), true) => values.num().partial_cmp(&n),
        _ => Some(values.text().to_lowercase().cmp(&operand.to_lowercase())),
    };
    let Some(ordering) = ordering else {
        return false;
    };
    use std::cmp::Ordering::{Equal, Greater, Less};
    match op {
        "<>" => ordering != Equal,
        "<=" => ordering != Greater,
        ">=" => ordering != Less,
        "<" => ordering == Less,
        ">" => ordering == Greater,
        _ => ordering == Equal,
    }
}

fn call(name: &str, args: &[Arg]) -> Parsed {
    // Solo IFERROR accetta un argomento in errore.
    if name == "IFERROR" {
        let first = args
            .first()
            .map(Arg::one)
            .unwrap_or(Value::Error("#ERRORE"));
        return Ok(match first {
            Value::Error(_) => args
                .get(1)
                .map(Arg::one)
                .unwrap_or(Value::Text(String::new())),
            other => other,
        });
    }
    for arg in args {
        if let Arg::One(Value::Error(e)) = arg {
            return Err(e);
        }
    }
    let flat = Arg::flat(args);
    let nums = || flat.iter().filter(|v| v.is_numlike()).map(|v| v.num());
    let arg = |i: usize| args.get(i).map(Arg::one);
    let text = |i: usize| arg(i).map(|v| v.text()).unwrap_or_default();
    let int = |i: usize| arg(i).map_or(0, |v| v.num() as i64);
    Ok(match name {
        "SUM" => Value::Num(nums().sum()),
        "AVERAGE" | "AVG" => {
            let values: Vec<f64> = nums().collect();
            Value::Num(if values.is_empty() {
                0.0
            } else {
                values.iter().sum::<f64>() / values.len() as f64
            })
        }
        "MIN" => Value::Num(nums().reduce(f64::min).unwrap_or(0.0)),
        "MAX" => Value::Num(nums().reduce(f64::max).unwrap_or(0.0)),
        "COUNT" => Value::Num(nums().count() as f64),
        "COUNTA" => Value::Num(
            flat.iter()
                .filter(|v| !matches!(v, Value::Text(t) if t.is_empty()))
                .count() as f64,
        ),
        "MEDIAN" => {
            let mut values: Vec<f64> = nums().collect();
            if values.is_empty() {
                return Ok(Value::Num(0.0));
            }
            values.sort_by(f64::total_cmp);
            let mid = values.len() / 2;
            Value::Num(if values.len().is_multiple_of(2) {
                (values[mid - 1] + values[mid]) / 2.0
            } else {
                values[mid]
            })
        }
        "PRODUCT" => Value::Num(nums().product()),
        "IF" => {
            let condition = arg(0).ok_or("#ERRORE")?;
            if condition.truthy() {
                arg(1).unwrap_or(Value::Bool(true))
            } else {
                arg(2).unwrap_or(Value::Bool(false))
            }
        }
        "AND" => Value::Bool(flat.iter().all(|v| v.truthy())),
        "OR" => Value::Bool(flat.iter().any(|v| v.truthy())),
        "NOT" => Value::Bool(!arg(0).ok_or("#ERRORE")?.truthy()),
        "ABS" => Value::Num(arg(0).map_or(0.0, |v| v.num().abs())),
        "ROUND" => {
            let factor = 10f64.powi(int(1) as i32);
            Value::Num((arg(0).map_or(0.0, |v| v.num()) * factor).round() / factor)
        }
        "SQRT" => {
            let n = arg(0).map_or(0.0, |v| v.num());
            if n < 0.0 {
                return Err("#ERRORE");
            }
            Value::Num(n.sqrt())
        }
        "INT" => Value::Num(arg(0).map_or(0.0, |v| v.num().trunc())),
        "MOD" => {
            let d = arg(1).map_or(0.0, |v| v.num());
            if d == 0.0 {
                return Err("#DIV/0!");
            }
            let n = arg(0).map_or(0.0, |v| v.num());
            Value::Num(n - d * (n / d).floor())
        }
        "POWER" => Value::Num(
            arg(0)
                .map_or(0.0, |v| v.num())
                .powf(arg(1).map_or(1.0, |v| v.num())),
        ),
        "LEN" => Value::Num(text(0).chars().count() as f64),
        "CONCAT" | "CONCATENATE" => Value::Text(flat.iter().map(|v| v.text()).collect()),
        "UPPER" => Value::Text(text(0).to_uppercase()),
        "LOWER" => Value::Text(text(0).to_lowercase()),
        "TRIM" => Value::Text(text(0).trim().to_string()),
        "LEFT" => {
            let n = if args.len() > 1 {
                int(1).max(0) as usize
            } else {
                1
            };
            Value::Text(text(0).chars().take(n).collect())
        }
        "RIGHT" => {
            let s: Vec<char> = text(0).chars().collect();
            let n = if args.len() > 1 {
                int(1).max(0) as usize
            } else {
                1
            };
            Value::Text(s[s.len().saturating_sub(n)..].iter().collect())
        }
        "MID" => {
            if args.len() < 3 {
                return Ok(Value::Text(String::new()));
            }
            let start = (int(1) - 1).max(0) as usize;
            Value::Text(
                text(0)
                    .chars()
                    .skip(start)
                    .take(int(2).max(0) as usize)
                    .collect(),
            )
        }
        "COUNTIF" | "SUMIF" => {
            let Some(Arg::Many(range)) = args.first() else {
                return Err("#ERRORE");
            };
            let rule = arg(1).ok_or("#ERRORE")?;
            let sum_range = match args.get(2) {
                Some(Arg::Many(values)) => values,
                _ => range,
            };
            let hits = range
                .iter()
                .enumerate()
                .filter(|(_, v)| criterion(v, &rule));
            if name == "COUNTIF" {
                Value::Num(hits.count() as f64)
            } else {
                Value::Num(
                    hits.filter_map(|(i, _)| sum_range.get(i))
                        .filter(|v| v.is_numlike())
                        .map(Value::num)
                        .sum(),
                )
            }
        }
        _ => return Err("#NOME?"),
    })
}

/// Funzioni del menu «fx ▾», come `_FORMULA_MENU` di upstream (più le nostre).
/// Funzione del menu: etichetta, testo inserito, descrizione.
pub type MenuItem = (&'static str, &'static str, &'static str);

pub const MENU: [(&str, &[MenuItem]); 3] = [
    (
        "Matematica",
        &[
            ("SUM(range)", "=SUM(", "Somma tutti i valori nel range"),
            ("AVERAGE(range)", "=AVERAGE(", "Media aritmetica dei valori"),
            ("MIN(range)", "=MIN(", "Valore minimo nel range"),
            ("MAX(range)", "=MAX(", "Valore massimo nel range"),
            (
                "COUNT(range)",
                "=COUNT(",
                "Conta le celle con valore numerico",
            ),
            ("COUNTA(range)", "=COUNTA(", "Conta le celle non vuote"),
            ("MEDIAN(range)", "=MEDIAN(", "Valore centrale"),
            ("PRODUCT(range)", "=PRODUCT(", "Prodotto dei valori"),
            (
                "SUMIF(range, criterio)",
                "=SUMIF(",
                "Somma le celle che rispettano il criterio",
            ),
            (
                "COUNTIF(range, criterio)",
                "=COUNTIF(",
                "Conta le celle che rispettano il criterio",
            ),
            ("ABS(n)", "=ABS(", "Valore assoluto"),
            ("ROUND(n, dec)", "=ROUND(", "Arrotonda a n cifre decimali"),
            ("SQRT(n)", "=SQRT(", "Radice quadrata"),
            ("INT(n)", "=INT(", "Parte intera (tronca verso zero)"),
            ("MOD(n, d)", "=MOD(", "Resto della divisione"),
            ("POWER(n, e)", "=POWER(", "Potenza"),
        ],
    ),
    (
        "Testo",
        &[
            ("LEN(testo)", "=LEN(", "Numero di caratteri della stringa"),
            ("CONCAT(a, b, …)", "=CONCAT(", "Unisce due o più stringhe"),
            ("UPPER(testo)", "=UPPER(", "Converte in MAIUSCOLO"),
            ("LOWER(testo)", "=LOWER(", "Converte in minuscolo"),
            ("TRIM(testo)", "=TRIM(", "Rimuove spazi iniziali e finali"),
            ("LEFT(testo, n)", "=LEFT(", "Primi n caratteri da sinistra"),
            ("RIGHT(testo, n)", "=RIGHT(", "Ultimi n caratteri da destra"),
            (
                "MID(testo, start, n)",
                "=MID(",
                "Sottostringa: n caratteri da posizione start",
            ),
        ],
    ),
    (
        "Logica",
        &[
            (
                "IF(cond, vero, falso)",
                "=IF(",
                "Se cond è vera restituisce vero, altrimenti falso",
            ),
            (
                "IFERROR(valore, alternativa)",
                "=IFERROR(",
                "Alternativa se il valore è un errore",
            ),
            ("AND(a, b, …)", "=AND(", "Vero se tutti sono veri"),
            ("OR(a, b, …)", "=OR(", "Vero se almeno uno è vero"),
            ("NOT(a)", "=NOT(", "Negazione"),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(data: &[&[&str]]) -> Vec<Vec<String>> {
        data.iter()
            .map(|r| r.iter().map(|c| (*c).to_string()).collect())
            .collect()
    }

    #[test]
    fn cells_and_columns() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(parse_cell("B3"), Some((2, 1)));
        assert_eq!(parse_cell("$AA$10"), Some((9, 26)));
        assert_eq!(parse_cell("A0"), None);
        assert_eq!(parse_cell("SUM"), None);
    }

    #[test]
    fn arithmetic_functions_and_formatting() {
        let data = rows(&[
            &["10", "2,5", "=A1+B1", "=SUM(A1:B3)"],
            &["20", "x", "=A2/0", "=AVERAGE(A1:A3)"],
            &["30", "", "=C1*2", "=IF(A1>5,\"grande\",\"piccolo\")"],
        ]);
        let engine = Engine::new(&data);
        assert_eq!(engine.display(0, 2), "12.5");
        assert_eq!(engine.display(0, 3), "62.5", "il testo non conta");
        assert_eq!(engine.display(1, 2), "#DIV/0!");
        assert_eq!(engine.display(1, 3), "20");
        assert_eq!(engine.display(2, 2), "25");
        assert_eq!(engine.display(2, 3), "grande");
        assert_eq!(engine.evaluate("2^3*-1"), Value::Num(-8.0));
        assert_eq!(engine.evaluate("-2^2"), Value::Num(-4.0), "come upstream");
        assert_eq!(engine.evaluate("\"a\"&\"b\"&1"), Value::Text("ab1".into()));
        assert_eq!(engine.evaluate("1/3").clone(), Value::Num(1.0 / 3.0));
        assert_eq!(format(&engine.evaluate("1/3")), "0.3333333333");
        assert_eq!(format(&engine.evaluate("A1>5")), "VERO");
        assert_eq!(format(&engine.evaluate("ROUND(2.345;2)")), "2.35");
        assert_eq!(format(&engine.evaluate("MID(\"abcdef\",2,3)")), "bcd");
        assert_eq!(format(&engine.evaluate("LEFT(\"abc\")")), "a");
        assert_eq!(format(&engine.evaluate("RIGHT(\"abc\",2)")), "bc");
        assert_eq!(
            format(&engine.evaluate("CONCAT(A1,\" \",B1)")),
            "10 2.5",
            "upstream dava 10.0 2.5"
        );
        assert_eq!(format(&engine.evaluate("MEDIAN(A1:A3)")), "20");
        assert_eq!(format(&engine.evaluate("COUNTIF(A1:A3,\">15\")")), "2");
        assert_eq!(format(&engine.evaluate("SUMIF(A1:A3,\">15\")")), "50");
        assert_eq!(format(&engine.evaluate("50%")), "0.5");
        assert_eq!(format(&engine.evaluate("MOD(-7,3)")), "2");
    }

    #[test]
    fn errors_propagate_and_cycles_are_caught() {
        let data = rows(&[&[
            "=B1",
            "=A1",
            "=A2/0",
            "=SUM(C1:C1)+1",
            "=IFERROR(C1,\"ok\")",
        ]]);
        let engine = Engine::new(&data);
        assert_eq!(engine.display(0, 0), "#REF!");
        assert_eq!(
            engine.display(0, 3),
            "#DIV/0!",
            "upstream ignorava l'errore"
        );
        assert_eq!(engine.display(0, 4), "ok");
        assert_eq!(engine.evaluate("NONESISTE(1)"), Value::Error("#NOME?"));
        assert_eq!(engine.evaluate("1+"), Value::Error("#ERRORE"));
        assert_eq!(engine.evaluate("(1"), Value::Error("#ERRORE"));
        assert_eq!(engine.evaluate("\"aperta"), Value::Error("#ERRORE"));
    }

    #[test]
    fn shifting_formulas_respects_anchors_ranges_and_strings() {
        assert_eq!(shift_formula("=A1+B1*2", 2, 0), "=A3+B3*2");
        assert_eq!(shift_formula("=SUM(A1:B2)", 0, 1), "=SUM(B1:C2)");
        assert_eq!(shift_formula("=$A$1+A$1+$A1", 3, 2), "=$A$1+C$1+$A4");
        assert_eq!(
            shift_formula("=IF(A1=\"A1\",B1,C1)", 1, 1),
            "=IF(B2=\"A1\",C2,D2)"
        );
        assert_eq!(shift_formula("=LOG10(A1)", 1, 0), "=LOG10(A2)");
        assert_eq!(shift_formula("=A1", 0, -1), "=#REF!");
        assert_eq!(shift_formula("=A1", 0, 0), "=A1");
    }

    #[test]
    fn a_long_chain_is_evaluated_once() {
        let mut data = vec![vec!["1".to_string()]];
        for i in 1..2000 {
            data.push(vec![format!("=A{i}+1")]);
        }
        let engine = Engine::new(&data);
        for row in 0..2000 {
            let _ = engine.value(row, 0);
        }
        assert_eq!(engine.display(1999, 0), "2000");
    }
}
