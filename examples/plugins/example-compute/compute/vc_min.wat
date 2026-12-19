;; FICTIONAL example compute module. Source of compute/vc_min.wasm (built with the `wat` crate).
;; It stands in for a company algorithm: it ignores its input and answers a fixed minimum design
;; cruise speed of 60 m/s as {"outputs":{"vc_min_ms":60}}.
(module
  (memory (export "memory") 1 1)
  (data (i32.const 1024) "{\"outputs\":{\"vc_min_ms\":60}}")
  ;; The input is written at a fixed spot (2048), clear of the answer.
  (func (export "alloc") (param i32) (result i32) (i32.const 2048))
  (func (export "compute") (param $ptr i32) (param $len i32) (result i64)
    ;; answer is 28 bytes at 1024: (1024 << 32) | 28
    (i64.const 4398046511132)))
