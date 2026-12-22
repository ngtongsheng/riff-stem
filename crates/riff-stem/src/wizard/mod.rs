//! The guided run: questions whose answers become `separate` arguments (P7, P8). Only `prompts` draws them.

mod command;
mod prompts;
mod question;
mod state;

pub use command::{Shell, render};
pub use prompts::{prompt, reuse_hint, show_command, warn};
use question::{Question, Reply};
pub use state::Context;
use state::Wizard;

/// Asks every question through `ask` and returns the arguments after `riff-stem`. A rejected reply asks the same
/// question again, with the reason; an `ask` error stops the run.
fn run<E>(
    context: &Context<'_>,
    mut ask: impl FnMut(&Question, Option<&str>) -> Result<Reply, E>,
) -> Result<Vec<String>, E> {
    let mut wizard = Wizard::new(context);
    while let Some(question) = wizard.next_question() {
        let mut rejected: Option<String> = None;
        loop {
            let reply = ask(&question, rejected.as_deref())?;
            match wizard.answer(&question, reply) {
                Ok(()) => break,
                Err(reason) => rejected = Some(reason),
            }
        }
    }
    Ok(wizard.args())
}
