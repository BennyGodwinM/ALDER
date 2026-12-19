//! Tier 3: run a plugin's sandboxed WebAssembly `compute` module (interpreter: wasmi).
//!
//! The module imports nothing, so it cannot reach files, the network or the clock. Each call
//! gets a fuel (instruction) budget and a memory cap, and runs in a fresh instance, so results
//! depend only on the inputs.

use crate::model::ComputeDecl;
use std::collections::BTreeMap;
use wasmi::{Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

pub const DEFAULT_FUEL: u64 = 5_000_000;
pub const MAX_FUEL: u64 = 100_000_000;
pub const DEFAULT_MEMORY_KIB: u32 = 4096;
pub const MAX_MEMORY_KIB: u32 = 65_536;
/// Largest JSON message in or out (bytes).
const MAX_JSON: usize = 1 << 20;

pub fn fuel_of(d: &ComputeDecl) -> u64 {
    d.fuel.unwrap_or(DEFAULT_FUEL)
}

pub fn memory_kib_of(d: &ComputeDecl) -> u32 {
    d.memory_kib.unwrap_or(DEFAULT_MEMORY_KIB)
}

/// Check a module without running it: it parses, imports nothing and has the expected exports.
pub fn check_module(d: &ComputeDecl, wasm: &[u8]) -> Result<(), String> {
    let engine = Engine::default();
    let m =
        Module::new(&engine, wasm).map_err(|e| format!("not a valid WebAssembly module: {e}"))?;
    if let Some(i) = m.imports().next() {
        return Err(format!(
            "the module imports '{}.{}'; compute modules may not import anything",
            i.module(),
            i.name()
        ));
    }
    for name in ["memory", "alloc", "compute"] {
        if m.get_export(name).is_none() {
            return Err(format!("the module does not export '{name}'"));
        }
    }
    let _ = d;
    Ok(())
}

/// Run `compute` once. `inputs` are SI base values by name; the result is the output values by
/// declared output id. Errors say what went wrong (trap, out of fuel, bad JSON, missing output).
pub fn run(
    d: &ComputeDecl,
    wasm: &[u8],
    inputs: &BTreeMap<String, f64>,
) -> Result<BTreeMap<String, f64>, String> {
    let mut cfg = wasmi::Config::default();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg);
    let module =
        Module::new(&engine, wasm).map_err(|e| format!("not a valid WebAssembly module: {e}"))?;
    if module.imports().next().is_some() {
        return Err("the module has imports, which are not allowed".into());
    }
    let limits = StoreLimitsBuilder::new()
        .memory_size(memory_kib_of(d).min(MAX_MEMORY_KIB) as usize * 1024)
        .table_elements(10_000)
        .instances(1)
        .memories(1)
        .tables(1)
        .build();
    let mut store: Store<StoreLimits> = Store::new(&engine, limits);
    store.limiter(|l| l);
    store
        .set_fuel(fuel_of(d).min(MAX_FUEL))
        .map_err(|e| e.to_string())?;
    let linker: Linker<StoreLimits> = Linker::new(&engine);
    let inst = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| format!("cannot start the module: {e}"))?;
    let mem = inst
        .get_memory(&store, "memory")
        .ok_or("the module does not export 'memory'")?;
    let alloc = inst
        .get_typed_func::<i32, i32>(&store, "alloc")
        .map_err(|e| format!("'alloc' must be (i32) -> i32: {e}"))?;
    let compute = inst
        .get_typed_func::<(i32, i32), i64>(&store, "compute")
        .map_err(|e| format!("'compute' must be (i32, i32) -> i64: {e}"))?;
    let msg =
        serde_json::to_vec(&serde_json::json!({ "inputs": inputs })).map_err(|e| e.to_string())?;
    if msg.len() > MAX_JSON {
        return Err("inputs are too large".into());
    }
    let trap = |what: &str, e: wasmi::Error| {
        let s = e.to_string();
        if s.to_lowercase().contains("fuel") {
            format!("{what}: ran out of its instruction budget ({} units); raise 'fuel' in [[compute]] or simplify the module", fuel_of(d))
        } else {
            format!("{what}: {s}")
        }
    };
    let ptr = alloc
        .call(&mut store, msg.len() as i32)
        .map_err(|e| trap("alloc failed", e))?;
    mem.write(&mut store, ptr as u32 as usize, &msg)
        .map_err(|_| "alloc returned a pointer outside the module's memory".to_string())?;
    let packed = compute
        .call(&mut store, (ptr, msg.len() as i32))
        .map_err(|e| trap("compute failed", e))? as u64;
    let (op, ol) = ((packed >> 32) as usize, (packed & 0xffff_ffff) as usize);
    if ol > MAX_JSON {
        return Err("the module's answer is too large".into());
    }
    let mut out = vec![0u8; ol];
    mem.read(&store, op, &mut out)
        .map_err(|_| "the module returned a range outside its memory".to_string())?;
    let v: serde_json::Value = serde_json::from_slice(&out)
        .map_err(|e| format!("the module's answer is not valid JSON: {e}"))?;
    let o = v
        .get("outputs")
        .and_then(|o| o.as_object())
        .ok_or("the answer needs an \"outputs\" object")?;
    let mut res = BTreeMap::new();
    for decl in &d.outputs {
        let x = o
            .get(&decl.id)
            .and_then(|x| x.as_f64())
            .ok_or_else(|| format!("the answer lacks a number for output '{}'", decl.id))?;
        if !x.is_finite() {
            return Err(format!("output '{}' is not finite", decl.id));
        }
        res.insert(decl.id.clone(), x);
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ComputeOutput;

    fn decl(fuel: Option<u64>) -> ComputeDecl {
        ComputeDecl {
            id: "t".into(),
            module: "m.wasm".into(),
            source: None,
            clause: "1".into(),
            cite: "c".into(),
            inputs: vec![],
            outputs: vec![ComputeOutput {
                id: "k".into(),
                unit: "1".into(),
            }],
            fuel,
            memory_kib: Some(128),
        }
    }

    /// A module answering a fixed JSON string, with extra top-level items spliced in.
    fn module(answer: &str, extra: &str, body: &str) -> Vec<u8> {
        let esc = answer.replace('"', "\\\"");
        let packed = (1024u64 << 32) | answer.len() as u64;
        wat::parse_str(format!(
            r#"(module {extra}
              (memory (export "memory") 1 2)
              (data (i32.const 1024) "{esc}")
              (func (export "alloc") (param i32) (result i32) (i32.const 2048))
              (func (export "compute") (param i32 i32) (result i64) {body} (i64.const {packed})))"#
        ))
        .unwrap()
    }

    #[test]
    fn fixed_answer_round_trips() {
        let w = module(r#"{"outputs":{"k":2.5}}"#, "", "");
        let r = run(&decl(None), &w, &BTreeMap::new()).unwrap();
        assert_eq!(r["k"], 2.5);
        check_module(&decl(None), &w).unwrap();
    }

    #[test]
    fn endless_loop_runs_out_of_fuel() {
        let w = module(r#"{"outputs":{"k":1}}"#, "", "(loop $l (br $l))");
        let e = run(&decl(Some(10_000)), &w, &BTreeMap::new()).unwrap_err();
        assert!(e.contains("instruction budget"), "{e}");
    }

    #[test]
    fn imports_are_refused() {
        let w = module(
            r#"{"outputs":{"k":1}}"#,
            r#"(import "env" "clock" (func (result i32)))"#,
            "",
        );
        assert!(check_module(&decl(None), &w)
            .unwrap_err()
            .contains("imports"));
        assert!(run(&decl(None), &w, &BTreeMap::new()).is_err());
    }

    #[test]
    fn memory_over_the_cap_cannot_be_grown() {
        // cap is 128 KiB = 2 pages; the module tries to grow by 5 pages and traps if it succeeds.
        let w = module(
            r#"{"outputs":{"k":1}}"#,
            "",
            "(if (i32.ne (memory.grow (i32.const 5)) (i32.const -1)) (then unreachable))",
        );
        run(&decl(None), &w, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn bad_answers_are_reported() {
        for (ans, want) in [
            ("not json", "not valid JSON"),
            (r#"{"outputs":{}}"#, "lacks a number"),
            (r#"{"outputs":{"k":"x"}}"#, "lacks a number"),
        ] {
            let e = run(&decl(None), &module(ans, "", ""), &BTreeMap::new()).unwrap_err();
            assert!(e.contains(want), "{ans}: {e}");
        }
    }

    #[test]
    fn garbage_is_not_a_module() {
        assert!(check_module(&decl(None), b"hello").is_err());
    }
}
