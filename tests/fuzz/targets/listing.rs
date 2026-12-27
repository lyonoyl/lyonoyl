#![no_main]

libfuzzer_sys::fuzz_target!(|raw: &[u8]| lyonoyl_lib::fuzzing::a_listing(raw));
