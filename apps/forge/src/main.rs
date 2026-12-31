fn main() {
    std::process::exit(engine_forge::kit::main(std::env::args().skip(1).collect()));
}
