//! SkyEQ's Windows set-up from a terminal, for the sound check in CI
//! (card R-17). The window does the same through its elevated self.
//!
//! - `effect --set-up-effect` and `effect --remove-effect`: as the window.
//! - `effect seed NAME=VALUE …`: writes values into every output's effect
//!   settings, as a driver would have them.
//! - `effect clear NAME …`: deletes those values again.
//! - `effect watch SECONDS on|set-up`: turns System-wide on, and prints
//!   what the window would be told.

#[cfg(windows)]
fn main() {
    use skyeq_backend_api::host::Report;
    use skyeq_backend_apo::plan::Value;
    use skyeq_backend_apo::{setup, system};
    use std::time::{Duration, Instant};

    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = setup::run_errand(args.iter().cloned()) {
        let said =
            skyeq_backend_apo::steps::from_exit(u32::from_ne_bytes(code.to_ne_bytes()), |n| {
                format!("error {n}")
            });
        println!("{}", said.err().unwrap_or_else(|| "done".to_owned()));
        std::process::exit(code);
    }
    match args.split_first() {
        Some((what, values)) if what == "seed" => {
            println!("rights: {:?}", setup::permit());
            let outcome = setup::change_outputs(|before| {
                let mut after = before.clone();
                for pair in values {
                    let Some((name, value)) = pair.split_once('=') else {
                        continue;
                    };
                    let value = match value.split_once(':') {
                        Some(("list", ids)) => {
                            Value::List(ids.split(';').map(str::to_owned).collect())
                        }
                        Some(("number", n)) => Value::Number(n.parse().unwrap_or(0)),
                        _ => Value::Text(value.to_owned()),
                    };
                    after.insert(name.to_ascii_lowercase(), value);
                }
                after
            });
            println!("seeded: {outcome:?}");
        }
        Some((what, names)) if what == "clear" => {
            println!("rights: {:?}", setup::permit());
            let outcome = setup::change_outputs(|before| {
                let mut after = before.clone();
                after.retain(|name, _| !names.iter().any(|n| n.eq_ignore_ascii_case(name)));
                after
            });
            println!("cleared: {outcome:?}");
        }
        Some((what, rest)) if what == "watch" => {
            let seconds = rest.first().and_then(|s| s.parse().ok()).unwrap_or(5);
            let may_set_up = rest.get(1).is_some_and(|s| s == "set-up");
            let Ok(sound) = system::start(system::graph_rate().unwrap_or(48_000)) else {
                std::process::exit(1);
            };
            sound.set_default(true);
            let since = Instant::now();
            while since.elapsed() < Duration::from_secs(seconds) {
                for report in sound.reports() {
                    if may_set_up && matches!(report, Report::NeedsSetUp(_)) {
                        sound.set_up();
                    }
                    println!("{:>5} ms  {report:?}", since.elapsed().as_millis());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            println!("{}", sound.meter());
            sound.stop();
        }
        _ => println!("effect --set-up-effect | --remove-effect | seed … | watch …"),
    }
}

#[cfg(not(windows))]
fn main() {
    println!("SkyEQ's set-up is for Windows only");
}
