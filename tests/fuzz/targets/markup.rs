#![no_main]

libfuzzer_sys::fuzz_target!(|html: &str| lyonoyl_lib::fuzzing::a_markup(html));
