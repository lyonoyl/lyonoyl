#![no_main]

libfuzzer_sys::fuzz_target!(|written: &str| lyonoyl_lib::fuzzing::a_link(written));
