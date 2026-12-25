use buildgate::{Invocation, HELP};
use std::io::{self, Write};
use std::process::ExitCode;

fn diagnostic(message: &str) {
    // Diagnostic delivery is best effort: stderr can also be closed or full.
    let _ = writeln!(io::stderr().lock(), "BuildGate: {message}");
}

fn write_report(out: &mut impl Write, text: &str) -> io::Result<()> {
    out.write_all(text.as_bytes())?;
    out.flush()
}

fn emit(text: &str, code: u8) -> ExitCode {
    match write_report(&mut io::stdout().lock(), text) {
        Ok(()) => ExitCode::from(code),
        Err(_) => {
            // Never return a readiness-success code if the report could not
            // be delivered. No OS error strings or input are echoed.
            diagnostic("unable to write complete output");
            ExitCode::from(3)
        }
    }
}

fn main() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .take(33)
        .map(|a| a.into_string())
        .collect::<Result<Vec<_>, _>>();
    let args = match args {
        Ok(v) => v,
        Err(_) => {
            diagnostic("non-Unicode arguments rejected");
            return ExitCode::from(2);
        }
    };
    if args.len() == 1 && args[0] == "--help" {
        return emit(HELP, 0);
    }
    match Invocation::parse(&args) {
        Ok(invocation) => {
            let report = invocation.evaluate();
            emit(&report.render(invocation.format), report.exit_code())
        }
        Err(reason) => {
            diagnostic(reason);
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::write_report;
    use std::io::{self, Write};

    struct FailingWriter {
        fail_write: bool,
        fail_flush: bool,
        bytes: Vec<u8>,
    }

    impl Write for FailingWriter {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if self.fail_write {
                return Err(io::Error::from(io::ErrorKind::BrokenPipe));
            }
            self.bytes.extend_from_slice(data);
            Ok(data.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.fail_flush {
                return Err(io::Error::from(io::ErrorKind::Other));
            }
            Ok(())
        }
    }

    #[test]
    fn output_write_error_is_returned() {
        let mut w = FailingWriter {
            fail_write: true,
            fail_flush: false,
            bytes: vec![],
        };
        assert_eq!(
            write_report(&mut w, "report").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert!(w.bytes.is_empty());
    }

    #[test]
    fn output_flush_error_is_returned() {
        let mut w = FailingWriter {
            fail_write: false,
            fail_flush: true,
            bytes: vec![],
        };
        assert!(write_report(&mut w, "report").is_err());
        assert_eq!(w.bytes, b"report");
    }

    #[test]
    fn successful_report_is_written_exactly() {
        let mut w = FailingWriter {
            fail_write: false,
            fail_flush: false,
            bytes: vec![],
        };
        assert!(write_report(&mut w, "report").is_ok());
        assert_eq!(w.bytes, b"report");
    }
}
