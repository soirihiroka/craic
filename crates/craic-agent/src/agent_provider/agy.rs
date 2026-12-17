use super::{
    AgentProvider, CancellationToken, CommandInvocation, ModelOption, append_model_args,
    check_command_available, command_path, parse_line_model_options, run_generation_command,
    run_model_command,
};
use crate::terminal_provider::agy::AUTO_APPROVE;

pub(super) static PROVIDER: Provider = Provider;

pub(super) struct Provider;

impl AgentProvider for Provider {
    fn id(&self) -> &'static str {
        "agy"
    }

    fn label(&self) -> &'static str {
        "AGY"
    }

    fn check_available(&self) -> Result<(), String> {
        check_command_available(self.label(), &command_path("agy"))
    }

    fn fetch_models(&self) -> Result<Vec<ModelOption>, String> {
        let output = run_model_command(self, command_path("agy"), &["models"])?;
        parse_line_model_options(&output)
    }

    fn generate_text(
        &self,
        model: Option<&str>,
        prompt: &str,
        cancellation: &CancellationToken,
    ) -> Result<String, String> {
        let mut args = vec![AUTO_APPROVE.to_string()];
        let model = model.map(|model| {
            model
                .split_once('\t')
                .map_or(model, |(model_id, _)| model_id.trim())
        });
        append_model_args(&mut args, model);
        run_generation_command(
            self,
            CommandInvocation::new(command_path("agy"), args),
            prompt,
            cancellation,
        )
    }
}
