use std::time::Instant;

fn main() -> Result<(), light_engine::error::EngineError> {
    let started = Instant::now();
    for check in light_engine::validation::run()? {
        let mark = if check.passes() { "ok" } else { "FAILED" };
        println!("{:<16} {:<72} {:>8.1e} {:>8.1e} {mark}", check.group, check.name, check.error, check.limit);
    }
    println!("{:.1} s", started.elapsed().as_secs_f64());
    Ok(())
}
