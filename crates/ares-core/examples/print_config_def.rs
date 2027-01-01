//! Dump the generated PrintConfigDef JSON export to stdout.

fn main() {
    std::io::Write::write_all(&mut std::io::stdout(), ares_core::print_config_def_json())
        .expect("stdout");
}
