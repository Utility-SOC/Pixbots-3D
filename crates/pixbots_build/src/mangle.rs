//! Damaged data for the tests: a good JSON file with a few of its values swapped for absurd ones, the same way on every run. The values are
//! mostly of the kind that was there, so that the reader lets them through and the code behind it has to cope.
//! (Tests only; the game's own crate includes this file too.)

use serde_json::{json, Value};

/// A small seeded number stream: the same "random" damage on every run.
pub fn rng(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *seed >> 33
}

/// Every value inside a JSON tree, in a fixed order.
fn count(v: &Value) -> usize {
    1 + match v {
        Value::Array(a) => a.iter().map(count).sum(),
        Value::Object(o) => o.values().map(count).sum(),
        _ => 0,
    }
}

fn nth<'a>(v: &'a mut Value, n: &mut usize) -> Option<&'a mut Value> {
    if *n == 0 {
        return Some(v);
    }
    *n -= 1;
    match v {
        Value::Array(a) => a.iter_mut().find_map(|x| nth(x, n)),
        Value::Object(o) => o.values_mut().find_map(|x| nth(x, n)),
        _ => None,
    }
}

/// `whole` with one to four of its values changed. `words` are the texts that may take a text's place.
pub fn mangled(whole: &Value, words: &[&str], seed: &mut u64) -> Value {
    let values = count(whole);
    let numbers = [0i64, -1, 5, 6, 7, 24, 40, -40, 200, 255, 1000, i32::MAX as i64, i32::MIN as i64, i64::MAX, i64::MIN];
    let others = [json!(1e308), json!([]), json!({}), json!(null), json!([0, 1, 2, 3, 4, 5, 250])];
    let mut v = whole.clone();
    for _ in 0..rng(seed) % 4 + 1 {
        let mut n = rng(seed) as usize % values;
        let r = rng(seed) as usize;
        if let Some(x) = nth(&mut v, &mut n) {
            *x = match x {
                _ if r.is_multiple_of(16) => others[r / 16 % others.len()].clone(),
                Value::Number(_) => json!(numbers[r / 16 % numbers.len()]),
                Value::String(_) => json!(words[r / 16 % words.len()]),
                Value::Bool(b) => json!(!*b),
                Value::Array(a) if !a.is_empty() => {
                    let twice = a[r / 16 % a.len()].clone();
                    a.push(twice);
                    continue;
                }
                _ => continue,
            };
        }
    }
    v
}
