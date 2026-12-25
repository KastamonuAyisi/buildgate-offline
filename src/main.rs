use buildgate::{Invocation, HELP};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .take(33)
        .map(|a| a.into_string())
        .collect::<Result<Vec<_>, _>>();
    let args = match args {
        Ok(v) => v,
        Err(_) => {
            eprintln!("BuildGate: non-Unicode arguments rejected");
            return ExitCode::from(2);
        }
    };
    if args.len() == 1 && args[0] == "--help" {
        print!("{}", HELP);
        return ExitCode::SUCCESS;
    }
    match Invocation::parse(&args) {
        Ok(invocation) => {
            let report = invocation.evaluate();
            print!("{}", report.render(invocation.format));
            ExitCode::from(report.exit_code())
        }
        Err(reason) => {
            eprintln!("BuildGate: {}", reason);
            ExitCode::from(2)
        }
    }
}
