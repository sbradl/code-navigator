use std::io;
use std::process::{Child, Command};
use std::thread;

use use_cases::ProgramLauncher;

pub struct ProcessLauncher;

impl ProgramLauncher for ProcessLauncher {
    fn launch(&self, program: &str, arguments: &[String]) -> Result<(), String> {
        let child = spawn(program, arguments)
            .map_err(|error| format!("{program} did not start: {error}"))?;
        // reaps the editor's process once it ends, so none lingers
        thread::spawn(move || wait(child));
        Ok(())
    }
}

/// On Windows many editors start through a `.cmd` file, like VS Code's `code.cmd`.
fn spawn(program: &str, arguments: &[String]) -> io::Result<Child> {
    match Command::new(program).args(arguments).spawn() {
        Err(error) if cfg!(windows) && error.kind() == io::ErrorKind::NotFound => {
            Command::new(format!("{program}.cmd"))
                .args(arguments)
                .spawn()
        }
        result => result,
    }
}

fn wait(mut child: Child) {
    let _ = child.wait();
}
